use secrecy::ExposeSecret;
use serde_json::{Value, json};

use crate::{config::ResponseFormat, domain::routing::SUPPORTED_IMAGE_MODELS};

use super::{ToolEngine, ToolFailure};

impl ToolEngine {
    pub fn server_info(&self) -> Result<Value, ToolFailure> {
        let fixture: Value = serde_json::from_str(include_str!("../contracts/server-info.json"))
            .map_err(|error| ToolFailure(format!("Rust server_info contract 无法解析: {error}")))?;
        let mut info = fixture
            .pointer("/result/structuredContent")
            .cloned()
            .ok_or_else(|| ToolFailure("Rust server_info contract 缺 structuredContent".into()))?;
        if !info.is_object() {
            return Err(ToolFailure("server_info template 顶层不是 object".into()));
        }
        // Indexed writes below would create a missing section or panic on a non-object one.
        for section in ["default_models", "safety_constraints", "retry_policy"] {
            if !info[section].is_object() {
                return Err(ToolFailure(format!(
                    "server_info template 缺 section={section}"
                )));
            }
        }
        let config = self.config.as_ref();
        let api_key_configured = !config.api_key.expose_secret().trim().is_empty();
        // Existing keys keep their template position; new keys are appended in this order.
        info["version"] = json!(env!("CARGO_PKG_VERSION"));
        info["base_url"] = json!(config.base_url.as_str().trim_end_matches('/'));
        info["default_model"] = json!(config.default_model);
        info["available_models"] = json!(SUPPORTED_IMAGE_MODELS);
        info["model_catalog"] = model_catalog(&config.default_model, &config.default_edit_model);
        info["default_models"]["image_generate"] = json!(config.default_model);
        for tool in ["image_edit", "image_batch_edit", "image_multi_reference"] {
            info["default_models"][tool] = json!(config.default_edit_model);
        }
        info["default_save_dir"] =
            json!(path_text(&self.paths.default_save_dir, "default_save_dir")?);
        info["api_key_configured"] = json!(api_key_configured);
        info["credentials"] = json!({
            "status": config.credential_status,
            "macos_background_ui": "forbidden",
            "recovery": (!api_key_configured).then_some(crate::credentials::CREDENTIAL_RECOVERY),
        });
        info["response_format"] = json!(match config.response_format {
            ResponseFormat::Auto => "auto",
            ResponseFormat::Url => "url",
            ResponseFormat::B64Json => "b64_json",
        });
        info["response_formats_to_try"] = json!(config.response_formats_to_try);
        info["trusted_download_hosts"] = json!(config.trusted_download_hosts);
        info["allow_fake_ip_download"] = json!(config.allow_fake_ip_download);
        info["safety_constraints"]["save_dir_root"] = json!(format!(
            "所有输出强制落在 MICU_SAVE_DIR_ROOT={} 之下；传 root 之外路径会被拒",
            path_text(&self.paths.save_root, "save root")?
        ));
        info["safety_constraints"]["input_image_validation"] =
            json!(input_validation_description(&self.paths)?);
        info["retry_policy"]["concurrency_2k_4k"] = json!(format!(
            "双层锁: (1) 进程内 tokio::sync::Semaphore(1) 同 MCP 进程内并发本地排队; (2) 跨进程 fs4 try_lock + async sleep 轮询 @ {} —— Python/Rust 兼容期共用此锁；取消或错误返回由 RAII 释放锁和 file handle。",
            path_text(&self.paths.lock_file, "lock file")?
        ));
        Ok(info)
    }
}

/// Manually maintained Images-protocol model directory. Never performs network I/O.
fn model_catalog(default_generate: &str, default_edit: &str) -> Value {
    json!({
        "source": "manual",
        "refresh_status": "not_applicable",
        "last_success_unix": null,
        "ttl_seconds": null,
        "capabilities": "Manually maintained Images protocol models; upstream availability and per-model edit capabilities are not verified",
        "default_generate_available": SUPPORTED_IMAGE_MODELS.contains(&default_generate),
        "default_edit_available": SUPPORTED_IMAGE_MODELS.contains(&default_edit)
    })
}

fn path_text(path: &std::path::Path, context: &str) -> Result<String, ToolFailure> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| ToolFailure(format!("{context} 不是合法 Unicode，无法写入 server_info")))
}

fn input_validation_description(paths: &crate::config::AppPaths) -> Result<String, ToolFailure> {
    let relative_rule = if let Some(root) = &paths.input_root {
        format!(
            "相对输入路径相对于 MICU_INPUT_ROOT={} 解析，所有输入均受该 capability root 限制",
            path_text(root, "input root")?
        )
    } else {
        format!(
            "未设置 MICU_INPUT_ROOT 时，相对输入路径相对于 server 启动时捕获的 cwd={} 解析",
            path_text(&paths.startup_cwd, "startup cwd")?
        )
    };
    Ok(format!(
        "所有输入图先检查文件大小与 magic，再以 allocation/像素/边长硬上限执行完整解码；仅允许 PNG/JPEG/WebP，截断、损坏、伪装格式和解压炸弹会在请求前拒绝；{relative_rule}"
    ))
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use crate::tools::test_support::{Reply, ScriptedProvider, tool_engine};

    use super::*;

    #[test]
    fn server_info_preserves_compatibility_keys_but_reports_rust_runtime_truth() {
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("out");
        let environment = BTreeMap::from([
            (
                "MICU_SAVE_DIR_ROOT".into(),
                out.to_string_lossy().into_owned(),
            ),
            ("MICU_SAVE_DIR".into(), out.to_string_lossy().into_owned()),
            ("MICU_API_KEY".into(), "sk-test".into()),
        ]);
        let provider = Arc::new(ScriptedProvider::answering(Reply::raw(
            599,
            "server_info must not call provider",
        )));
        let engine = tool_engine(temp.path(), environment, provider.clone());
        let info = engine.server_info().unwrap();
        assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(
            info["available_models"],
            serde_json::json!([
                "gpt-image-2",
                "gpt-image-2-openai",
                "gpt-image-2.5-flare",
                "gpt-image-2.5-sunburst",
                "gpt-image-2.6-flare",
                "gpt-image-2.6-sunburst",
                "gpt-image-2.6-flare-openai",
                "gpt-image-2.6-sunburst-openai",
                "doubao-seedream-5-5-261028"
            ])
        );
        assert_eq!(
            info["default_models"]["image_generate"],
            "gpt-image-2.6-flare"
        );
        assert_eq!(
            info["default_models"]["image_edit"],
            "gpt-image-2.6-sunburst"
        );
        assert!(info.get("grok_channel_enabled").is_none());
        assert_eq!(info["api_key_configured"], true);
        assert!(info["retry_policy"]["concurrency_2k_4k"].as_str().is_some_and(|text| text.contains("tokio::sync::Semaphore") && text.contains("fs4")));
        assert!(
            info["safety_constraints"]["input_image_validation"]
                .as_str()
                .is_some_and(|text| {
                    text.contains("完整解码")
                        && text.contains("allocation")
                        && text.contains("server 启动时捕获的 cwd")
                })
        );
        assert!(
            info["retry_policy"]["concurrency_2k_4k"]
                .as_str()
                .is_some_and(|text| text.contains("bigsize.lock") && text.contains("Python/Rust"))
        );
        assert!(
            provider.calls().is_empty(),
            "server_info must not call provider"
        );
    }

    #[test]
    fn documented_output_format_values_match_model_routes() {
        let fixture: Value =
            serde_json::from_str(include_str!("../contracts/server-info.json")).unwrap();
        let documented = fixture
            .pointer("/result/structuredContent/size_rules/output_format_values_by_model")
            .and_then(Value::as_object)
            .unwrap_or_else(|| panic!("contract lacks output_format_values_by_model"));
        assert!(
            SUPPORTED_IMAGE_MODELS
                .iter()
                .all(|model| documented.contains_key(*model))
        );
        for (model, values) in documented {
            assert_eq!(
                values,
                &serde_json::json!(crate::domain::routing::output_format_values(model)),
                "{model}"
            );
        }
    }

    #[test]
    fn documented_quality_values_match_model_routes() {
        let fixture: Value =
            serde_json::from_str(include_str!("../contracts/server-info.json")).unwrap();
        let documented = fixture
            .pointer("/result/structuredContent/size_rules/quality_values_by_model")
            .and_then(Value::as_object)
            .unwrap_or_else(|| panic!("contract lacks quality_values_by_model"));
        assert!(
            SUPPORTED_IMAGE_MODELS
                .iter()
                .all(|model| documented.contains_key(*model))
        );
        for (model, values) in documented {
            assert_eq!(
                values,
                &serde_json::json!(crate::domain::routing::quality_values(model)),
                "{model}"
            );
        }
    }
}

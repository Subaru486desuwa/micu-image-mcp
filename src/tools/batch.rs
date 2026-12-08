use futures_util::{StreamExt, stream};
use serde_json::Value;

use crate::domain::{routing::ModelRoute, size::validate_size};

use super::{
    BatchParams, EditParams, ToolEngine, ToolFailure,
    common::{JsonObject, Stop, default_basename, finish, reject, validation_error},
    edit::EditOutcome,
};

impl ToolEngine {
    pub async fn image_batch_edit(&self, params: BatchParams) -> Result<Value, ToolFailure> {
        let total = params.image_paths.len();
        if params.prompt.trim().is_empty() {
            return Ok(batch_validation_error("prompt 不能为空", 0));
        }
        finish(self.try_batch_edit(params).await, |message| {
            batch_validation_error(message, total)
        })
    }

    async fn try_batch_edit(&self, params: BatchParams) -> Result<Value, Stop> {
        let total = params.image_paths.len();
        if total == 0 {
            return Err("image_paths 必须是非空 list".into());
        }
        if total > 20 {
            return Err(
                format!("image_paths 最多 20 张，收到 {total} 张（防止意外 burn quota）").into(),
            );
        }
        reject(self.edit_model_error(params.model.as_deref(), params.api_key.as_ref()))?;
        let size = validate_size(&params.size)?;
        let (route, mut notes) = ModelRoute::resolve(
            params.model.as_deref(),
            &self.config.default_edit_model,
            &size,
        );
        let quality = route.validate_quality(params.quality.as_deref())?;
        let location = self
            .output_store
            .resolve_save_dir(params.save_dir.as_deref())?;
        // Serial routes keep a 1.5s gap between images, as server_info documents.
        let concurrency = route.parallel_limit();
        let effective_model = route.model().to_owned();
        let output_dir = location
            .absolute
            .to_str()
            .ok_or_else(|| ToolFailure("输出目录不是合法 Unicode，无法无损写入 MCP JSON".into()))?
            .to_owned();
        // Each image runs as one single-image edit into the resolved directory.
        let template = &EditParams {
            prompt: params.prompt,
            image_path: None,
            mask_path: None,
            size: Some(size.clone()),
            model: Some(effective_model.clone()),
            quality,
            output_format: None,
            save_dir: Some(output_dir),
            basename: None,
            api_key: params.api_key,
            session_id: None,
            parent_revision: None,
            context: Default::default(),
        };
        let mut results = stream::iter(params.image_paths.into_iter().enumerate())
            .map(|(index, input)| async move {
                if concurrency == 1 && index > 0 {
                    tokio::time::sleep(std::time::Duration::from_secs_f64(1.5)).await;
                }
                let outcome = self
                    .edit_one(EditParams {
                        image_path: Some(input.clone()),
                        basename: Some(format!("{}_{}", default_basename("batch"), index + 1)),
                        ..template.clone()
                    })
                    .await;
                batch_item(index, input, outcome)
            })
            .buffer_unordered(concurrency)
            .collect::<Vec<_>>()
            .await;
        results.sort_by_key(|item| item.index);
        let succeeded = results.iter().filter(|item| item.succeeded).count();
        let actual_model = results
            .iter()
            .find(|item| item.succeeded)
            .or_else(|| results.first())
            .and_then(|item| item.model.as_deref())
            .unwrap_or(&effective_model)
            .to_owned();
        let used_fallback = results.iter().any(|item| item.used_fallback);
        if results.iter().any(|item| {
            item.model
                .as_deref()
                .is_some_and(|model| model != actual_model)
        }) {
            notes.push("批量结果使用了不同兼容 ID；各图片的实际模型见 results[].model".into());
        }
        Ok(JsonObject::default()
            .with("ok", succeeded > 0)
            .with("model", actual_model)
            .with("used_fallback", used_fallback)
            .with("size", size)
            .with("concurrency", concurrency)
            .with("total", total)
            .with("succeeded", succeeded)
            .with("failed", total - succeeded)
            .with(
                "results",
                results
                    .into_iter()
                    .map(|item| item.value)
                    .collect::<Vec<_>>(),
            )
            .with("notes", notes)
            .into())
    }
}

/// One image of a batch: its rendered `results[]` entry and the facts the summary needs.
struct BatchItem {
    index: usize,
    succeeded: bool,
    /// The actual model, when the edit got as far as its image job.
    model: Option<String>,
    used_fallback: bool,
    value: Value,
}

fn batch_item(index: usize, input: String, outcome: Result<EditOutcome, ToolFailure>) -> BatchItem {
    let rendered = outcome.and_then(|outcome| {
        let (succeeded, model, used_fallback) = match &outcome {
            EditOutcome::Saved {
                model,
                used_fallback,
                ..
            } => (true, Some(model.clone()), *used_fallback),
            EditOutcome::Failed {
                model,
                used_fallback,
                ..
            } => (false, Some(model.clone()), *used_fallback),
            EditOutcome::Invalid(_) | EditOutcome::SessionCommitFailed { .. } => {
                (false, None, false)
            }
        };
        let value = outcome.into_edit_value()?;
        Ok((succeeded, model, used_fallback, value))
    });
    match rendered {
        Ok((succeeded, model, used_fallback, mut value)) => {
            // Each entry is the single-image edit shape followed by `index` and `input`.
            value["index"] = Value::from(index + 1);
            value["input"] = Value::String(input);
            BatchItem {
                index,
                succeeded,
                model,
                used_fallback,
                value,
            }
        }
        Err(error) => BatchItem {
            index,
            succeeded: false,
            model: None,
            used_fallback: false,
            value: JsonObject::default()
                .with("ok", false)
                .with("index", index + 1)
                .with("input", input)
                .with("error", error.to_string())
                .into(),
        },
    }
}

fn batch_validation_error(message: impl Into<String>, total: usize) -> Value {
    let mut value = validation_error(message);
    value["total"] = Value::from(total);
    value
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use crate::tools::test_support::{Fixture, Reply, ScriptedProvider, params, rgb_32x24_png};

    #[tokio::test]
    async fn standard_batch_caps_concurrency_at_five_and_sorts_results() {
        let fixture = Fixture::new(
            ScriptedProvider::answering(Reply::image(&rgb_32x24_png()))
                .with_delay(Duration::from_millis(40)),
        );
        let paths = (0..6)
            .map(|index| fixture.input(&format!("{index}.png"), &rgb_32x24_png()))
            .collect::<Vec<_>>();
        let result = fixture
            .engine
            .image_batch_edit(params(
                json!({"prompt": "sketch", "image_paths": paths, "model": "gpt-image-2"}),
            ))
            .await
            .unwrap();
        assert_eq!(result["succeeded"], 6, "{result}");
        assert_eq!(result["concurrency"], 5);
        assert_eq!(fixture.provider.peak_in_flight(), 5);
        assert_eq!(result["results"][0]["index"], 1);
        assert_eq!(result["results"][5]["index"], 6);
    }
}

mod common;

use micu_devtools::{
    Result,
    mock::{MockMicu, png},
};
use serde_json::json;
use std::fs;

/// Explicit flare IDs, old and current, and the default under an old
/// `MICU_MODEL` all send the current ID without `response_format`, even when
/// one is configured, and keep the requested quality.
#[test]
fn every_flare_tool_sends_the_current_model_without_response_format() -> Result<()> {
    let root = tempfile::tempdir()?;
    let api = MockMicu::new()?;
    let a = root.path().join("a.png");
    let b = root.path().join("b.png");
    fs::write(&a, png(32, 24, 1)?)?;
    fs::write(&b, png(32, 24, 2)?)?;
    let mut env = api.env();
    env.extend([
        ("MICU_RESPONSE_FORMAT", "b64_json"),
        ("MICU_MODEL", "gpt-image-2.5-flare-openai"),
    ]);
    let mut server = common::start(root.path(), &env)?;
    for model in [
        None,
        Some("gpt-image-2.5-flare"),
        Some("gpt-image-2.5-flare-openai"),
    ] {
        for tool in [
            "image_generate",
            "image_edit",
            "image_batch_edit",
            "image_multi_reference",
        ] {
            let before = api.requests().len();
            let result = server.call(tool, json!({"prompt":"preserve the red cube", "model":model, "quality":"xhigh", "image_path":a, "mask_path":b, "image_paths":[a,b]}))?;
            assert_eq!(result["ok"], true, "{model:?} {tool}: {result}");
            let requests = api.requests();
            let sent = &requests[before..];
            assert_eq!(sent.len(), if tool == "image_batch_edit" { 2 } else { 1 });
            for request in sent {
                let generate = tool == "image_generate";
                let path = if generate {
                    "/v1/images/generations"
                } else {
                    "/v1/images/edits"
                };
                assert_eq!(request.path, path);
                assert_eq!(request.fields["model"], "gpt-image-2.5-flare");
                assert_eq!(request.fields["quality"], "xhigh");
                assert!(request.fields.get("response_format").is_none());
                assert_eq!(request.files.is_empty(), generate);
            }
        }
    }
    Ok(())
}

#[test]
fn flare_output_failures_do_not_regenerate_identical_paid_requests() -> Result<()> {
    for scenario in [
        "invalid_json",
        "no_image",
        "url_truncated_then_b64",
        "url_redirect_private_then_b64",
    ] {
        let root = tempfile::tempdir()?;
        let api = MockMicu::new()?;
        let a = root.path().join("a.png");
        let b = root.path().join("b.png");
        fs::write(&a, png(32, 24, 1)?)?;
        fs::write(&b, png(32, 24, 2)?)?;
        let mut env = api.proxy_env();
        env.push(("MICU_MODEL", "gpt-image-2.5-flare"));
        let mut server = common::start(root.path(), &env)?;
        for tool in [
            "image_generate",
            "image_edit",
            "image_batch_edit",
            "image_multi_reference",
        ] {
            let before = api.requests().len();
            let result = server.call(tool, json!({"prompt":format!("[scenario:{scenario}] failure"), "image_path":a, "image_paths":[a,b]}))?;
            assert_eq!(result["ok"], false, "{scenario} {tool}: {result}");
            let requests = api.requests();
            let posts: Vec<_> = requests[before..]
                .iter()
                .filter(|request| request.method == "POST")
                .collect();
            assert_eq!(
                posts.len(),
                if tool == "image_batch_edit" { 2 } else { 1 },
                "{scenario} {tool}: {result}"
            );
            for request in posts {
                assert_eq!(
                    request.path,
                    if tool == "image_generate" {
                        "/v1/images/generations"
                    } else {
                        "/v1/images/edits"
                    }
                );
                assert!(request.fields.get("response_format").is_none());
            }
        }
    }
    Ok(())
}

#[test]
fn legacy_models_keep_their_configured_response_format() -> Result<()> {
    for format in ["auto", "url", "b64_json"] {
        for model in ["gpt-image-2", "gpt-image-2-openai"] {
            let root = tempfile::tempdir()?;
            let api = MockMicu::new()?;
            let image = root.path().join("source.png");
            fs::write(&image, png(32, 24, 1)?)?;
            let mut env = api.env();
            env.push(("MICU_RESPONSE_FORMAT", format));
            let mut server = common::start(root.path(), &env)?;
            for tool in ["image_generate", "image_edit"] {
                let result = server.call(
                    tool,
                    json!({"prompt":"legacy format", "model":model, "image_path":image}),
                )?;
                assert_eq!(result["ok"], true, "{result}");
                let requests = api.requests();
                let sent = requests.last().unwrap();
                assert_eq!(sent.fields["model"], model);
                assert_eq!(
                    sent.fields["response_format"],
                    if format == "auto" { "url" } else { format }
                );
            }
        }
    }
    Ok(())
}

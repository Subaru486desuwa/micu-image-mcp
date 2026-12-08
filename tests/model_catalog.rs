mod common;

use micu_devtools::{
    Result,
    mock::{HttpFixture, MockMicu, respond_json},
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn manual_directory_never_fetches_upstream_and_removes_grok_fields() -> Result<()> {
    let root = tempfile::tempdir()?;
    let gets = Arc::new(AtomicUsize::new(0));
    let count = gets.clone();
    let api = HttpFixture::start(move |request| {
        count.fetch_add(1, Ordering::SeqCst);
        respond_json(request, 401, json!({"error":"must not query catalog"}), &[])
    })?;
    let mut server = common::start(
        root.path(),
        &[("MICU_BASEURL", &api.url), ("MICU_API_KEY", "fixture")],
    )?;
    for _ in 0..3 {
        let info = server.call("server_info", json!({}))?;
        assert_eq!(
            info["available_models"],
            json!([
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
        assert_eq!(info["model_catalog"]["source"], "manual");
        assert_eq!(info["model_catalog"]["refresh_status"], "not_applicable");
        assert!(info["model_catalog"]["last_success_unix"].is_null());
        assert!(!info.to_string().to_lowercase().contains("grok"));
    }
    assert_eq!(gets.load(Ordering::SeqCst), 0);
    Ok(())
}

#[test]
fn seedream_requests_turn_the_watermark_off_and_other_models_never_send_it() -> Result<()> {
    let root = tempfile::tempdir()?;
    let api = MockMicu::new()?;
    let mut server = common::start(root.path(), &api.env())?;

    let result = server.call(
        "image_generate",
        json!({"prompt":"x", "model":"doubao-seedream-5-5-261028", "quality":"high"}),
    )?;
    assert_eq!(result["ok"], true, "{result}");
    let sent = api.requests().last().unwrap().fields.clone();
    assert_eq!(sent["model"], "doubao-seedream-5-5-261028");
    assert_eq!(sent["watermark"], false);
    assert!(sent.get("quality").is_none(), "{sent}");
    assert!(sent.get("response_format").is_none(), "{sent}");

    let result = server.call("image_generate", json!({"prompt":"x"}))?;
    assert_eq!(result["ok"], true, "{result}");
    let sent = api.requests().last().unwrap().fields.clone();
    assert!(sent.get("watermark").is_none(), "{sent}");
    Ok(())
}

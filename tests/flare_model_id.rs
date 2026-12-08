mod common;

use micu_devtools::{Result, mock::MockMicu};
use serde_json::{Value, json};
use std::fs;

const FLARE: &str = "gpt-image-2.5-flare";
const LEGACY_FLARE: &str = "gpt-image-2.5-flare-openai";
const DEFAULT_FLARE: &str = "gpt-image-2.6-flare";

#[test]
fn explicit_flare_ids_send_the_current_model() -> Result<()> {
    let root = tempfile::tempdir()?;
    let api = MockMicu::new()?;
    let mut server = common::start(root.path(), &api.env())?;
    for model in [FLARE, LEGACY_FLARE] {
        for size in ["1024x1024", "2048x1152", "3840x2160"] {
            let result = server.call(
                "image_generate",
                json!({"prompt":"current model", "model":model, "size":size, "quality":"max"}),
            )?;
            assert_eq!(result["ok"], true, "{result}");
            assert_eq!(result["model"], FLARE);
            let requests = api.requests();
            let request = requests.last().unwrap();
            assert_eq!(request.path, "/v1/images/generations");
            assert_eq!(request.fields["model"], FLARE);
            assert_eq!(request.fields["quality"], "max");
            assert_eq!(request.fields["size"], size);
        }
    }
    let info = server.call("server_info", json!({}))?;
    assert_eq!(info["default_model"], DEFAULT_FLARE);
    assert_eq!(
        info["default_models"]["image_edit"],
        "gpt-image-2.6-sunburst"
    );
    assert!(
        info["available_models"]
            .as_array()
            .unwrap()
            .contains(&json!(FLARE))
    );
    assert_eq!(info["model_aliases"][LEGACY_FLARE], FLARE);
    Ok(())
}

#[test]
fn legacy_model_override_reports_and_sends_the_current_model() -> Result<()> {
    let root = tempfile::tempdir()?;
    let api = MockMicu::new()?;
    let mut env = api.env();
    env.push(("MICU_MODEL", LEGACY_FLARE));
    let mut server = common::start(root.path(), &env)?;
    let info = server.call("server_info", json!({}))?;
    assert_eq!(info["default_model"], FLARE);
    for tool in [
        "image_generate",
        "image_edit",
        "image_batch_edit",
        "image_multi_reference",
    ] {
        assert_eq!(info["default_models"][tool], FLARE);
    }
    let first = server.call("image_generate", json!({"prompt":"override"}))?;
    assert_eq!(first["ok"], true);
    let edited = server.call(
        "image_edit",
        json!({"prompt":"override edit", "image_path":first["saved"][0]["path"]}),
    )?;
    assert_eq!(edited["ok"], true);
    for request in api.requests() {
        assert_eq!(request.fields["model"], FLARE);
    }
    Ok(())
}

#[test]
fn persisted_legacy_sessions_resume_with_the_current_model() -> Result<()> {
    let root = tempfile::tempdir()?;
    let api = MockMicu::new()?;
    let mut server = common::start(root.path(), &api.env())?;
    let first = server.call(
        "image_generate",
        json!({"prompt":"original subject", "session_id":"new", "quality":"low"}),
    )?;
    assert_eq!(first["ok"], true);
    let id = first["session"]["id"].as_str().unwrap();
    drop(server);
    // Reproduce a record saved before the upstream model rename.
    let directory = root.path().join(".micu-sessions").join(id);
    let record = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .ok_or("session revision missing")?;
    let mut revision: Value = serde_json::from_slice(&fs::read(&record)?)?;
    revision["model"] = json!(LEGACY_FLARE);
    fs::write(&record, serde_json::to_vec(&revision)?)?;
    for tool in ["image_edit", "image_generate"] {
        let mut restarted = common::start(root.path(), &api.env())?;
        let edited = restarted.call(
            tool,
            json!({"prompt":"change background", "session_id":id, "parent_revision":1}),
        )?;
        assert_eq!(edited["ok"], true, "{edited}");
        assert_eq!(edited["model"], FLARE);
        let requests = api.requests();
        let request = requests.last().unwrap();
        assert_eq!(request.path, "/v1/images/edits");
        assert_eq!(request.fields["model"], FLARE);
        assert_eq!(request.fields["quality"], "low");
        assert!(
            request.fields["prompt"]
                .as_str()
                .unwrap()
                .contains("original subject")
        );
    }
    assert_eq!(fs::read(&record)?, serde_json::to_vec(&revision)?);
    Ok(())
}

use secrecy::ExposeSecret;
use serde_json::Value;

use crate::{
    domain::{routing::ModelRoute, size::validate_size},
    fs::{input::validate_mask, output_store::SavedImage},
    providers::ImageInputs,
};

use super::{
    EditParams, ToolEngine, ToolFailure,
    common::{
        JsonObject, Stop, checked_basename, default_basename, finish, reject, resolve_key,
        saved_value, validation_error,
    },
    edit_session::{EditSession, MAX_PROMPT_CHARS, Revision, session_prompt},
    image_job::ImageJob,
};

const GIF_SESSION_INPUT_ERROR: &str = "所选会话版本是 GIF，不能作为编辑输入；用 parent_revision 选择非 GIF 版本，或转换为 PNG、JPEG、WebP 后用 session_id=new 开始新会话";

fn is_gif_path(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("gif"))
}

/// How one single-image edit ended. `image_edit`, `image_batch_edit` and a
/// continued `image_generate` each render their own public shape from it.
pub(super) enum EditOutcome {
    /// The request was rejected before any upstream call.
    Invalid(String),
    /// The upstream request or the save failed; an open session did not advance.
    Failed {
        model: String,
        used_fallback: bool,
        size: String,
        notes: Vec<String>,
        error: String,
        /// Unchanged state of the session, when the edit ran in one.
        session: Option<Value>,
    },
    Saved {
        saved: SavedImage,
        model: String,
        used_fallback: bool,
        size: String,
        notes: Vec<String>,
        /// New state of the session, when the edit ran in one.
        session: Option<Value>,
    },
    /// The image is on disk, but the session could not record the revision.
    SessionCommitFailed {
        saved: SavedImage,
        error: String,
        /// Unchanged state of the session.
        session: Value,
    },
}

impl EditOutcome {
    /// Renders the public `image_edit` shape. Key order is part of that shape.
    pub(super) fn into_edit_value(self) -> Result<Value, ToolFailure> {
        match self {
            Self::Invalid(message) => Ok(validation_error(message)),
            Self::Failed {
                model,
                used_fallback,
                size,
                notes,
                error,
                session,
            } => Ok(JsonObject::default()
                .with("ok", false)
                .with("model", model)
                .with("used_fallback", used_fallback)
                .with("size", size)
                .with_some("session", session)
                .with("error", error)
                .with("notes", notes)
                .into()),
            Self::Saved {
                saved,
                model,
                used_fallback,
                size,
                notes,
                session,
            } => Ok(JsonObject::default()
                .with_some("session", session)
                .with("ok", true)
                .with("model", model)
                .with("size", size)
                .with("used_fallback", used_fallback)
                .with("saved", saved_value(&saved, None)?)
                .with("notes", notes)
                .into()),
            Self::SessionCommitFailed {
                saved,
                error,
                session,
            } => {
                let mut failure = validation_error(error);
                failure["saved"] = saved_value(&saved, None)?;
                failure["session"] = session;
                Ok(failure)
            }
        }
    }
}

impl ToolEngine {
    pub async fn image_edit(&self, params: EditParams) -> Result<Value, ToolFailure> {
        self.edit_one(params).await?.into_edit_value()
    }

    /// Validates, routes and runs one single-image edit, including its session round.
    pub(super) async fn edit_one(&self, params: EditParams) -> Result<EditOutcome, ToolFailure> {
        finish(self.try_edit(params).await, EditOutcome::Invalid)
    }

    async fn try_edit(&self, params: EditParams) -> Result<EditOutcome, Stop> {
        if params.prompt.trim().is_empty() {
            return Err("prompt 不能为空".into());
        }
        if params.prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err("prompt 最多 32000 个字符".into());
        }
        if params.session_id.is_none()
            && (params.parent_revision.is_some() || !params.context.is_empty())
        {
            return Err("parent_revision 和 context 需要 session_id；用 new 开始会话".into());
        }
        let session = params
            .session_id
            .as_deref()
            .map(|id| EditSession::open(&self.paths.save_root, id, params.parent_revision))
            .transpose()?;
        let parent = session.as_ref().and_then(|session| session.parent.as_ref());
        let requested_model = params
            .model
            .as_deref()
            .or(parent.map(|parent| parent.model.as_str()));
        reject(self.edit_model_error(requested_model, params.api_key.as_ref()))?;
        let requested_size = params
            .size
            .as_deref()
            .or(parent.map(|parent| parent.size.as_str()))
            .unwrap_or("1024x1024");
        let size = validate_size(requested_size)?;
        let (route, mut notes) =
            ModelRoute::resolve(requested_model, &self.config.default_edit_model, &size);
        let requested_quality = params
            .quality
            .as_deref()
            .or(parent.and_then(|parent| parent.quality.as_deref()));
        let quality = route.validate_quality(requested_quality)?;
        let output_format = route.validate_output_format(params.output_format.as_deref())?;
        let safe_stem = checked_basename(params.basename.as_deref(), "")?;
        let location = self
            .output_store
            .resolve_save_dir(params.save_dir.as_deref())?;
        if parent.is_some_and(|parent| is_gif_path(&parent.output_path)) {
            return Err(GIF_SESSION_INPUT_ERROR.into());
        }
        let Some(image_path) = params
            .image_path
            .as_deref()
            .or(parent.map(|parent| parent.output_path.as_str()))
        else {
            return Err("单次编辑或新会话需要 image_path；已有会话可自动使用上一版本".into());
        };
        let image = self.input_store.validate_image(image_path, "image_path")?;
        if parent.is_some_and(|parent| image.path != std::path::Path::new(&parent.output_path)) {
            return Err(
                "image_path 必须与所选会话版本的输出一致；更换图片请用 new 开始新会话".into(),
            );
        }
        let key = resolve_key(self.config.as_ref(), params.api_key)?;
        // Persist only explicit editing state. Never serialize credentials or the tool arguments.
        let (instruction, context, effective_prompt) = session_prompt(
            session.as_ref(),
            &params.prompt,
            params.context,
            &[key.expose_secret(), self.config.api_key.expose_secret()],
            EditSession::prompt,
        )?;
        let mask = match params.mask_path {
            Some(mask_path) => {
                let mask = self.input_store.validate_image(&mask_path, "mask_path")?;
                validate_mask(&mask, &image)?;
                Some(mask)
            }
            None => None,
        };
        let stem = safe_stem.unwrap_or_else(|| default_basename("edit"));
        let images = [("image", &image)];
        let job = self
            .image_job(ImageJob {
                route: &route,
                prompt: &effective_prompt,
                size: &size,
                quality: quality.as_deref(),
                output_format: output_format.as_deref(),
                inputs: Some(ImageInputs {
                    images: &images,
                    mask: mask.as_ref(),
                }),
                location: &location,
                basename: &stem,
                key: &key,
                image_number: None,
            })
            .await;
        notes.extend(job.notes);
        let actual_model = job.model;
        let used_fallback = job.used_fallback;
        let saved = match job.outcome {
            Ok(saved) => saved,
            Err(error) => {
                return Ok(EditOutcome::Failed {
                    model: actual_model,
                    used_fallback,
                    size,
                    notes,
                    error,
                    session: session.as_ref().map(EditSession::unchanged_value),
                });
            }
        };
        let mut session_value = None;
        if let Some(session) = &session {
            let committed = session.commit(Revision {
                revision: 0,
                parent_revision: None,
                input_path: image
                    .path
                    .to_str()
                    .ok_or_else(|| ToolFailure("输入路径不是合法 Unicode".into()))?
                    .to_owned(),
                output_path: saved
                    .path
                    .to_str()
                    .ok_or_else(|| ToolFailure("输出路径不是合法 Unicode".into()))?
                    .to_owned(),
                instruction,
                context,
                model: actual_model.clone(),
                size: size.clone(),
                quality: quality.clone(),
            });
            match committed {
                Ok(value) => session_value = Some(value),
                Err(error) => {
                    return Ok(EditOutcome::SessionCommitFailed {
                        saved,
                        error: format!("图片已保存，但会话提交失败：{error}"),
                        session: session.unchanged_value(),
                    });
                }
            }
        }
        Ok(EditOutcome::Saved {
            saved,
            model: actual_model,
            used_fallback,
            size,
            notes,
            session: session_value,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use crate::{
        fs::input::InputStore,
        tools::test_support::{Fixture, Reply, ScriptedProvider, params, rgb_32x24_png},
    };

    fn fixture() -> (Fixture, String) {
        let fixture = Fixture::new(ScriptedProvider::answering(Reply::image(&rgb_32x24_png())));
        let source = fixture.input("source.png", &rgb_32x24_png());
        (fixture, source)
    }

    #[tokio::test]
    async fn session_keeps_the_input_root_and_rejects_a_second_image() {
        let (mut fixture, source) = fixture();
        // Outputs land outside an input root of `<root>/input`.
        let mut paths = (*fixture.engine.paths).clone();
        paths.input_root = Some(fixture.root.join("input"));
        fixture.engine.input_store = InputStore::new(&paths);
        fixture.engine.paths = Arc::new(paths);
        let engine = &fixture.engine;
        let first = engine
            .image_edit(params(
                json!({"prompt": "first", "image_path": source, "session_id": "new"}),
            ))
            .await
            .unwrap();
        assert_eq!(first["ok"], true, "{first}");
        let id = &first["session"]["id"];
        let second = engine
            .image_edit(params(json!({"prompt": "second", "session_id": id})))
            .await
            .unwrap();
        assert_eq!(second["ok"], false);
        assert!(
            second["error"]
                .as_str()
                .unwrap()
                .contains("MICU_INPUT_ROOT")
        );
        let mismatched = engine
            .image_edit(params(
                json!({"prompt": "mismatch", "image_path": source, "session_id": id}),
            ))
            .await
            .unwrap();
        assert_eq!(mismatched["ok"], false);
        assert_eq!(fixture.provider.calls().len(), 1);
    }

    #[tokio::test]
    async fn session_metadata_never_serializes_override_or_environment_credentials() {
        let (fixture, source) = fixture();
        let first = fixture
            .engine
            .image_edit(params(json!({
                "prompt": "keep face, accidental sk-override-secret", "image_path": source,
                "session_id": "new", "api_key": "sk-override-secret",
                "context": {"identity": "same face sk-test"},
            })))
            .await
            .unwrap();
        assert_eq!(first["ok"], true, "{first}");
        let metadata = std::fs::read_to_string(
            fixture
                .root
                .join("out/.micu-sessions")
                .join(first["session"]["id"].as_str().unwrap())
                .join("revision-1.json"),
        )
        .unwrap();
        assert!(!metadata.contains("sk-override-secret"));
        assert!(!metadata.contains("sk-test"));
        assert!(!metadata.contains("api_key"));
        assert!(metadata.contains("[REDACTED]"));
    }
}

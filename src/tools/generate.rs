use futures_util::{StreamExt, stream};
use secrecy::ExposeSecret;
use serde_json::{Value, json};

use crate::{
    domain::{
        routing::{ModelRoute, infer_size_from_prompt},
        size::{parse_size, validate_n, validate_size},
    },
    fs::output_store::SavedImage,
};

use super::{
    EditParams, GenerateParams, ToolEngine, ToolFailure,
    common::{
        JsonObject, Stop, checked_basename, default_basename, finish, push_note_once, reject,
        resolve_key, saved_value, validation_error,
    },
    edit::EditOutcome,
    edit_session::{EditSession, MAX_PROMPT_CHARS, Revision, session_prompt},
    image_job::ImageJob,
};

impl ToolEngine {
    pub async fn image_generate(&self, params: GenerateParams) -> Result<Value, ToolFailure> {
        finish(self.try_generate(params).await, validation_error)
    }

    async fn try_generate(&self, params: GenerateParams) -> Result<Value, Stop> {
        if params.prompt.trim().is_empty() {
            return Err("prompt 不能为空".into());
        }
        validate_n(params.n)?;
        if params.session_id.is_none()
            && (params.parent_revision.is_some() || !params.context.is_empty())
        {
            return Err("parent_revision 和 context 需要 session_id；用 new 开始会话".into());
        }
        if params.session_id.is_some() && params.n != 1 {
            return Err(
                "会话生成仅支持 n=1；多张候选请省略 session_id，再用所选图片开始编辑会话".into(),
            );
        }
        if params.session_id.as_deref().is_some_and(|id| id != "new") {
            return Ok(self.continue_generation(params).await?);
        }
        if params.session_id.is_some() && params.prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err("prompt 最多 32000 个字符".into());
        }
        reject(self.model_error(
            params.model.as_deref(),
            &self.config.default_model,
            params.api_key.as_ref(),
        ))?;
        let safe_stem = checked_basename(
            params.basename.as_deref(),
            "；仅允许 [A-Za-z0-9_-.]，禁含 / 与 ..",
        )?;
        let (requested_size, inferred_note) = match params.size {
            Some(size) => (size, None),
            None => match infer_size_from_prompt(&params.prompt) {
                Some((size, reason)) => {
                    let note = format!("size=None → 推断 {size}（{reason}）");
                    (size, Some(note))
                }
                None => (
                    "1024x1024".into(),
                    Some("size=None → 无关键字命中，用默认 1024x1024".into()),
                ),
            },
        };
        let size = validate_size(&requested_size)?;
        let (route, mut notes) =
            ModelRoute::resolve(params.model.as_deref(), &self.config.default_model, &size);
        reject(route.size_error(&size))?;
        let quality = route.validate_quality(params.quality.as_deref())?;
        let output_format = route.validate_output_format(params.output_format.as_deref())?;
        let location = self
            .output_store
            .resolve_save_dir(params.save_dir.as_deref())?;
        if let Some(note) = inferred_note {
            notes.insert(0, note);
        }
        notes.extend(route.dropped_quality_note(params.quality.as_deref()));
        let key = resolve_key(self.config.as_ref(), params.api_key)?;
        let session = params
            .session_id
            .as_deref()
            .map(|id| EditSession::open(&self.paths.save_root, id, params.parent_revision))
            .transpose()?;
        let (instruction, context, effective_prompt) = session_prompt(
            session.as_ref(),
            &params.prompt,
            params.context,
            &[key.expose_secret(), self.config.api_key.expose_secret()],
            EditSession::generation_prompt,
        )?;
        let (requested_n, n_note) = route.cap_n(params.n as usize);
        notes.extend(n_note);
        let concurrency = if requested_n > 1 {
            route.parallel_limit()
        } else {
            1
        };
        let stem = safe_stem.unwrap_or_else(|| default_basename("gen"));
        let job = ImageJob {
            route: &route,
            prompt: &effective_prompt,
            size: &size,
            quality: quality.as_deref(),
            output_format: output_format.as_deref(),
            inputs: None,
            location: &location,
            basename: &stem,
            key: &key,
            image_number: None,
        };
        let mut results = stream::iter(0..requested_n)
            .map(|index| async move {
                let basename = format!("{}_{}", job.basename, index + 1);
                let image_number = Some(index + 1);
                let result = self
                    .image_job(ImageJob {
                        basename: &basename,
                        image_number,
                        ..job
                    })
                    .await;
                (index, result)
            })
            .buffer_unordered(concurrency)
            .collect::<Vec<_>>()
            .await;
        results.sort_by_key(|(index, _)| *index);
        if concurrency > 1 {
            notes.push(format!(
                "{} + N={requested_n} 已 {concurrency} 并发",
                route.parallel_label()
            ));
        }

        let mut saved = Vec::new();
        let mut errors = Vec::new();
        let mut used_fallback = false;
        let mut actual_model = route.model().to_owned();
        for (index, job) in results {
            used_fallback |= job.used_fallback;
            if saved.is_empty() {
                actual_model = job.model.clone();
            }
            for note in job.notes {
                push_note_once(&mut notes, note);
            }
            match job.outcome {
                Ok(image) => {
                    let mut value = saved_value(&image, Some(index + 1))?;
                    value["model"] = Value::String(job.model);
                    saved.push(value);
                }
                Err(error) => errors.push(Value::String(error)),
            }
        }
        let requested_dimensions = parse_size(&size);
        let size_honored = !saved.is_empty()
            && saved.iter().all(|entry| {
                entry
                    .get("actual_size")
                    .and_then(Value::as_str)
                    .and_then(parse_size)
                    == requested_dimensions
            });
        let mut session_value = None;
        let mut committed = true;
        if let Some(session) = &session
            && let Some(image) = saved.first()
        {
            let revision = Revision {
                revision: 0,
                parent_revision: None,
                // The first revision has no input image; its generated output starts history.
                input_path: String::new(),
                output_path: image["path"]
                    .as_str()
                    .ok_or_else(|| ToolFailure("输出路径不是合法 Unicode".into()))?
                    .to_owned(),
                instruction,
                context,
                model: actual_model.clone(),
                size: size.clone(),
                quality: quality.clone(),
            };
            session_value = Some(match session.commit(revision) {
                Ok(value) => value,
                Err(error) => {
                    committed = false;
                    errors.push(Value::String(format!(
                        "图片已保存，但会话提交失败：{error}"
                    )));
                    session.unchanged_value()
                }
            });
        }
        Ok(JsonObject::default()
            .with_some("session", session_value)
            .with("ok", !saved.is_empty() && committed)
            .with("model", actual_model)
            .with("size", size)
            .with("requested_n", requested_n)
            .with("used_fallback", used_fallback)
            .with("size_honored", size_honored)
            .with("saved", saved)
            .with("errors", errors)
            .with("notes", notes)
            .into())
    }

    async fn continue_generation(&self, params: GenerateParams) -> Result<Value, ToolFailure> {
        // A continued generation uses the selected image and the same session machinery as edits.
        // Keep image_generate's list-shaped result so callers can use either tool in one session.
        let outcome = self
            .edit_one(EditParams {
                prompt: params.prompt,
                image_path: None,
                mask_path: None,
                size: params.size,
                model: params.model,
                quality: params.quality,
                output_format: params.output_format,
                save_dir: params.save_dir,
                basename: params.basename,
                api_key: params.api_key,
                session_id: params.session_id,
                parent_revision: params.parent_revision,
                context: params.context,
            })
            .await?;
        match outcome {
            EditOutcome::Saved {
                saved,
                model,
                used_fallback,
                size,
                mut notes,
                session,
            } => {
                let size_honored = parse_size(&size) == Some(saved.actual_size);
                notes.push("已有会话通过参考编辑延续上一版本图片与上下文".into());
                // Existing shape: the list fields follow `notes`.
                Ok(JsonObject::default()
                    .with_some("session", session)
                    .with("ok", true)
                    .with("model", model)
                    .with("size", size)
                    .with("used_fallback", used_fallback)
                    .with("saved", vec![continued_saved_value(&saved)?])
                    .with("notes", notes)
                    .with("requested_n", 1)
                    .with("size_honored", size_honored)
                    .with("errors", Vec::<Value>::new())
                    .into())
            }
            EditOutcome::SessionCommitFailed {
                saved,
                error,
                session,
            } => {
                // Existing shape: no `size`, and `size_honored` is always false.
                Ok(JsonObject::default()
                    .with("ok", false)
                    .with("error", error.clone())
                    .with("errors", vec![error])
                    .with("saved", vec![continued_saved_value(&saved)?])
                    .with("session", session)
                    .with("requested_n", 1)
                    .with("size_honored", false)
                    .into())
            }
            EditOutcome::Failed { ref error, .. } => {
                // The fields and key order of the edit failure shape come first; the list
                // fields follow, so one caller can handle both kinds of failed generation.
                // The error carries no `#N ` prefix and the continuation note is not added.
                let errors = json!([error]);
                let mut output = outcome.into_edit_value()?;
                output["saved"] = json!([]);
                output["requested_n"] = json!(1);
                output["size_honored"] = json!(false);
                output["errors"] = errors;
                Ok(output)
            }
            // Existing shape: a rejected continuation keeps the validation-error shape.
            outcome @ EditOutcome::Invalid(_) => outcome.into_edit_value(),
        }
    }
}

/// A continued generation lists its one image with `index` as the last key.
fn continued_saved_value(saved: &SavedImage) -> Result<Value, ToolFailure> {
    let mut value = saved_value(saved, None)?;
    value["index"] = Value::from(1);
    Ok(value)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use crate::tools::test_support::{Fixture, Reply, ScriptedProvider, params, rgb_32x24_png};

    #[tokio::test]
    async fn generate_standard_n_six_has_max_five_in_flight_and_stable_order() {
        let fixture = Fixture::new(
            ScriptedProvider::answering(Reply::image(&rgb_32x24_png()))
                .with_delay(Duration::from_millis(30)),
        );
        let result = fixture
            .engine
            .image_generate(params(
                json!({"prompt": "一只猫", "size": "1024x1024", "n": 6}),
            ))
            .await
            .unwrap();
        let indices = result["saved"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["index"].as_u64())
            .collect::<Vec<_>>();
        assert_eq!(indices, [1, 2, 3, 4, 5, 6].map(Some), "{result}");
        assert_eq!(fixture.provider.peak_in_flight(), 5);
    }
}

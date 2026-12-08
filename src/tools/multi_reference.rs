use serde_json::Value;

use crate::{
    domain::{
        routing::ModelRoute,
        size::{parse_size, validate_size},
    },
    fs::input::MAX_TOTAL_INPUT_BYTES,
    providers::ImageInputs,
};

use super::{
    MultiReferenceParams, ToolEngine, ToolFailure,
    common::{
        JsonObject, Stop, checked_basename, default_basename, finish, reject, resolve_key,
        saved_value, validation_error,
    },
    image_job::ImageJob,
};

impl ToolEngine {
    pub async fn image_multi_reference(
        &self,
        params: MultiReferenceParams,
    ) -> Result<Value, ToolFailure> {
        finish(self.try_multi_reference(params).await, validation_error)
    }

    async fn try_multi_reference(&self, params: MultiReferenceParams) -> Result<Value, Stop> {
        if params.prompt.trim().is_empty() {
            return Err("prompt 不能为空".into());
        }
        let reference_count = params.image_paths.len();
        if reference_count < 2 {
            return Err(format!(
                "至少需要 2 张参考图（收到 {reference_count}）。1 张请用 image_edit；0 张请用 image_generate。"
            )
            .into());
        }
        if reference_count > 10 {
            return Err(
                format!("参考图最多 10 张，当前 {reference_count} 张。请减少或分批。").into(),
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
        let safe_stem = checked_basename(params.basename.as_deref(), "")?;
        let location = self
            .output_store
            .resolve_save_dir(params.save_dir.as_deref())?;
        let key = resolve_key(self.config.as_ref(), params.api_key)?;
        let stem = safe_stem.unwrap_or_else(|| default_basename("multiref"));
        let mut images = Vec::with_capacity(reference_count);
        let mut total_bytes = 0_u64;
        for (index, path) in params.image_paths.iter().enumerate() {
            let image = self
                .input_store
                .validate_image(path, &format!("image_paths[{index}]"))?;
            total_bytes = total_bytes.saturating_add(image.size_bytes);
            if total_bytes > MAX_TOTAL_INPUT_BYTES {
                return Err(format!(
                    "参考图累计 {:.1}MB 超过总量上限 {}MB。请压缩或减少。",
                    total_bytes as f64 / 1024.0 / 1024.0,
                    MAX_TOTAL_INPUT_BYTES / 1024 / 1024
                )
                .into());
            }
            images.push(image);
        }
        let full_prompt = format!(
            "Reference images are provided. Synthesize their visual elements (style, palette, composition, subjects) into ONE single new image per the instruction below. Do NOT collage, tile, or montage the references side-by-side unless explicitly asked.\n\nInstruction:\n{}",
            params.prompt
        );
        let image_fields = images
            .iter()
            .map(|image| ("image[]", image))
            .collect::<Vec<_>>();
        // No output_format is sent, so the job adds no format note.
        let job = self
            .image_job(ImageJob {
                route: &route,
                prompt: &full_prompt,
                size: &size,
                quality: quality.as_deref(),
                output_format: None,
                inputs: Some(ImageInputs {
                    images: &image_fields,
                    mask: None,
                }),
                location: &location,
                basename: &stem,
                key: &key,
                image_number: None,
            })
            .await;
        notes.extend(job.notes);
        let saved = match job.outcome {
            Ok(saved) => saved,
            Err(error) => {
                return Ok(JsonObject::default()
                    .with("ok", false)
                    .with("model", job.model)
                    .with("n_references", reference_count)
                    .with("used_fallback", job.used_fallback)
                    .with("error", error)
                    .with("notes", notes)
                    .into());
            }
        };
        let size_honored = parse_size(&size) == Some(saved.actual_size);
        Ok(JsonObject::default()
            .with("ok", true)
            .with("model", job.model)
            .with("size", size)
            .with("used_fallback", job.used_fallback)
            .with("size_honored", size_honored)
            .with("n_references", reference_count)
            .with("saved", saved_value(&saved, None)?)
            .with("notes", notes)
            .into())
    }
}

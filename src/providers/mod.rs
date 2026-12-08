mod image2;

use async_trait::async_trait;
use secrecy::SecretString;

use crate::{
    fs::input::ValidatedImage,
    http::client::{ApiResponse, RetryOptions},
};

pub use image2::Image2Provider;

pub struct ImageResponse {
    pub response: ApiResponse,
    pub model: String,
    pub used_fallback: bool,
}

impl ImageResponse {
    pub fn new(response: ApiResponse, model: &str) -> Self {
        Self {
            response,
            model: model.to_owned(),
            used_fallback: false,
        }
    }
}

pub struct ImageRequest<'a> {
    pub model: &'a str,
    pub prompt: &'a str,
    pub size: &'a str,
    pub quality: Option<&'a str>,
    pub response_format: Option<&'a str>,
    pub output_format: Option<&'a str>,
    /// Text-to-image only, sent only when set; see `ModelRoute::watermark`.
    /// The edit endpoint has no such field and the multipart body ignores it.
    pub watermark: Option<bool>,
    /// `None` generates from text; `Some` edits the given input images.
    pub inputs: Option<ImageInputs<'a>>,
}

/// Input images with their multipart field names, plus an optional mask.
#[derive(Clone, Copy)]
pub struct ImageInputs<'a> {
    pub images: &'a [(&'a str, &'a ValidatedImage)],
    pub mask: Option<&'a ValidatedImage>,
}

#[async_trait]
pub trait ImageProvider: Send + Sync {
    async fn request(
        &self,
        request: ImageRequest<'_>,
        key: &SecretString,
        retry: RetryOptions,
        notes: &mut Vec<String>,
    ) -> ImageResponse;
}

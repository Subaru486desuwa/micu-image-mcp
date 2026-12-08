use serde::{Deserialize, Deserializer, de::Error as _};
use serde_json::Value;

use super::SecretArg;
use super::edit_session::ContextPatch;

fn default_n() -> i64 {
    1
}

fn default_size() -> String {
    "1024x1024".into()
}

fn deserialize_n<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Bool(value) => Ok(i64::from(value)),
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Ok(value)
            } else if let Some(value) = number.as_u64().and_then(|value| i64::try_from(value).ok())
            {
                Ok(value)
            } else if let Some(value) = number.as_f64().filter(|value| value.fract() == 0.0) {
                Ok(value as i64)
            } else {
                Err(D::Error::custom("n must be an integer"))
            }
        }
        Value::String(value) => value
            .trim()
            .parse()
            .map_err(|_| D::Error::custom("n must be an integer")),
        _ => Err(D::Error::custom("n must be an integer")),
    }
}

#[derive(Deserialize)]
pub struct GenerateParams {
    pub prompt: String,
    pub size: Option<String>,
    #[serde(default = "default_n", deserialize_with = "deserialize_n")]
    pub n: i64,
    pub model: Option<String>,
    pub quality: Option<String>,
    pub output_format: Option<String>,
    pub save_dir: Option<String>,
    pub basename: Option<String>,
    pub api_key: Option<SecretArg>,
    pub session_id: Option<String>,
    pub parent_revision: Option<u32>,
    #[serde(default)]
    pub context: ContextPatch,
}

#[derive(Clone, Deserialize)]
pub struct EditParams {
    pub prompt: String,
    pub image_path: Option<String>,
    pub mask_path: Option<String>,
    pub size: Option<String>,
    pub model: Option<String>,
    pub quality: Option<String>,
    pub output_format: Option<String>,
    pub save_dir: Option<String>,
    pub basename: Option<String>,
    pub api_key: Option<SecretArg>,
    pub session_id: Option<String>,
    pub parent_revision: Option<u32>,
    #[serde(default)]
    pub context: ContextPatch,
}

#[derive(Deserialize)]
pub struct BatchParams {
    pub prompt: String,
    pub image_paths: Vec<String>,
    #[serde(default = "default_size")]
    pub size: String,
    pub model: Option<String>,
    pub quality: Option<String>,
    pub save_dir: Option<String>,
    pub api_key: Option<SecretArg>,
}

#[derive(Deserialize)]
pub struct MultiReferenceParams {
    pub prompt: String,
    pub image_paths: Vec<String>,
    #[serde(default = "default_size")]
    pub size: String,
    pub model: Option<String>,
    pub quality: Option<String>,
    pub save_dir: Option<String>,
    pub basename: Option<String>,
    pub api_key: Option<SecretArg>,
}

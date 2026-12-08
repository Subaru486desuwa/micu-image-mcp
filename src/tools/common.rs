use std::fmt;

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::{
    config::Config,
    domain::{basename::safe_basename, python_string_repr},
    fs::output_store::SavedImage,
};

#[derive(Clone)]
pub struct SecretArg(pub(crate) SecretString);

impl SecretArg {
    pub fn into_inner(self) -> SecretString {
        self.0
    }
}

impl fmt::Debug for SecretArg {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretArg([REDACTED])")
    }
}

impl<'de> Deserialize<'de> for SecretArg {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer).map(|value| Self(value.into()))
    }
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ToolFailure(pub String);

/// Ends a tool call early: a rejected request or a tool failure.
pub(super) enum Stop {
    /// Rendered as the tool's validation-error shape.
    Invalid(String),
    Failed(ToolFailure),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Self::Invalid(message)
    }
}

impl From<&str> for Stop {
    fn from(message: &str) -> Self {
        Self::Invalid(message.to_owned())
    }
}

impl From<ToolFailure> for Stop {
    fn from(failure: ToolFailure) -> Self {
        Self::Failed(failure)
    }
}

/// Renders a rejection with `invalid`; a tool failure stays an error.
pub(super) fn finish<T>(
    result: Result<T, Stop>,
    invalid: impl FnOnce(String) -> T,
) -> Result<T, ToolFailure> {
    match result {
        Ok(value) => Ok(value),
        Err(Stop::Invalid(message)) => Ok(invalid(message)),
        Err(Stop::Failed(failure)) => Err(failure),
    }
}

/// Turns a check's optional rejection message into a result for `?`.
pub(super) fn reject(error: Option<String>) -> Result<(), String> {
    error.map_or(Ok(()), Err)
}

/// Validates an explicit `basename`; `rule` follows the standard rejection text.
pub(super) fn checked_basename(
    basename: Option<&str>,
    rule: &str,
) -> Result<Option<String>, String> {
    let Some(name) = basename else {
        return Ok(None);
    };
    safe_basename(Some(name)).map(Some).ok_or_else(|| {
        format!(
            "basename {} 含非法字符或路径分量{rule}",
            python_string_repr(name)
        )
    })
}

/// Builds a JSON object key by key; key order is part of every public result shape.
#[derive(Default)]
pub(super) struct JsonObject(Map<String, Value>);

impl JsonObject {
    pub(super) fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.0.insert(key.to_owned(), value.into());
        self
    }

    /// Adds `key` only when `value` is present.
    pub(super) fn with_some(self, key: &str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.with(key, value),
            None => self,
        }
    }
}

impl From<JsonObject> for Value {
    fn from(object: JsonObject) -> Self {
        Self::Object(object.0)
    }
}

pub fn resolve_key(
    config: &Config,
    override_key: Option<SecretArg>,
) -> Result<SecretString, ToolFailure> {
    if let Some(key) = override_key {
        let key = key.into_inner();
        if !key.expose_secret().trim().is_empty() {
            return Ok(key.expose_secret().trim().to_owned().into());
        }
    }
    if config.api_key.expose_secret().trim().is_empty() {
        return Err(ToolFailure(format!(
            "API key 不可用（{:?}）。{} 也可设置 MICU_API_KEY 或在调用时传 api_key。",
            config.credential_status,
            crate::credentials::CREDENTIAL_RECOVERY
        )));
    }
    Ok(config.api_key.clone())
}

pub fn validation_error(message: impl Into<String>) -> Value {
    let message = message.into();
    json!({"ok": false, "error": message, "errors": [message]})
}

pub fn saved_value(saved: &SavedImage, index: Option<usize>) -> Result<Value, ToolFailure> {
    let path = saved
        .path
        .to_str()
        .ok_or_else(|| ToolFailure("输出路径不是合法 Unicode，无法无损写入 MCP JSON".into()))?;
    let (width, height) = saved.actual_size;
    Ok(JsonObject::default()
        .with_some("index", index)
        .with("path", path)
        .with("size_bytes", saved.size_bytes)
        .with("format", saved.format)
        .with_some("frame_count", saved.frame_count)
        .with("actual_size", format!("{width}x{height}"))
        .with("actual_megapixels", saved.actual_megapixels)
        .into())
}

pub fn default_basename(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{prefix}_{nanos}")
}

pub fn push_note_once(notes: &mut Vec<String>, note: String) {
    if !notes.contains(&note) {
        notes.push(note);
    }
}

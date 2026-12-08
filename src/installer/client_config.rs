use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fmt, fs,
    path::{Path, PathBuf},
};

use super::{
    InstallError,
    atomic::{WriteReport, config_io, replace_verified},
};

const SECRET_ENV_NAMES: &[&str] = &[
    "MICU_API_KEY",
    "MICU_GROK_API_KEY",
    "XAI_API_KEY",
    "GROK_API_KEY",
];

const RETIRED_ENV_NAMES: &[&str] = &[
    "MICU_GROK_BASEURL",
    "XAI_MODEL",
    "GROK_MODEL",
    "MICU_GROK_SIZE_MODE",
];

const MANAGED_ENV_NAMES: &[&str] = &[
    "MICU_BASEURL",
    "MICU_MODEL",
    "MICU_SAVE_DIR",
    "MICU_SAVE_DIR_ROOT",
    "MICU_INPUT_ROOT",
    "MICU_USE_SHELL_PROXY",
    "MICU_RESPONSE_FORMAT",
    "MICU_TRUSTED_DOWNLOAD_HOSTS",
    "MICU_ALLOW_FAKE_IP_DOWNLOAD",
    "MICU_KEYCHAIN_ACCOUNT",
    "MICU_KEYCHAIN_SERVICE",
];

#[derive(Clone, Eq, PartialEq)]
pub struct ClientLaunchSpec {
    command: PathBuf,
    args: Vec<OsString>,
    env: BTreeMap<String, String>,
}

impl ClientLaunchSpec {
    pub fn new(command: PathBuf, args: Vec<OsString>, mut env: BTreeMap<String, String>) -> Self {
        for name in SECRET_ENV_NAMES.iter().chain(RETIRED_ENV_NAMES) {
            env.remove(*name);
        }
        Self { command, args, env }
    }

    pub(crate) fn from_parsed(
        command: PathBuf,
        args: Vec<OsString>,
        env: BTreeMap<String, String>,
    ) -> Self {
        Self { command, args, env }
    }

    pub fn command(&self) -> &Path {
        &self.command
    }

    pub fn args(&self) -> &[OsString] {
        &self.args
    }

    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }

    pub(crate) fn command_text(&self) -> Result<&str, InstallError> {
        unicode(self.command.as_os_str(), "Rust binary path")
    }

    pub(crate) fn argument_texts(&self) -> Result<Vec<&str>, InstallError> {
        self.args
            .iter()
            .map(|argument| unicode(argument, "MCP command argument"))
            .collect()
    }
}

impl fmt::Debug for ClientLaunchSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientLaunchSpec")
            .field("command", &self.command)
            .field("args", &self.args)
            .field("env_keys", &self.env.keys().collect::<Vec<_>>())
            .finish()
    }
}

pub(crate) fn is_secret_environment_name(name: &str) -> bool {
    SECRET_ENV_NAMES.contains(&name)
}

pub(crate) fn keep_existing_environment_name(name: &str, expected: &ClientLaunchSpec) -> bool {
    !is_secret_environment_name(name)
        && !RETIRED_ENV_NAMES.contains(&name)
        && (!MANAGED_ENV_NAMES.contains(&name) || expected.env().contains_key(name))
}

pub(crate) fn verify_launch_round_trip(
    actual: &ClientLaunchSpec,
    expected: &ClientLaunchSpec,
) -> Result<(), String> {
    if actual.command() != expected.command() {
        return Err("command 与原 PathBuf 不一致".into());
    }
    if actual.args() != expected.args() {
        return Err("args 与原 OsString 不一致".into());
    }
    for (name, expected_value) in expected.env() {
        if actual.env().get(name) != Some(expected_value) {
            return Err(format!("env.{name} 与原值不一致"));
        }
    }
    if actual
        .env()
        .keys()
        .any(|name| is_secret_environment_name(name))
    {
        return Err("客户端配置不得持久化 API key".into());
    }
    Ok(())
}

/// Merges the launch into one client's config file, verifying the written bytes.
pub(crate) fn write_client_config(
    path: &Path,
    launch: &ClientLaunchSpec,
    read_action: &'static str,
    merge: fn(&str, &ClientLaunchSpec) -> Result<String, InstallError>,
    verify: fn(&str, &ClientLaunchSpec) -> Result<(), InstallError>,
) -> Result<WriteReport, InstallError> {
    let existing = if path.exists() {
        fs::read_to_string(path).map_err(config_io(read_action))?
    } else {
        String::new()
    };
    let rendered = merge(&existing, launch)?;
    replace_verified(path, rendered.as_bytes(), |written| verify(written, launch))
}

/// Removes only the micu-image entry from one client's config file, if present.
pub(crate) fn reset_client_config(
    path: &Path,
    read_action: &'static str,
    reset: fn(&str) -> Result<Option<String>, InstallError>,
    parse: super::LaunchParser,
    round_trip_error: fn(String) -> InstallError,
) -> Result<Option<WriteReport>, InstallError> {
    if !path.exists() {
        return Ok(None);
    }
    let Some(rendered) = reset(&fs::read_to_string(path).map_err(config_io(read_action))?)? else {
        return Ok(None);
    };
    replace_verified(path, rendered.as_bytes(), |written| {
        if parse(written)?.is_some() {
            return Err(round_trip_error("reset 后仍存在 micu-image".into()));
        }
        Ok(())
    })
    .map(Some)
}

fn unicode<'a>(value: &'a OsStr, context: &'static str) -> Result<&'a str, InstallError> {
    value
        .to_str()
        .ok_or(InstallError::NonUnicodePath { context })
}

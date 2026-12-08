use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
};

use toml_edit::{Array, DocumentMut, Item, Table, Value, value};

use super::{
    ClientLaunchSpec, InstallError,
    atomic::WriteReport,
    client_config::{
        keep_existing_environment_name, reset_client_config, verify_launch_round_trip,
        write_client_config,
    },
};

pub fn write_config_file(
    path: &Path,
    launch: &ClientLaunchSpec,
) -> Result<WriteReport, InstallError> {
    write_client_config(
        path,
        launch,
        "读取 Codex TOML",
        merge_config,
        verify_round_trip,
    )
}

pub fn reset_config_file(path: &Path) -> Result<Option<WriteReport>, InstallError> {
    reset_client_config(
        path,
        "读取 Codex TOML",
        reset_config,
        parse_config_launch,
        InstallError::CodexRoundTrip,
    )
}

pub fn merge_config(existing: &str, launch: &ClientLaunchSpec) -> Result<String, InstallError> {
    let mut document = parse_document(existing)?;
    let server = micu_server_table(&mut document)?;
    server["command"] = value(launch.command_text()?.to_owned());

    let mut args = Array::new();
    for argument in launch.argument_texts()? {
        args.push(argument);
    }
    server["args"] = value(args);

    let environment = environment_table(server)?;
    environment.retain(|name, _| keep_existing_environment_name(name, launch));
    for (name, value_text) in launch.env() {
        environment[name] = value(value_text.clone());
    }

    let rendered = document.to_string();
    verify_round_trip(&rendered, launch)?;
    Ok(rendered)
}

pub fn parse_config_launch(input: &str) -> Result<Option<ClientLaunchSpec>, InstallError> {
    let document = parse_document(input)?;
    let Some(server) = document
        .get("mcp_servers")
        .and_then(Item::as_table)
        .and_then(|servers| servers.get("micu-image"))
        .and_then(Item::as_table)
    else {
        return Ok(None);
    };
    let command = server
        .get("command")
        .and_then(Item::as_value)
        .and_then(Value::as_str)
        .ok_or_else(|| InstallError::InvalidCodex("micu-image.command 必须是 string".into()))?;
    let args = match server.get("args") {
        None => Vec::new(),
        Some(item) => item
            .as_value()
            .and_then(Value::as_array)
            .ok_or_else(|| InstallError::InvalidCodex("micu-image.args 必须是 array".into()))?
            .iter()
            .map(|value| {
                value.as_str().map(OsString::from).ok_or_else(|| {
                    InstallError::InvalidCodex("micu-image.args 只能包含 string".into())
                })
            })
            .collect::<Result<Vec<_>, _>>()?,
    };
    let env = server
        .get("env")
        .and_then(Item::as_table)
        .map(parse_environment)
        .transpose()?
        .unwrap_or_default();
    Ok(Some(ClientLaunchSpec::from_parsed(
        PathBuf::from(command),
        args,
        env,
    )))
}

pub fn reset_config(existing: &str) -> Result<Option<String>, InstallError> {
    let mut document = parse_document(existing)?;
    let changed = document
        .get_mut("mcp_servers")
        .and_then(Item::as_table_mut)
        .and_then(|servers| servers.remove("micu-image"))
        .is_some();
    Ok(changed.then(|| document.to_string()))
}

fn parse_document(input: &str) -> Result<DocumentMut, InstallError> {
    input
        .parse::<DocumentMut>()
        .map_err(|error| InstallError::TomlParse(error.to_string()))
}

fn micu_server_table(document: &mut DocumentMut) -> Result<&mut Table, InstallError> {
    if document.get("mcp_servers").is_none() {
        document["mcp_servers"] = Item::Table(Table::new());
    }
    let servers = document
        .get_mut("mcp_servers")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| InstallError::InvalidCodex("mcp_servers 必须是 table".into()))?;
    if servers.get("micu-image").is_none() {
        servers.insert("micu-image", Item::Table(Table::new()));
    }
    servers
        .get_mut("micu-image")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| InstallError::InvalidCodex("mcp_servers.micu-image 必须是 table".into()))
}

fn environment_table(server: &mut Table) -> Result<&mut Table, InstallError> {
    if server.get("env").is_none() {
        server.insert("env", Item::Table(Table::new()));
    }
    server
        .get_mut("env")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| InstallError::InvalidCodex("mcp_servers.micu-image.env 必须是 table".into()))
}

fn parse_environment(table: &Table) -> Result<BTreeMap<String, String>, InstallError> {
    table
        .iter()
        .map(|(name, item)| {
            let value_text = item.as_value().and_then(Value::as_str).ok_or_else(|| {
                InstallError::InvalidCodex(format!(
                    "mcp_servers.micu-image.env.{name} 必须是 string"
                ))
            })?;
            Ok((name.to_owned(), value_text.to_owned()))
        })
        .collect()
}

pub(crate) fn verify_round_trip(
    rendered: &str,
    expected: &ClientLaunchSpec,
) -> Result<(), InstallError> {
    let actual = parse_config_launch(rendered)?
        .ok_or_else(|| InstallError::CodexRoundTrip("缺少 mcp_servers.micu-image".into()))?;
    verify_launch_round_trip(&actual, expected).map_err(InstallError::CodexRoundTrip)
}

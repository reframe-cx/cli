pub mod a2a;
pub mod auth;
pub mod calls;
pub mod completions;
pub mod doctor;
pub mod leads;
pub mod mcp;
pub mod messages;
pub mod public;
pub mod webhooks;
pub mod workspace;

use std::fs;
use std::io::Read;

use chrono::DateTime;
use serde_json::{Map, Value};

use crate::cli::{Cli, Command};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;

pub async fn dispatch(cli: Cli) -> Result<(), AppError> {
    let format = cli.effective_output();
    let cfg = cli.runtime_config()?;

    match cli.command {
        Command::Version => public::run_version(&cfg, format),
        Command::Completions(args) => completions::run(args),
        Command::Webhooks(args) => {
            let api = ApiHttpClient::new(cfg)?;
            webhooks::run(&api, args, format).await
        }
        other => {
            let api = ApiHttpClient::new(cfg)?;
            match other {
                Command::Health => public::run_health(&api, format).await,
                Command::Plans(args) => public::run_plans(&api, args, format).await,
                Command::Search(args) => public::run_search(&api, args, format).await,
                Command::Docs(args) => public::run_docs(&api, args, format).await,
                Command::Discover(args) => public::run_discover(&api, args, format).await,
                Command::A2a(args) => a2a::run(&api, args, format).await,
                Command::Doctor => doctor::run(&api, format).await,
                Command::Auth(args) => auth::run(&api, args, format).await,
                Command::Workspace(args) => workspace::run(&api, args, format).await,
                Command::Calls(args) => calls::run(&api, args, format).await,
                Command::Leads(args) => leads::run(&api, args, format).await,
                Command::Messages(args) => messages::run(&api, args, format).await,
                Command::Mcp(args) => mcp::run(&api, args, format).await,
                Command::Version | Command::Completions(_) | Command::Webhooks(_) => unreachable!(),
            }
        }
    }
}

pub fn read_file_or_stdin(path: &str) -> Result<String, AppError> {
    if path == "-" {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else {
        Ok(fs::read_to_string(path)?)
    }
}

pub fn read_bytes_or_stdin(path: &str) -> Result<Vec<u8>, AppError> {
    if path == "-" {
        let mut buf = Vec::new();
        std::io::stdin().read_to_end(&mut buf)?;
        Ok(buf)
    } else {
        Ok(fs::read(path)?)
    }
}

pub fn parse_json_file_or_stdin(path: &str) -> Result<Value, AppError> {
    let raw = read_file_or_stdin(path)?;
    serde_json::from_str(&raw)
        .map_err(|err| AppError::Validation(format!("Invalid JSON in `{path}`: {err}")))
}

pub fn parse_kv_pairs(items: &[String]) -> Result<Map<String, Value>, AppError> {
    let mut map = Map::new();
    for item in items {
        let Some((k, v)) = item.split_once('=') else {
            return Err(AppError::Validation(format!(
                "Invalid key=value pair `{item}`. Expected format `key=value`."
            )));
        };
        let key = k.trim();
        if key.is_empty() {
            return Err(AppError::Validation(format!(
                "Empty key in key=value pair `{item}`."
            )));
        }
        let val = parse_scalar_value(v.trim());
        map.insert(key.to_string(), val);
    }
    Ok(map)
}

pub fn parse_string_kv_pairs(items: &[String]) -> Result<Map<String, Value>, AppError> {
    let mut map = Map::new();
    for item in items {
        let Some((k, v)) = item.split_once('=') else {
            return Err(AppError::Validation(format!(
                "Invalid variable pair `{item}`. Expected format `key=value`."
            )));
        };
        let key = k.trim();
        if key.is_empty() {
            return Err(AppError::Validation(format!(
                "Empty key in variable pair `{item}`."
            )));
        }
        map.insert(key.to_string(), Value::String(v.to_string()));
    }
    Ok(map)
}

fn parse_scalar_value(raw: &str) -> Value {
    if raw == "true" {
        return Value::Bool(true);
    }
    if raw == "false" {
        return Value::Bool(false);
    }
    if let Ok(n) = raw.parse::<i64>() {
        return Value::Number(n.into());
    }
    if let Ok(f) = raw.parse::<f64>()
        && let Some(num) = serde_json::Number::from_f64(f)
    {
        return Value::Number(num);
    }
    Value::String(raw.to_string())
}

pub fn parse_timestamp_ms(raw: &str) -> Result<i64, AppError> {
    let trimmed = raw.trim();
    if let Ok(ms) = trimmed.parse::<i64>() {
        if ms < 0 {
            return Err(AppError::Validation(
                "Timestamp must be a non-negative Unix millisecond integer or RFC 3339 date-time."
                    .to_string(),
            ));
        }
        return Ok(ms);
    }
    let dt = DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
        AppError::Validation(format!(
            "Invalid timestamp `{trimmed}`. Pass Unix milliseconds (e.g. 1893492000000) or RFC 3339 (e.g. 2026-12-26T14:00:00+02:00)."
        ))
    })?;
    Ok(dt.timestamp_millis())
}

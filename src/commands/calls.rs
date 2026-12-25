use serde_json::{Map, Value, json};

use crate::cli::{
    CallTransport, CallsArgs, CallsBulkArgs, CallsCancelArgs, CallsCommand, CallsCreateArgs,
    CallsGetArgs, CallsListArgs, CallsOptionsArgs, CallsRescheduleArgs, CallsResultArgs,
    CallsRetryArgs, CallsUpdateArgs,
};
use crate::commands::{parse_json_file_or_stdin, parse_timestamp_ms};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::mcp_client::McpClient;
use crate::output::{OutputFormat, make_table, print_json};

pub async fn run(
    api: &ApiHttpClient,
    args: CallsArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    match args.command {
        CallsCommand::Options(a) => run_options(api, a, format).await,
        CallsCommand::List(a) => run_list(api, a, format).await,
        CallsCommand::Get(a) => run_get(api, a, format).await,
        CallsCommand::Result(a) => run_result(api, a, format).await,
        CallsCommand::Create(a) => run_create(api, *a, format).await,
        CallsCommand::Bulk(a) => run_bulk(api, a, format).await,
        CallsCommand::Update(a) => run_update(api, a, format).await,
        CallsCommand::Reschedule(a) => run_reschedule(api, a, format).await,
        CallsCommand::Cancel(a) => run_cancel(api, a, format).await,
        CallsCommand::Retry(a) => run_retry(api, a, format).await,
    }
}

async fn run_options(
    api: &ApiHttpClient,
    args: CallsOptionsArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let mut params = Map::new();
    if let Some(ws) = args.workspace_id {
        params.insert("workspace_id".to_string(), Value::String(ws));
    }
    let res = mcp
        .call_tool("get_outbound_call_options", Value::Object(params))
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_list(
    api: &ApiHttpClient,
    args: CallsListArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let mut params = Map::new();
    if let Some(status) = args.status {
        params.insert("status_view".to_string(), Value::String(status));
    }
    if let Some(search) = args.search {
        params.insert("search".to_string(), Value::String(search));
    }
    if let Some(limit) = args.limit {
        params.insert("limit".to_string(), Value::Number(limit.into()));
    }
    let res = mcp
        .call_tool("list_outbound_calls", Value::Object(params))
        .await?;
    if format == OutputFormat::Json {
        return print_json(&res, false);
    }

    if let Some(calls) = res
        .get("calls")
        .or_else(|| res.get("jobs"))
        .and_then(Value::as_array)
    {
        let mut table = make_table(&["Job ID", "Status", "Phone", "Contact", "Objective"]);
        for c in calls {
            table.add_row(vec![
                str_field(c, &["job_id", "_id", "id"]),
                str_field(c, &["status"]),
                str_field(c, &["phone"]),
                str_field(c, &["contact_name"]),
                truncate(&str_field(c, &["objective"]), 48),
            ]);
        }
        println!("{table}");
        return Ok(());
    }

    print_json(&res, true)
}

async fn run_get(
    api: &ApiHttpClient,
    args: CallsGetArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    if args.job_id.is_none() && args.phone.is_none() {
        return Err(AppError::Validation(
            "Provide `--job-id <id>` or `--phone <E164>`.".to_string(),
        ));
    }
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let mut params = Map::new();
    if let Some(job_id) = args.job_id {
        params.insert("job_id".to_string(), Value::String(job_id));
    }
    if let Some(phone) = args.phone {
        params.insert("phone".to_string(), Value::String(phone));
    }
    if let Some(sf) = args.status_filter {
        params.insert("status_filter".to_string(), Value::String(sf));
    }
    let res = mcp
        .call_tool("get_outbound_call_status", Value::Object(params))
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_result(
    api: &ApiHttpClient,
    args: CallsResultArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp
        .call_tool("get_outbound_call_result", json!({ "job_id": args.job_id }))
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_create(
    api: &ApiHttpClient,
    args: CallsCreateArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut body = if let Some(file) = args.file.as_deref() {
        match parse_json_file_or_stdin(file)? {
            Value::Object(map) => map,
            _ => {
                return Err(AppError::Validation(
                    "Call payload JSON must be an object.".to_string(),
                ));
            }
        }
    } else {
        Map::new()
    };

    if let Some(v) = args.agent_id {
        body.insert("agent_id".to_string(), Value::String(v));
    }
    if let Some(v) = args.channel_id {
        body.insert("channel_id".to_string(), Value::String(v));
    }
    if let Some(v) = args.phone {
        body.insert("phone".to_string(), Value::String(v));
    }
    if let Some(v) = args.contact_id {
        body.insert("contact_id".to_string(), Value::String(v));
    }
    if let Some(v) = args.lead_id {
        body.insert("lead_id".to_string(), Value::String(v));
    }
    if let Some(v) = args.contact_name {
        body.insert("contact_name".to_string(), Value::String(v));
    }
    if let Some(v) = args.objective {
        body.insert("objective".to_string(), Value::String(v));
    }
    if let Some(v) = args.notes {
        body.insert("notes".to_string(), Value::String(v));
    }
    if !args.required_questions.is_empty() {
        body.insert(
            "required_questions".to_string(),
            Value::Array(
                args.required_questions
                    .into_iter()
                    .map(Value::String)
                    .collect(),
            ),
        );
    }
    if let Some(v) = args.success_criteria {
        body.insert("success_criteria".to_string(), Value::String(v));
    }
    if let Some(v) = args.scheduled_for {
        let ms = parse_timestamp_ms(&v)?;
        body.insert("scheduled_for".to_string(), Value::Number(ms.into()));
    }
    if let Some(v) = args.timezone {
        body.insert("scheduled_timezone".to_string(), Value::String(v));
    }
    if let Some(v) = args.idempotency_key {
        body.insert("idempotency_key".to_string(), Value::String(v));
    }

    let use_mcp = match args.via {
        CallTransport::Mcp => true,
        CallTransport::Rest => false,
        CallTransport::Auto => {
            let has_mcp_only_fields =
                body.contains_key("required_questions") || body.contains_key("success_criteria");
            if has_mcp_only_fields || !body.contains_key("channel_id") {
                true
            } else {
                match api.resolve_any_credential().await {
                    Ok(cred) => !cred.is_api_key(),
                    Err(_) => false,
                }
            }
        }
    };

    if use_mcp {
        body.insert("confirmed".to_string(), Value::Bool(api.cfg.confirm));
        let payload = Value::Object(body);
        if api.cfg.dry_run {
            return print_json(
                &json!({
                    "dry_run": true,
                    "transport": "mcp",
                    "tool": "create_outbound_call",
                    "arguments": payload,
                }),
                format != OutputFormat::Json,
            );
        }
        if !api.cfg.confirm {
            return Err(AppError::Validation(
                "Placing an outbound call via MCP requires explicit `--confirm` (or `--yes`). Use `--dry-run` to preview first."
                    .to_string(),
            ));
        }
        let cred = api.resolve_any_credential().await?;
        let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
        let res = mcp.call_tool("create_outbound_call", payload).await?;
        return print_json(&res, format != OutputFormat::Json);
    }

    let payload = Value::Object(body);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "rest",
                "method": "POST",
                "url": format!("{}/v1/outbound-calls", api.cfg.api_url),
                "body": payload,
            }),
            format != OutputFormat::Json,
        );
    }

    let (_status, res) = api
        .post_workspace_json("/v1/outbound-calls", &payload)
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_bulk(
    api: &ApiHttpClient,
    args: CallsBulkArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let raw = parse_json_file_or_stdin(&args.file)?;
    let payload = match raw {
        Value::Array(items) => json!({ "calls": items }),
        Value::Object(map) if map.contains_key("calls") => Value::Object(map),
        _ => {
            return Err(AppError::Validation(
                "Bulk file must be a JSON object `{\"calls\": [...]}` or a JSON array of call objects."
                    .to_string(),
            ));
        }
    };

    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "rest",
                "method": "POST",
                "url": format!("{}/v1/outbound-calls/bulk", api.cfg.api_url),
                "body": payload,
            }),
            format != OutputFormat::Json,
        );
    }

    let (_status, res) = api
        .post_workspace_json("/v1/outbound-calls/bulk", &payload)
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_update(
    api: &ApiHttpClient,
    args: CallsUpdateArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut params = Map::new();
    params.insert("job_id".to_string(), Value::String(args.job_id));
    if let Some(v) = args.objective {
        params.insert("objective".to_string(), Value::String(v));
    }
    if let Some(v) = args.notes {
        params.insert("notes".to_string(), Value::String(v));
    }
    if !args.required_questions.is_empty() {
        params.insert(
            "required_questions".to_string(),
            Value::Array(
                args.required_questions
                    .into_iter()
                    .map(Value::String)
                    .collect(),
            ),
        );
    }
    if let Some(v) = args.success_criteria {
        params.insert("success_criteria".to_string(), Value::String(v));
    }
    let payload = Value::Object(params);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "mcp",
                "tool": "update_outbound_call_context",
                "arguments": payload,
            }),
            format != OutputFormat::Json,
        );
    }
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp
        .call_tool("update_outbound_call_context", payload)
        .await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_reschedule(
    api: &ApiHttpClient,
    args: CallsRescheduleArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let ms = parse_timestamp_ms(&args.scheduled_for)?;
    let mut params = Map::new();
    params.insert("job_id".to_string(), Value::String(args.job_id));
    params.insert("scheduled_for".to_string(), Value::Number(ms.into()));
    if let Some(tz) = args.timezone {
        params.insert("scheduled_timezone".to_string(), Value::String(tz));
    }
    let payload = Value::Object(params);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "mcp",
                "tool": "reschedule_outbound_call",
                "arguments": payload,
            }),
            format != OutputFormat::Json,
        );
    }
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp.call_tool("reschedule_outbound_call", payload).await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_cancel(
    api: &ApiHttpClient,
    args: CallsCancelArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut params = Map::new();
    params.insert("job_id".to_string(), Value::String(args.job_id));
    if let Some(reason) = args.reason {
        params.insert("reason".to_string(), Value::String(reason));
    }
    let payload = Value::Object(params);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "mcp",
                "tool": "cancel_outbound_call",
                "arguments": payload,
            }),
            format != OutputFormat::Json,
        );
    }
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp.call_tool("cancel_outbound_call", payload).await?;
    print_json(&res, format != OutputFormat::Json)
}

async fn run_retry(
    api: &ApiHttpClient,
    args: CallsRetryArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let payload = json!({ "job_id": args.job_id });
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "mcp",
                "tool": "retry_outbound_call",
                "arguments": payload,
            }),
            format != OutputFormat::Json,
        );
    }
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp.call_tool("retry_outbound_call", payload).await?;
    print_json(&res, format != OutputFormat::Json)
}

fn str_field(obj: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(s) = obj.get(*key).and_then(Value::as_str) {
            return s.to_string();
        }
    }
    "-".to_string()
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

use serde_json::{Value, json};

use crate::cli::{McpArgs, McpCallArgs, McpCommand};
use crate::commands::parse_json_file_or_stdin;
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::mcp_client::McpClient;
use crate::output::{OutputFormat, make_table, print_json};

pub async fn run(api: &ApiHttpClient, args: McpArgs, format: OutputFormat) -> Result<(), AppError> {
    match args.command {
        McpCommand::Tools => run_tools(api, format).await,
        McpCommand::Call(c) => run_call(api, c, format).await,
    }
}

async fn run_tools(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp.list_tools().await?;

    if format == OutputFormat::Json {
        return print_json(&res, false);
    }

    if let Some(tools) = res.get("tools").and_then(Value::as_array) {
        let mut table = make_table(&["Tool", "Description"]);
        for t in tools {
            let name = t.get("name").and_then(Value::as_str).unwrap_or("-");
            let desc = t.get("description").and_then(Value::as_str).unwrap_or("-");
            table.add_row(vec![name.to_string(), desc.to_string()]);
        }
        println!("{table}");
        return Ok(());
    }

    print_json(&res, true)
}

async fn run_call(
    api: &ApiHttpClient,
    args: McpCallArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut parsed = if args.args == "-" {
        parse_json_file_or_stdin("-")?
    } else if let Some(path) = args.args.strip_prefix('@') {
        parse_json_file_or_stdin(path)?
    } else {
        serde_json::from_str::<Value>(&args.args)
            .map_err(|e| AppError::Validation(format!("Invalid `--args` JSON: {e}")))?
    };

    if !parsed.is_object() {
        return Err(AppError::Validation(
            "`--args` must evaluate to a JSON object.".to_string(),
        ));
    }
    if api.cfg.confirm
        && let Some(obj) = parsed.as_object_mut()
    {
        obj.entry("confirmed".to_string())
            .or_insert(Value::Bool(true));
    }

    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "transport": "mcp",
                "url": api.cfg.mcp_url,
                "tool": args.tool,
                "arguments": parsed,
            }),
            format != OutputFormat::Json,
        );
    }

    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
    let res = mcp.call_tool(&args.tool, parsed).await?;
    print_json(&res, format != OutputFormat::Json)
}

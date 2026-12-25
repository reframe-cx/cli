use serde_json::json;

use crate::cli::{WorkspaceArgs, WorkspaceCommand};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::mcp_client::McpClient;
use crate::output::{OutputFormat, print_json};

pub async fn run(
    api: &ApiHttpClient,
    args: WorkspaceArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let cred = api.resolve_any_credential().await?;
    let mut mcp = McpClient::new(api, cred.raw_secret().to_string());

    match args.command {
        WorkspaceCommand::Status => {
            let res = mcp.call_tool("get_client_mcp_status", json!({})).await?;
            print_json(&res, format != OutputFormat::Json)
        }
        WorkspaceCommand::Settings => {
            let res = mcp.call_tool("get_connection_settings", json!({})).await?;
            print_json(&res, format != OutputFormat::Json)
        }
        WorkspaceCommand::Use(u) => {
            let payload = json!({
                "workspace_id": u.workspace_id,
                "default_channel_id": u.channel_id,
                "confirmed": api.cfg.confirm,
            });
            if api.cfg.dry_run {
                return print_json(
                    &json!({
                        "dry_run": true,
                        "transport": "mcp",
                        "tool": "update_connection_settings",
                        "arguments": payload,
                    }),
                    format != OutputFormat::Json,
                );
            }
            if !api.cfg.confirm {
                return Err(AppError::Validation(
                    "Switching workspace and default outbound channel requires explicit `--confirm` (or `--yes`)."
                        .to_string(),
                ));
            }
            let res = mcp.call_tool("update_connection_settings", payload).await?;
            print_json(&res, format != OutputFormat::Json)
        }
    }
}

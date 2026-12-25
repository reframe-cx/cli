use serde_json::{Value, json};

use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::mcp_client::McpClient;
use crate::output::{OutputFormat, make_table, print_json};

pub async fn run(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let mut checks: Vec<Value> = Vec::new();
    let mut table = make_table(&["Check", "Status", "Detail"]);

    // 1. Public API health
    let health_url = format!("{}/api/v1/health", api.cfg.site_url);
    match api.get_json(&health_url, true).await {
        Ok(v) => {
            let status = v
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("operational");
            checks.push(
                json!({"check": "public_api", "ok": true, "url": health_url, "status": status}),
            );
            table.add_row(vec![
                "Public API".to_string(),
                "ok".to_string(),
                format!("{health_url} ({status})"),
            ]);
        }
        Err(err) => {
            checks.push(json!({"check": "public_api", "ok": false, "url": health_url, "error": err.to_string()}));
            table.add_row(vec![
                "Public API".to_string(),
                "fail".to_string(),
                err.to_string(),
            ]);
        }
    }

    // 2. Client MCP health
    let mcp_health = api.cfg.mcp_url.trim_end_matches('/').to_string() + "/health";
    match api.get_json(&mcp_health, false).await {
        Ok(v) => {
            let server = v
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or("reframe-client-mcp");
            checks.push(
                json!({"check": "mcp_health", "ok": true, "url": mcp_health, "server": server}),
            );
            table.add_row(vec![
                "Client MCP".to_string(),
                "ok".to_string(),
                format!("{mcp_health} ({server})"),
            ]);
        }
        Err(err) => {
            checks.push(json!({"check": "mcp_health", "ok": false, "url": mcp_health, "error": err.to_string()}));
            table.add_row(vec![
                "Client MCP".to_string(),
                "fail".to_string(),
                err.to_string(),
            ]);
        }
    }

    // 3. Local credentials + authenticated workspace probe
    match api.resolve_any_credential().await {
        Ok(cred) => {
            let mut mcp = McpClient::new(api, cred.raw_secret().to_string());
            match mcp.call_tool("get_client_mcp_status", json!({})).await {
                Ok(status_doc) => {
                    let ws = status_doc
                        .get("workspace_id")
                        .and_then(Value::as_str)
                        .unwrap_or("-");
                    let kind = status_doc
                        .get("token_kind")
                        .and_then(Value::as_str)
                        .unwrap_or("-");
                    checks.push(json!({
                        "check": "auth",
                        "ok": true,
                        "workspace_id": ws,
                        "token_kind": kind,
                        "scopes": status_doc.get("scopes"),
                    }));
                    table.add_row(vec![
                        "Authentication".to_string(),
                        "ok".to_string(),
                        format!("workspace={ws}, kind={kind}"),
                    ]);
                }
                Err(err) => {
                    checks.push(json!({"check": "auth", "ok": false, "error": err.to_string()}));
                    table.add_row(vec![
                        "Authentication".to_string(),
                        "fail".to_string(),
                        err.to_string(),
                    ]);
                }
            }
        }
        Err(_) => {
            checks.push(json!({
                "check": "auth",
                "ok": false,
                "status": "not_authenticated",
                "hint": "Run `reframe auth login` or `reframe auth login --with-api-key`.",
            }));
            table.add_row(vec![
                "Authentication".to_string(),
                "unauthenticated".to_string(),
                "Run `reframe auth login` or `reframe auth login --with-api-key`".to_string(),
            ]);
        }
    }

    let report = json!({
        "cli_version": env!("CARGO_PKG_VERSION"),
        "profile": api.cfg.profile,
        "checks": checks,
    });

    if format == OutputFormat::Json {
        return print_json(&report, false);
    }

    println!(
        "reframe {} (profile: {})",
        env!("CARGO_PKG_VERSION"),
        api.cfg.profile
    );
    println!("{table}");
    Ok(())
}

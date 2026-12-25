use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use serde_json::{Value, json};

use crate::error::AppError;
use crate::http_client::{ApiHttpClient, response_to_error};

const MCP_PROTOCOL_VERSION: &str = "2025-11-25";

pub struct McpClient<'a> {
    api: &'a ApiHttpClient,
    bearer_token: String,
    session_id: Option<String>,
    next_id: u64,
}

impl<'a> McpClient<'a> {
    pub fn new(api: &'a ApiHttpClient, bearer_token: String) -> Self {
        Self {
            api,
            bearer_token,
            session_id: None,
            next_id: 1,
        }
    }

    pub async fn initialize(&mut self) -> Result<Value, AppError> {
        let params = json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "reframe-cli",
                "version": env!("CARGO_PKG_VERSION"),
            }
        });
        let result = self.rpc("initialize", Some(params)).await?;
        let _ = self.notify("notifications/initialized", None).await;
        Ok(result)
    }

    pub async fn list_tools(&mut self) -> Result<Value, AppError> {
        self.initialize().await?;
        self.rpc("tools/list", Some(json!({}))).await
    }

    pub async fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, AppError> {
        self.initialize().await?;
        let result = self
            .rpc(
                "tools/call",
                Some(json!({
                    "name": name,
                    "arguments": arguments,
                })),
            )
            .await?;

        if result.get("isError").and_then(Value::as_bool) == Some(true) {
            let msg = extract_tool_text(&result)
                .unwrap_or_else(|| "MCP tool call returned an error".to_string());
            let is_auth = msg.to_ascii_lowercase().contains("missing required scope")
                || msg.to_ascii_lowercase().contains("reconnect reframe")
                || msg.to_ascii_lowercase().contains("unauthorized");
            return Err(AppError::Mcp {
                message: msg,
                is_auth,
            });
        }

        if let Some(structured) = result.get("structuredContent")
            && !structured.is_null()
        {
            return Ok(structured.clone());
        }
        if let Some(text) = extract_tool_text(&result) {
            if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                return Ok(parsed);
            }
            return Ok(json!({ "text": text }));
        }
        Ok(result)
    }

    async fn notify(&self, method: &str, params: Option<Value>) -> Result<(), AppError> {
        let mut payload = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(p) = params {
            payload["params"] = p;
        }
        let mut req = self
            .api
            .client
            .post(&self.api.cfg.mcp_url)
            .header(
                AUTHORIZATION,
                ApiHttpClient::bearer_header(&self.bearer_token)?,
            )
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json, text/event-stream")
            .header("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
            .json(&payload);
        if let Some(sid) = &self.session_id {
            req = req.header("Mcp-Session-Id", sid);
        }
        let _ = req.send().await;
        Ok(())
    }

    async fn rpc(&mut self, method: &str, params: Option<Value>) -> Result<Value, AppError> {
        let id = self.next_id;
        self.next_id += 1;

        let mut payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(p) = params {
            payload["params"] = p;
        }

        let mut req = self
            .api
            .client
            .post(&self.api.cfg.mcp_url)
            .header(
                AUTHORIZATION,
                ApiHttpClient::bearer_header(&self.bearer_token)?,
            )
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json, text/event-stream")
            .header("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
            .json(&payload);
        if let Some(sid) = &self.session_id {
            req = req.header("Mcp-Session-Id", sid);
        }

        let resp = req.send().await?;
        let status = resp.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(AppError::Auth(format!(
                "MCP authentication failed (HTTP {}). Run `reframe auth login` or verify your token/API key.",
                status.as_u16()
            )));
        }
        if !status.is_success() {
            return Err(response_to_error(resp).await);
        }

        if let Some(sid) = resp
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.session_id = Some(sid.to_string());
        }

        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let body = resp.text().await?;

        let rpc_envelope: Value = if content_type.contains("text/event-stream") {
            parse_sse_json_rpc(&body, id)?
        } else {
            serde_json::from_str(&body).map_err(|err| AppError::Mcp {
                message: format!("Invalid JSON-RPC response from MCP server: {err}"),
                is_auth: false,
            })?
        };

        if let Some(err_obj) = rpc_envelope.get("error") {
            let msg = err_obj
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("MCP JSON-RPC error")
                .to_string();
            return Err(AppError::Mcp {
                message: msg,
                is_auth: false,
            });
        }

        rpc_envelope
            .get("result")
            .cloned()
            .ok_or_else(|| AppError::Mcp {
                message: "MCP JSON-RPC response missing `result`".to_string(),
                is_auth: false,
            })
    }
}

fn extract_tool_text(result: &Value) -> Option<String> {
    let items = result.get("content")?.as_array()?;
    let texts: Vec<&str> = items
        .iter()
        .filter_map(|item| item.get("text").and_then(Value::as_str))
        .collect();
    if texts.is_empty() {
        None
    } else {
        Some(texts.join("\n"))
    }
}

fn parse_sse_json_rpc(body: &str, expected_id: u64) -> Result<Value, AppError> {
    let mut last_valid: Option<Value> = None;
    let mut data_lines: Vec<&str> = Vec::new();

    for line in body.lines().chain(std::iter::once("")) {
        if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.trim_start());
        } else if line.trim().is_empty() && !data_lines.is_empty() {
            let joined = data_lines.join("\n");
            data_lines.clear();
            if let Ok(parsed) = serde_json::from_str::<Value>(&joined) {
                if parsed.get("id").and_then(Value::as_u64) == Some(expected_id) {
                    return Ok(parsed);
                }
                last_valid = Some(parsed);
            }
        }
    }

    last_valid.ok_or_else(|| AppError::Mcp {
        message: "No JSON-RPC payload found in MCP SSE stream".to_string(),
        is_auth: false,
    })
}

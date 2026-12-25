use serde_json::{Map, Value, json};

use crate::cli::{A2aArgs, A2aAskArgs, A2aCommand};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::output::{OutputFormat, print_json};

pub async fn run(api: &ApiHttpClient, args: A2aArgs, format: OutputFormat) -> Result<(), AppError> {
    match args.command {
        A2aCommand::Card => {
            let url = format!("{}/.well-known/agent-card.json", api.cfg.site_url);
            let card = api.get_json(&url, false).await?;
            if format == OutputFormat::Json {
                return print_json(&card, false);
            }
            let name = card
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Reframe CX Agent");
            let version = card.get("version").and_then(Value::as_str).unwrap_or("-");
            let endpoint = card.get("url").and_then(Value::as_str).unwrap_or("-");
            println!("{name} (v{version})");
            println!("Endpoint: {endpoint}");
            if let Some(desc) = card.get("description").and_then(Value::as_str) {
                println!("\n{desc}");
            }
            if let Some(skills) = card.get("skills").and_then(Value::as_array) {
                println!("\nSkills:");
                for s in skills {
                    let id = s.get("id").and_then(Value::as_str).unwrap_or("-");
                    let sname = s.get("name").and_then(Value::as_str).unwrap_or("-");
                    println!("  - {id}: {sname}");
                }
            }
            Ok(())
        }
        A2aCommand::Ask(ask) => run_ask(api, ask, format).await,
    }
}

async fn run_ask(
    api: &ApiHttpClient,
    args: A2aAskArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let text = args.message.join(" ").trim().to_string();
    if text.is_empty() {
        return Err(AppError::Validation(
            "Provide a prompt message, e.g. `reframe a2a ask \"Pricing in Egypt\"`.".to_string(),
        ));
    }

    let mut parts = vec![json!({ "text": text })];
    let mut data = Map::new();
    if let Some(skill) = args.skill {
        data.insert("skill".to_string(), Value::String(skill));
    }
    if let Some(market) = args.market {
        data.insert(
            "market".to_string(),
            Value::String(market.as_api_str().to_string()),
        );
    }
    if let Some(billing) = args.billing {
        data.insert(
            "billing".to_string(),
            Value::String(billing.as_api_str().to_string()),
        );
    }
    if let Some(locale) = args.locale {
        data.insert("locale".to_string(), Value::String(locale));
    }
    if !data.is_empty() {
        parts.push(json!({ "data": Value::Object(data) }));
    }

    let payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "SendMessage",
        "params": {
            "message": {
                "parts": parts,
            }
        }
    });

    let url = format!("{}/api/v1/a2a", api.cfg.site_url);
    let resp = api.post_public_json(&url, &payload).await?;

    if let Some(err) = resp.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("A2A request failed")
            .to_string();
        return Err(AppError::Runtime(msg));
    }

    if format == OutputFormat::Json {
        return print_json(&resp, false);
    }

    let markdown = resp
        .pointer("/result/task/status/message/parts/0/text")
        .and_then(Value::as_str)
        .or_else(|| {
            resp.pointer("/result/status/message/parts/0/text")
                .and_then(Value::as_str)
        });

    if let Some(md) = markdown {
        println!("{md}");
        Ok(())
    } else {
        print_json(&resp, true)
    }
}

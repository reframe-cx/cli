use serde_json::{Value, json};
use url::Url;

use crate::cli::{DiscoverArgs, DiscoverTarget, DocsArgs, PlansArgs, SearchArgs};
use crate::config::{DEFAULT_API_VERSION, RuntimeConfig};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::output::{OutputFormat, make_table, print_json};

pub fn run_version(cfg: &RuntimeConfig, format: OutputFormat) -> Result<(), AppError> {
    let payload = json!({
        "name": "reframe",
        "version": env!("CARGO_PKG_VERSION"),
        "api_version": DEFAULT_API_VERSION,
        "profile": cfg.profile,
        "site_url": cfg.site_url,
        "api_url": cfg.api_url,
        "mcp_url": cfg.mcp_url,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    });
    if format == OutputFormat::Json {
        return print_json(&payload, false);
    }
    println!("reframe {}", env!("CARGO_PKG_VERSION"));
    println!("API version : {DEFAULT_API_VERSION}");
    println!("Site URL    : {}", cfg.site_url);
    println!("API URL     : {}", cfg.api_url);
    println!("MCP URL     : {}", cfg.mcp_url);
    println!("Profile     : {}", cfg.profile);
    println!(
        "Platform    : {}/{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    Ok(())
}

pub async fn run_health(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let url = format!("{}/api/v1/health", api.cfg.site_url);
    let data = api.get_json(&url, true).await?;

    if format == OutputFormat::Json {
        return print_json(&data, false);
    }

    let ok = data.get("ok").and_then(Value::as_bool).unwrap_or(false);
    let service = data
        .get("service")
        .and_then(Value::as_str)
        .unwrap_or("reframe-api");
    let status = data
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let version = data.get("version").and_then(Value::as_str).unwrap_or("v1");

    let mut table = make_table(&["Service", "Status", "Version", "OK"]);
    table.add_row(vec![
        service.to_string(),
        status.to_string(),
        version.to_string(),
        ok.to_string(),
    ]);
    println!("{table}");
    Ok(())
}

pub async fn run_plans(
    api: &ApiHttpClient,
    args: PlansArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut url = Url::parse(&format!("{}/api/v1/plans", api.cfg.site_url))
        .map_err(|e| AppError::Validation(format!("Invalid site URL: {e}")))?;
    {
        let mut pairs = url.query_pairs_mut();
        if let Some(market) = args.market {
            pairs.append_pair("market", market.as_api_str());
        }
        if let Some(billing) = args.billing {
            pairs.append_pair("billing", billing.as_api_str());
        }
    }

    let data = api.get_json(url.as_str(), true).await?;
    if format == OutputFormat::Json {
        return print_json(&data, false);
    }

    let mut table = make_table(&[
        "Market",
        "Currency",
        "Starter (mo / yr)",
        "Starter Min / Extra",
        "Growth (mo / yr)",
        "Growth Min / Extra",
    ]);

    if let Some(markets) = data.get("markets").and_then(Value::as_array) {
        for m in markets {
            let market = m.get("market").and_then(Value::as_str).unwrap_or("-");
            let currency = m.get("currency").and_then(Value::as_str).unwrap_or("-");
            let starter = m.get("starter");
            let growth = m.get("growth");

            let s_price = format!(
                "{} / {}",
                fmt_num(starter.and_then(|v| v.get("monthly"))),
                fmt_num(starter.and_then(|v| v.get("yearly")))
            );
            let s_min = format!(
                "{} min ({}/min)",
                fmt_num(starter.and_then(|v| v.get("includedMinutes"))),
                fmt_num(starter.and_then(|v| v.get("extraMinute")))
            );
            let g_price = format!(
                "{} / {}",
                fmt_num(growth.and_then(|v| v.get("monthly"))),
                fmt_num(growth.and_then(|v| v.get("yearly")))
            );
            let g_min = format!(
                "{} min ({}/min)",
                fmt_num(growth.and_then(|v| v.get("includedMinutes"))),
                fmt_num(growth.and_then(|v| v.get("extraMinute")))
            );

            table.add_row(vec![
                market.to_string(),
                currency.to_string(),
                s_price,
                s_min,
                g_price,
                g_min,
            ]);
        }
    }

    println!("{table}");
    if let Some(discount) = data.get("annualDiscountPercent").and_then(Value::as_i64) {
        println!("Annual discount : {discount}%");
    }
    if let Some(trial) = data.get("freeTrial") {
        let cc = trial
            .get("creditCardRequired")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let trial_url = trial.get("url").and_then(Value::as_str).unwrap_or("");
        println!(
            "Free trial      : {} ({trial_url})",
            if cc {
                "Credit card required"
            } else {
                "No credit card required"
            }
        );
    }
    Ok(())
}

pub async fn run_search(
    api: &ApiHttpClient,
    args: SearchArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let query = args.query.join(" ").trim().to_string();
    if query.is_empty() {
        return Err(AppError::Validation(
            "Provide a search query, e.g. `reframe search \"outbound calls\"`.".to_string(),
        ));
    }

    let mut url = Url::parse(&format!("{}/.well-known/search", api.cfg.site_url))
        .map_err(|e| AppError::Validation(format!("Invalid site URL: {e}")))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("q", &query);
        if let Some(limit) = args.limit {
            pairs.append_pair("limit", &limit.to_string());
        }
        if let Some(locale) = args.locale.as_deref() {
            pairs.append_pair("locale", locale);
        }
    }

    if format == OutputFormat::Json {
        let data = api.get_json(url.as_str(), false).await?;
        return print_json(&data, false);
    }

    let (markdown, _) = api
        .get_text(url.as_str(), "text/markdown, text/plain")
        .await?;
    println!("{markdown}");
    Ok(())
}

pub async fn run_docs(
    api: &ApiHttpClient,
    args: DocsArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let normalized = if args.path.starts_with('/') {
        args.path.clone()
    } else {
        format!("/{}", args.path)
    };
    let url = format!("{}{}", api.cfg.site_url, normalized);
    let (body, content_type) = api
        .get_text(&url, "text/markdown, text/plain;q=0.9, */*;q=0.1")
        .await?;

    if format == OutputFormat::Json {
        return print_json(
            &json!({
                "url": url,
                "content_type": content_type,
                "markdown": body,
            }),
            false,
        );
    }
    println!("{body}");
    Ok(())
}

pub async fn run_discover(
    api: &ApiHttpClient,
    args: DiscoverArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let base = &api.cfg.site_url;
    let endpoints: Vec<(&str, String)> = match args.only {
        DiscoverTarget::All => vec![
            ("api_catalog", format!("{base}/.well-known/api-catalog")),
            ("ard", format!("{base}/.well-known/ard.json")),
            (
                "mcp_server_card",
                format!("{base}/.well-known/mcp/server-card.json"),
            ),
            (
                "a2a_agent_card",
                format!("{base}/.well-known/agent-card.json"),
            ),
            (
                "oauth_authorization_server",
                format!("{base}/.well-known/oauth-authorization-server"),
            ),
            (
                "agent_skills",
                format!("{base}/.well-known/agent-skills/index.json"),
            ),
        ],
        DiscoverTarget::ApiCatalog => {
            vec![("api_catalog", format!("{base}/.well-known/api-catalog"))]
        }
        DiscoverTarget::Ard => vec![("ard", format!("{base}/.well-known/ard.json"))],
        DiscoverTarget::Openapi => vec![("openapi", format!("{base}/.well-known/openapi.json"))],
        DiscoverTarget::Mcp => vec![(
            "mcp_server_card",
            format!("{base}/.well-known/mcp/server-card.json"),
        )],
        DiscoverTarget::A2a => vec![(
            "a2a_agent_card",
            format!("{base}/.well-known/agent-card.json"),
        )],
        DiscoverTarget::Oauth => vec![(
            "oauth_authorization_server",
            format!("{base}/.well-known/oauth-authorization-server"),
        )],
        DiscoverTarget::Skills => vec![(
            "agent_skills",
            format!("{base}/.well-known/agent-skills/index.json"),
        )],
    };

    if endpoints.len() == 1 {
        let (_, url) = &endpoints[0];
        let data = api.get_json(url, false).await?;
        return print_json(&data, format != OutputFormat::Json);
    }

    let mut summary = serde_json::Map::new();
    let mut table = make_table(&["Surface", "URL", "Status"]);
    for (name, url) in endpoints {
        match api.get_json(&url, false).await {
            Ok(doc) => {
                summary.insert(
                    name.to_string(),
                    json!({ "url": url, "ok": true, "document": doc }),
                );
                table.add_row(vec![name.to_string(), url, "ok".to_string()]);
            }
            Err(err) => {
                summary.insert(
                    name.to_string(),
                    json!({ "url": url, "ok": false, "error": err.to_string() }),
                );
                table.add_row(vec![name.to_string(), url, format!("error: {err}")]);
            }
        }
    }

    if format == OutputFormat::Json {
        return print_json(&Value::Object(summary), false);
    }
    println!("{table}");
    println!(
        "Tip: inspect one surface in full with `reframe discover --only openapi|mcp|a2a|oauth|ard|skills`."
    );
    Ok(())
}

fn fmt_num(val: Option<&Value>) -> String {
    match val {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => "-".to_string(),
    }
}

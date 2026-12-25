use serde_json::{Map, Value, json};

use crate::cli::{LeadsArgs, LeadsCommand, LeadsCreateArgs};
use crate::commands::{parse_json_file_or_stdin, parse_kv_pairs};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::output::{OutputFormat, print_json};

pub async fn run(
    api: &ApiHttpClient,
    args: LeadsArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    match args.command {
        LeadsCommand::Create(c) => run_create(api, c, format).await,
    }
}

async fn run_create(
    api: &ApiHttpClient,
    args: LeadsCreateArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut body = if let Some(file) = args.file.as_deref() {
        match parse_json_file_or_stdin(file)? {
            Value::Object(map) => map,
            _ => {
                return Err(AppError::Validation(
                    "Lead payload JSON must be an object.".to_string(),
                ));
            }
        }
    } else {
        Map::new()
    };

    insert_opt_str(&mut body, "caller_name", args.caller_name);
    insert_opt_str(&mut body, "mobile", args.mobile);
    insert_opt_str(&mut body, "email", args.email);
    insert_opt_str(&mut body, "company", args.company);
    insert_opt_str(&mut body, "city", args.city);
    insert_opt_str(&mut body, "service_interest", args.service_interest);
    insert_opt_str(&mut body, "requirements", args.requirements);
    insert_opt_str(
        &mut body,
        "preferred_callback_time",
        args.preferred_callback_time,
    );
    insert_opt_str(&mut body, "urgency", args.urgency);
    if let Some(v) = args.pricing_asked {
        body.insert("pricing_asked".to_string(), Value::Bool(v));
    }
    if let Some(v) = args.callback_requested {
        body.insert("callback_requested".to_string(), Value::Bool(v));
    }
    insert_opt_str(&mut body, "special_notes", args.special_notes);
    insert_opt_str(&mut body, "stage_key", args.stage_key);
    insert_opt_str(&mut body, "owner_user_id", args.owner_user_id);
    insert_opt_str(&mut body, "assigned_team_id", args.assigned_team_id);
    insert_opt_str(
        &mut body,
        "default_phone_country",
        args.default_phone_country,
    );
    insert_opt_str(&mut body, "external_id", args.external_id);
    insert_opt_str(&mut body, "idempotency_key", args.idempotency_key);

    if !args.metadata.is_empty() {
        let mut meta = match body.remove("metadata") {
            Some(Value::Object(existing)) => existing,
            _ => Map::new(),
        };
        for (k, v) in parse_kv_pairs(&args.metadata)? {
            meta.insert(k, v);
        }
        body.insert("metadata".to_string(), Value::Object(meta));
    }

    if body.is_empty() {
        return Err(AppError::Validation(
            "Provide lead fields (e.g. --name, --mobile, --email) or `--file <lead.json|->`."
                .to_string(),
        ));
    }

    let payload = Value::Object(body);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "method": "POST",
                "url": format!("{}/v1/leads", api.cfg.api_url),
                "body": payload,
            }),
            format != OutputFormat::Json,
        );
    }

    let (_status, res) = api.post_workspace_json("/v1/leads", &payload).await?;
    print_json(&res, format != OutputFormat::Json)
}

fn insert_opt_str(map: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(v) = value {
        map.insert(key.to_string(), Value::String(v));
    }
}

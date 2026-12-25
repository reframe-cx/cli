use serde_json::{Map, Value, json};

use crate::cli::{MessagesArgs, MessagesCommand, MessagesSendArgs};
use crate::commands::{parse_json_file_or_stdin, parse_kv_pairs, parse_string_kv_pairs};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::output::{OutputFormat, print_json};

pub async fn run(
    api: &ApiHttpClient,
    args: MessagesArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    match args.command {
        MessagesCommand::Send(s) => run_send(api, s, format).await,
    }
}

async fn run_send(
    api: &ApiHttpClient,
    args: MessagesSendArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let mut body = if let Some(file) = args.file.as_deref() {
        match parse_json_file_or_stdin(file)? {
            Value::Object(map) => map,
            _ => {
                return Err(AppError::Validation(
                    "Message payload JSON must be an object.".to_string(),
                ));
            }
        }
    } else {
        Map::new()
    };

    // Contact selector
    let contact_selectors = [
        args.phone.is_some(),
        args.email.is_some(),
        args.contact_id.is_some(),
    ]
    .into_iter()
    .filter(|b| *b)
    .count();
    if contact_selectors > 1 {
        return Err(AppError::Validation(
            "Provide at most one of `--phone`, `--email`, or `--contact-id`.".to_string(),
        ));
    }
    if let Some(phone) = args.phone {
        body.insert("contact".to_string(), json!({ "phone": phone }));
    } else if let Some(email) = args.email {
        body.insert("contact".to_string(), json!({ "email": email }));
    } else if let Some(contact_id) = args.contact_id {
        body.insert("contact".to_string(), json!({ "contactId": contact_id }));
    }

    // Via selector
    if args.channel_id.is_some() && args.platform.is_some() {
        return Err(AppError::Validation(
            "Provide only one of `--channel-id` or `--platform`.".to_string(),
        ));
    }
    if let Some(channel_id) = args.channel_id {
        body.insert("via".to_string(), json!({ "channelId": channel_id }));
    } else if let Some(platform) = args.platform {
        body.insert("via".to_string(), json!({ "platform": platform }));
    }

    // Payload selector
    let payload_kinds = [
        args.text.is_some(),
        args.template_id.is_some(),
        args.media_url.is_some(),
    ]
    .into_iter()
    .filter(|b| *b)
    .count();
    if payload_kinds > 1 {
        return Err(AppError::Validation(
            "Provide only one of `--text`, `--template-id`, or `--media-url`.".to_string(),
        ));
    }
    if let Some(text) = args.text {
        body.insert(
            "payload".to_string(),
            json!({ "type": "text", "text": text }),
        );
    } else if let Some(template_id) = args.template_id {
        let mut p = Map::new();
        p.insert("type".to_string(), Value::String("template".to_string()));
        p.insert("templateId".to_string(), Value::String(template_id));
        if !args.template_vars.is_empty() {
            p.insert(
                "variables".to_string(),
                Value::Object(parse_string_kv_pairs(&args.template_vars)?),
            );
        }
        body.insert("payload".to_string(), Value::Object(p));
    } else if let Some(media_url) = args.media_url {
        let mut p = Map::new();
        p.insert("type".to_string(), Value::String("media".to_string()));
        p.insert("url".to_string(), Value::String(media_url));
        if let Some(caption) = args.caption {
            p.insert("caption".to_string(), Value::String(caption));
        }
        body.insert("payload".to_string(), Value::Object(p));
    }

    if let Some(ext) = args.external_id {
        body.insert("externalId".to_string(), Value::String(ext));
    }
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

    if !body.contains_key("contact") || !body.contains_key("via") || !body.contains_key("payload") {
        return Err(AppError::Validation(
            "Message requires `contact` (--phone/--email/--contact-id), `via` (--platform/--channel-id), and `payload` (--text/--template-id/--media-url), or `--file`."
                .to_string(),
        ));
    }

    let payload = Value::Object(body);
    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "method": "POST",
                "url": format!("{}/v1/messages", api.cfg.api_url),
                "body": payload,
            }),
            format != OutputFormat::Json,
        );
    }

    let (_status, res) = api.post_workspace_json("/v1/messages", &payload).await?;
    print_json(&res, format != OutputFormat::Json)
}

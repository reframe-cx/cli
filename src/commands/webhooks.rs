use hmac::{Hmac, Mac};
use reqwest::Method;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use serde_json::json;
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::cli::{
    InboundAuthMode, WebhooksArgs, WebhooksCommand, WebhooksTestInboundArgs, WebhooksVerifyArgs,
};
use crate::commands::{read_bytes_or_stdin, read_file_or_stdin};
use crate::error::AppError;
use crate::http_client::ApiHttpClient;
use crate::output::{OutputFormat, print_json};

type HmacSha256 = Hmac<Sha256>;

pub async fn run(
    api: &ApiHttpClient,
    args: WebhooksArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    match args.command {
        WebhooksCommand::TestInbound(t) => run_test_inbound(api, t, format).await,
        WebhooksCommand::Verify(v) => run_verify(v, format),
    }
}

async fn run_test_inbound(
    api: &ApiHttpClient,
    args: WebhooksTestInboundArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let raw_body = read_file_or_stdin(&args.file)?;
    // Validate JSON object client-side before sending.
    let parsed: serde_json::Value = serde_json::from_str(&raw_body)
        .map_err(|e| AppError::Validation(format!("Invalid JSON payload: {e}")))?;
    if !parsed.is_object() {
        return Err(AppError::Validation(
            "Inbound webhook payload must be a top-level JSON object.".to_string(),
        ));
    }

    let mut url = format!("{}/v1/webhooks/inbound/{}", api.cfg.api_url, args.token);
    if args.sample {
        url.push_str("?dry_run=true");
    }

    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

    let mut header_preview: Option<(String, String)> = None;
    match args.auth_mode {
        InboundAuthMode::Header => {
            let secret = args.secret.as_deref().ok_or_else(|| {
                AppError::Validation(
                    "Header auth mode requires `--secret` (or REFRAME_WEBHOOK_SECRET).".to_string(),
                )
            })?;
            let name = args.header_name.as_deref().unwrap_or("X-Webhook-Secret");
            let hn = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| AppError::Validation(format!("Invalid header name `{name}`")))?;
            let hv = HeaderValue::from_str(secret)
                .map_err(|_| AppError::Validation("Invalid webhook secret value".to_string()))?;
            headers.insert(hn, hv);
            header_preview = Some((name.to_string(), "[redacted]".to_string()));
        }
        InboundAuthMode::Hmac => {
            let secret = args.secret.as_deref().ok_or_else(|| {
                AppError::Validation(
                    "HMAC auth mode requires `--secret` (or REFRAME_WEBHOOK_SECRET).".to_string(),
                )
            })?;
            let digest = compute_hmac_sha256_hex(secret.as_bytes(), raw_body.as_bytes())?;
            let sig_value = format!("sha256={digest}");
            let name = args.header_name.as_deref().unwrap_or("X-Signature-256");
            let hn = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| AppError::Validation(format!("Invalid header name `{name}`")))?;
            let hv = HeaderValue::from_str(&sig_value)
                .map_err(|_| AppError::Validation("Invalid signature header value".to_string()))?;
            headers.insert(hn, hv);
            header_preview = Some((name.to_string(), sig_value));
        }
        InboundAuthMode::None => {}
    }

    if api.cfg.dry_run {
        return print_json(
            &json!({
                "dry_run": true,
                "method": "POST",
                "url": url,
                "auth_header": header_preview,
                "body": parsed,
            }),
            format != OutputFormat::Json,
        );
    }

    let (status, res) = api
        .request_raw(Method::POST, &url, headers, raw_body)
        .await?;
    if format == OutputFormat::Json {
        return print_json(&json!({ "status": status, "response": res }), false);
    }
    print_json(&res, true)
}

pub fn run_verify(args: WebhooksVerifyArgs, format: OutputFormat) -> Result<(), AppError> {
    let raw_bytes = read_bytes_or_stdin(&args.file)?;
    let normalized = args
        .signature
        .trim()
        .strip_prefix("sha256=")
        .or_else(|| args.signature.trim().strip_prefix("SHA256="))
        .unwrap_or(args.signature.trim());

    let provided_bytes = hex::decode(normalized)
        .map_err(|_| AppError::Validation("Signature must be a valid 64-character hex SHA-256 digest (optionally prefixed with `sha256=`).".to_string()))?;
    if provided_bytes.len() != 32 {
        return Err(AppError::Validation(
            "Signature must be a 64-character hex SHA-256 digest.".to_string(),
        ));
    }

    let expected_hex = compute_hmac_sha256_hex(args.secret.as_bytes(), &raw_bytes)?;
    let expected_bytes = hex::decode(&expected_hex)
        .map_err(|e| AppError::Runtime(format!("Internal hex error: {e}")))?;

    let valid = bool::from(expected_bytes.ct_eq(&provided_bytes));
    let out = json!({
        "valid": valid,
        "algorithm": "HMAC-SHA256",
    });

    if format == OutputFormat::Json {
        print_json(&out, false)?;
    } else if valid {
        println!("Signature valid (HMAC-SHA256).");
    } else {
        eprintln!("Signature mismatch.");
    }

    if valid {
        Ok(())
    } else {
        Err(AppError::Validation(
            "Webhook signature verification failed.".to_string(),
        ))
    }
}

pub fn compute_hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> Result<String, AppError> {
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|_| AppError::Validation("Invalid HMAC secret key".to_string()))?;
    mac.update(payload);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

use std::io::{IsTerminal, Read};
use std::time::{Duration as StdDuration, Instant};

use chrono::{DateTime, Duration, Utc};
use reqwest::header::ACCEPT;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::cli::{AuthArgs, AuthCommand, AuthLoginArgs};
use crate::credentials::{
    AuthKind, StoredProfileCredentials, delete_profile, list_profiles, load_profile, save_profile,
};
use crate::error::AppError;
use crate::http_client::{
    AGENT_AUTH_CLAIM_GRANT, ApiHttpClient, TokenExchangeResponse, parse_json_response,
};
use crate::mcp_client::McpClient;
use crate::output::{OutputFormat, make_table, print_json, redact_secret};

#[derive(Debug, Deserialize)]
struct ServiceAuthStartResponse {
    id: String,
    claim_token: String,
    claim_token_expires: Option<String>,
    scope: Option<String>,
    claim: ServiceAuthClaim,
}

#[derive(Debug, Deserialize)]
struct ServiceAuthClaim {
    user_code: String,
    verification_uri: String,
    expires_in: Option<u64>,
    interval: Option<u64>,
}

pub async fn run(
    api: &ApiHttpClient,
    args: AuthArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    match args.command {
        AuthCommand::Login(login) => {
            if login.use_api_key {
                run_login_api_key(api, login, format)
            } else {
                run_login_service_auth(api, login, format).await
            }
        }
        AuthCommand::Status => run_status(api, format).await,
        AuthCommand::Refresh => run_refresh(api, format).await,
        AuthCommand::Logout => run_logout(api, format).await,
        AuthCommand::Profiles => run_profiles(api, format),
    }
}

fn run_login_api_key(
    api: &ApiHttpClient,
    args: AuthLoginArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let raw_key = if args.stdin {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        buf.trim().to_string()
    } else if let Some(override_key) = api.cfg.api_key_override.as_deref() {
        override_key.trim().to_string()
    } else if std::io::stdin().is_terminal() {
        rpassword::prompt_password("Paste Reframe workspace API key (rfm_...): ")
            .map_err(|e| AppError::Runtime(format!("Failed to read API key: {e}")))?
            .trim()
            .to_string()
    } else {
        return Err(AppError::Validation(
            "Pass --stdin with piped key or set REFRAME_API_KEY when running non-interactively."
                .to_string(),
        ));
    };

    if !raw_key.starts_with("rfm_") || raw_key.len() < 14 {
        return Err(AppError::Validation(
            "Workspace API keys must start with `rfm_`. Create one in Reframe Settings -> API Keys."
                .to_string(),
        ));
    }

    let existing = load_profile(&api.cfg)?;
    let stored = StoredProfileCredentials {
        kind: AuthKind::ApiKey,
        api_key: Some(raw_key.clone()),
        access_token: existing.as_ref().and_then(|c| c.access_token.clone()),
        access_token_expires_at: existing.as_ref().and_then(|c| c.access_token_expires_at),
        identity_assertion: existing.as_ref().and_then(|c| c.identity_assertion.clone()),
        assertion_expires_at: existing.as_ref().and_then(|c| c.assertion_expires_at),
        scope: existing.as_ref().and_then(|c| c.scope.clone()),
        issuer: existing.as_ref().and_then(|c| c.issuer.clone()),
        updated_at: Utc::now(),
    };
    save_profile(&api.cfg, stored)?;

    let out = json!({
        "ok": true,
        "profile": api.cfg.profile,
        "auth_kind": "api_key",
        "key_preview": redact_secret(&raw_key),
        "credentials_path": api.cfg.credentials_path().display().to_string(),
    });
    if format == OutputFormat::Json {
        return print_json(&out, false);
    }
    println!(
        "Saved workspace API key ({}) to profile `{}`.",
        redact_secret(&raw_key),
        api.cfg.profile
    );
    Ok(())
}

async fn run_login_service_auth(
    api: &ApiHttpClient,
    args: AuthLoginArgs,
    format: OutputFormat,
) -> Result<(), AppError> {
    let identity_url = format!("{}/api/agent-auth/identity", api.cfg.site_url);
    let mut body = serde_json::Map::new();
    body.insert(
        "type".to_string(),
        Value::String("service_auth".to_string()),
    );
    body.insert("client_name".to_string(), Value::String(args.name.clone()));
    if let Some(scope) = args.scope.as_deref()
        && !scope.trim().is_empty()
    {
        body.insert("scope".to_string(), Value::String(scope.trim().to_string()));
    }
    if let Some(hint) = args.login_hint.as_deref()
        && !hint.trim().is_empty()
    {
        body.insert(
            "login_hint".to_string(),
            Value::String(hint.trim().to_string()),
        );
    }

    let resp = api
        .client
        .post(&identity_url)
        .header(ACCEPT, "application/json")
        .json(&Value::Object(body))
        .send()
        .await?;
    let started: ServiceAuthStartResponse =
        serde_json::from_value(parse_json_response(resp).await?)?;

    if args.no_poll {
        // Security: never persist claim_token to disk. Only emit user-facing claim URL & code.
        let payload = json!({
            "ok": true,
            "status": "pending_claim",
            "registration_id": started.id,
            "scope": started.scope,
            "user_code": started.claim.user_code,
            "verification_uri": started.claim.verification_uri,
            "expires_in": started.claim.expires_in,
            "interval": started.claim.interval,
            "claim_token_expires": started.claim_token_expires,
        });
        if format == OutputFormat::Json {
            return print_json(&payload, false);
        }
        println!("Open this URL to approve Reframe CLI:");
        println!("  {}", started.claim.verification_uri);
        println!("Enter user code: {}", started.claim.user_code);
        return Ok(());
    }

    if !api.cfg.quiet {
        eprintln!("Open this URL in your browser to authorize Reframe CLI:");
        eprintln!("  {}", started.claim.verification_uri);
        eprintln!("Enter 6-digit code: {}", started.claim.user_code);
        eprintln!("Waiting for approval...");
    }

    let token_url = format!("{}/api/agent-auth/oauth2/token", api.cfg.site_url);
    let mut interval_secs = started.claim.interval.unwrap_or(5).max(1);
    let deadline = Instant::now() + StdDuration::from_secs(args.timeout_seconds.max(10));

    loop {
        if Instant::now() >= deadline {
            return Err(AppError::Auth(
                "Timed out waiting for /claim approval. Run `reframe auth login` to start a new code."
                    .to_string(),
            ));
        }

        sleep(StdDuration::from_secs(interval_secs)).await;

        let form = [
            ("grant_type", AGENT_AUTH_CLAIM_GRANT),
            ("claim_token", started.claim_token.as_str()),
            ("resource", api.cfg.mcp_url.as_str()),
        ];

        let poll_resp = api
            .client
            .post(&token_url)
            .header(ACCEPT, "application/json")
            .form(&form)
            .send()
            .await?;

        let status = poll_resp.status();
        let text = poll_resp.text().await?;
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({}));

        if status.is_success() {
            let token: TokenExchangeResponse = serde_json::from_value(parsed)?;
            let now = Utc::now();
            let expires_at = token.expires_in.map(|secs| now + Duration::seconds(secs));
            let assertion_expires_at = token
                .assertion_expires
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let existing = load_profile(&api.cfg)?;
            let stored = StoredProfileCredentials {
                kind: AuthKind::ServiceAuth,
                api_key: existing.and_then(|c| c.api_key),
                access_token: Some(token.access_token.clone()),
                access_token_expires_at: expires_at,
                identity_assertion: token.identity_assertion,
                assertion_expires_at,
                scope: token.scope.clone().or(started.scope.clone()),
                issuer: Some(api.cfg.site_url.clone()),
                updated_at: now,
            };
            save_profile(&api.cfg, stored)?;

            let out = json!({
                "ok": true,
                "profile": api.cfg.profile,
                "auth_kind": "service_auth",
                "registration_id": started.id,
                "scope": token.scope.or(started.scope),
                "expires_in": token.expires_in,
                "assertion_expires": token.assertion_expires,
            });
            if format == OutputFormat::Json {
                return print_json(&out, false);
            }
            println!("Authorized profile `{}` via service_auth.", api.cfg.profile);
            return Ok(());
        }

        let err_code = parsed
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("invalid_grant");
        match err_code {
            "authorization_pending" => continue,
            "slow_down" => {
                interval_secs = (interval_secs + 5).min(60);
                continue;
            }
            "access_denied" => {
                return Err(AppError::Auth(
                    "Authorization request was denied by the user.".to_string(),
                ));
            }
            "expired_token" => {
                return Err(AppError::Auth(
                    "Claim code expired before approval. Run `reframe auth login` again."
                        .to_string(),
                ));
            }
            other => {
                let desc = parsed
                    .get("error_description")
                    .and_then(Value::as_str)
                    .unwrap_or(other);
                return Err(AppError::Auth(format!(
                    "Authorization failed ({other}): {desc}"
                )));
            }
        }
    }
}

async fn run_status(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let stored = load_profile(&api.cfg)?;
    let cred = api.resolve_any_credential().await;

    let mut payload = json!({
        "profile": api.cfg.profile,
        "credentials_path": api.cfg.credentials_path().display().to_string(),
        "authenticated": cred.is_ok(),
    });

    if let Some(s) = &stored {
        payload["stored_kind"] = json!(s.kind);
        payload["scope"] = json!(s.scope);
        payload["access_token_expires_at"] = json!(s.access_token_expires_at);
        payload["assertion_expires_at"] = json!(s.assertion_expires_at);
        payload["has_api_key"] = json!(s.api_key.is_some());
    }

    if let Ok(resolved) = cred {
        let mut mcp = McpClient::new(api, resolved.raw_secret().to_string());
        match mcp.call_tool("get_client_mcp_status", json!({})).await {
            Ok(live) => {
                payload["verified"] = json!(true);
                payload["workspace_id"] = live.get("workspace_id").cloned().unwrap_or(Value::Null);
                payload["token_kind"] = live.get("token_kind").cloned().unwrap_or(Value::Null);
                payload["live_scopes"] = live.get("scopes").cloned().unwrap_or(Value::Null);
                payload["settings_url"] = live.get("settings_url").cloned().unwrap_or(Value::Null);
            }
            Err(err) => {
                payload["verified"] = json!(false);
                payload["verify_error"] = json!(err.to_string());
            }
        }
    }

    if format == OutputFormat::Json {
        return print_json(&payload, false);
    }

    let mut table = make_table(&["Field", "Value"]);
    table.add_row(vec!["Profile".to_string(), api.cfg.profile.clone()]);
    table.add_row(vec![
        "Authenticated".to_string(),
        payload["authenticated"].to_string(),
    ]);
    if let Some(ws) = payload.get("workspace_id").and_then(Value::as_str) {
        table.add_row(vec!["Workspace ID".to_string(), ws.to_string()]);
    }
    if let Some(kind) = payload.get("token_kind").and_then(Value::as_str) {
        table.add_row(vec!["Token Kind".to_string(), kind.to_string()]);
    }
    if let Some(scopes) = payload.get("live_scopes").and_then(Value::as_array) {
        let joined: Vec<&str> = scopes.iter().filter_map(Value::as_str).collect();
        table.add_row(vec!["Scopes".to_string(), joined.join(", ")]);
    }
    if let Some(err) = payload.get("verify_error").and_then(Value::as_str) {
        table.add_row(vec!["Verify Error".to_string(), err.to_string()]);
    }
    println!("{table}");
    Ok(())
}

async fn run_refresh(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let stored = load_profile(&api.cfg)?.ok_or_else(|| {
        AppError::Auth(format!(
            "No credentials stored for profile `{}`.",
            api.cfg.profile
        ))
    })?;
    let updated = api.refresh_service_auth(&stored).await?;
    let out = json!({
        "ok": true,
        "profile": api.cfg.profile,
        "access_token_expires_at": updated.access_token_expires_at,
        "scope": updated.scope,
    });
    if format == OutputFormat::Json {
        return print_json(&out, false);
    }
    println!("Refreshed access token for profile `{}`.", api.cfg.profile);
    Ok(())
}

async fn run_logout(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let stored = load_profile(&api.cfg)?;
    let mut revoked_remote = false;

    if let Some(creds) = &stored {
        let issuer = creds
            .issuer
            .as_deref()
            .unwrap_or(api.cfg.site_url.as_str())
            .trim_end_matches('/');
        let revoke_url = format!("{issuer}/api/agent-auth/oauth2/revoke");

        if let Some(assertion) = creds.identity_assertion.as_deref() {
            let res = api
                .client
                .post(&revoke_url)
                .form(&[("token", assertion)])
                .send()
                .await;
            if let Ok(r) = res
                && r.status().is_success()
            {
                revoked_remote = true;
            }
        } else if let Some(token) = creds.access_token.as_deref() {
            let res = api
                .client
                .post(&revoke_url)
                .form(&[("token", token)])
                .send()
                .await;
            if let Ok(r) = res
                && r.status().is_success()
            {
                revoked_remote = true;
            }
        }
    }

    let removed = delete_profile(&api.cfg)?;
    let out = json!({
        "ok": true,
        "profile": api.cfg.profile,
        "removed_local": removed,
        "revoked_remote": revoked_remote,
    });
    if format == OutputFormat::Json {
        return print_json(&out, false);
    }
    println!(
        "Logged out profile `{}` (local removed: {removed}, remote revoked: {revoked_remote}).",
        api.cfg.profile
    );
    Ok(())
}

fn run_profiles(api: &ApiHttpClient, format: OutputFormat) -> Result<(), AppError> {
    let profiles = list_profiles(&api.cfg)?;
    let items: Vec<Value> = profiles
        .iter()
        .map(|(name, creds)| {
            json!({
                "profile": name,
                "active": *name == api.cfg.profile,
                "kind": creds.kind,
                "has_api_key": creds.api_key.is_some(),
                "scope": creds.scope,
                "updated_at": creds.updated_at,
            })
        })
        .collect();

    if format == OutputFormat::Json {
        return print_json(&json!({ "profiles": items }), false);
    }
    if profiles.is_empty() {
        println!(
            "No profiles configured. Run `reframe auth login` or `reframe auth login --with-api-key`."
        );
        return Ok(());
    }
    let mut table = make_table(&["Profile", "Kind", "API Key", "Scope", "Updated"]);
    for (name, creds) in profiles {
        let label = if name == api.cfg.profile {
            format!("{name} *")
        } else {
            name
        };
        table.add_row(vec![
            label,
            format!("{:?}", creds.kind).to_lowercase(),
            if creds.api_key.is_some() { "yes" } else { "no" }.to_string(),
            creds.scope.unwrap_or_else(|| "-".to_string()),
            creds.updated_at.to_rfc3339(),
        ]);
    }
    println!("{table}");
    Ok(())
}

use chrono::{DateTime, Duration, Utc};
use reqwest::header::{
    ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER, USER_AGENT,
};
use reqwest::{Client, Method, Response, StatusCode};
use serde::Deserialize;
use serde_json::Value;

use crate::config::{DEFAULT_API_VERSION, RuntimeConfig};
use crate::credentials::{
    AuthKind, ResolvedCredential, StoredProfileCredentials, load_profile, save_profile,
};
use crate::error::{AppError, ProblemDetails};

pub const AGENT_AUTH_CLAIM_GRANT: &str = "urn:workos:agent-auth:grant-type:claim";
pub const AGENT_AUTH_JWT_BEARER_GRANT: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

#[derive(Debug, Clone)]
pub struct ApiHttpClient {
    pub client: Client,
    pub cfg: RuntimeConfig,
}

#[derive(Debug, Deserialize)]
pub struct TokenExchangeResponse {
    pub access_token: String,
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
    pub scope: Option<String>,
    pub identity_assertion: Option<String>,
    pub assertion_expires: Option<String>,
}

impl ApiHttpClient {
    pub fn new(cfg: RuntimeConfig) -> Result<Self, AppError> {
        let ua = format!("reframe-cli/{}", env!("CARGO_PKG_VERSION"));
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&ua).unwrap_or_else(|_| HeaderValue::from_static("reframe-cli")),
        );
        let client = Client::builder()
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        Ok(Self { client, cfg })
    }

    pub async fn get_json(&self, url: &str, api_version: bool) -> Result<Value, AppError> {
        let mut req = self.client.get(url).header(ACCEPT, "application/json");
        if api_version {
            req = req.header("X-API-Version", DEFAULT_API_VERSION);
        }
        let resp = req.send().await?;
        parse_json_response(resp).await
    }

    pub async fn get_text(
        &self,
        url: &str,
        accept: &str,
    ) -> Result<(String, Option<String>), AppError> {
        let resp = self.client.get(url).header(ACCEPT, accept).send().await?;
        let status = resp.status();
        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        if !status.is_success() {
            return Err(response_to_error(resp).await);
        }
        let body = resp.text().await?;
        Ok((body, content_type))
    }

    pub async fn post_public_json(&self, url: &str, body: &Value) -> Result<Value, AppError> {
        let resp = self
            .client
            .post(url)
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, "application/json")
            .header("X-API-Version", DEFAULT_API_VERSION)
            .json(body)
            .send()
            .await?;
        parse_json_response(resp).await
    }

    pub async fn post_workspace_json(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<(u16, Value), AppError> {
        let api_key = self.require_workspace_api_key()?;
        let url = format!("{}{}", self.cfg.api_url, path);
        let resp = self
            .client
            .post(&url)
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, "application/json")
            .header("X-API-Version", DEFAULT_API_VERSION)
            .header("X-API-Key", api_key)
            .json(body)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let value = parse_json_response(resp).await?;
        Ok((status, value))
    }

    pub async fn request_raw(
        &self,
        method: Method,
        url: &str,
        headers: HeaderMap,
        raw_body: String,
    ) -> Result<(u16, Value), AppError> {
        let resp = self
            .client
            .request(method, url)
            .headers(headers)
            .body(raw_body)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let value = parse_json_response(resp).await?;
        Ok((status, value))
    }

    pub fn require_workspace_api_key(&self) -> Result<String, AppError> {
        if let Some(key) = self.cfg.api_key_override.as_deref() {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                return Ok(trimmed.to_string());
            }
        }
        if let Some(stored) = load_profile(&self.cfg)?
            && let Some(key) = stored.api_key
            && !key.trim().is_empty()
        {
            return Ok(key);
        }
        Err(AppError::Auth(
            "Workspace API key (`rfm_...`) required for this REST endpoint. Set REFRAME_API_KEY or run `reframe auth login --with-api-key`."
                .to_string(),
        ))
    }

    pub async fn resolve_any_credential(&self) -> Result<ResolvedCredential, AppError> {
        if let Some(token) = self.cfg.token_override.as_deref() {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Ok(ResolvedCredential::BearerToken {
                    token: trimmed.to_string(),
                    source: "flag/env (REFRAME_TOKEN)".to_string(),
                    scope: None,
                });
            }
        }
        if let Some(key) = self.cfg.api_key_override.as_deref() {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                return Ok(ResolvedCredential::ApiKey {
                    key: trimmed.to_string(),
                    source: "flag/env (REFRAME_API_KEY)".to_string(),
                });
            }
        }
        let Some(stored) = load_profile(&self.cfg)? else {
            return Err(AppError::Auth(format!(
                "Not authenticated for profile `{}`. Run `reframe auth login` or `reframe auth login --with-api-key`.",
                self.cfg.profile
            )));
        };

        match stored.kind {
            AuthKind::ApiKey => {
                let key = stored.api_key.ok_or_else(|| {
                    AppError::Auth(
                        "Stored profile is missing an API key. Run `reframe auth login --with-api-key`."
                            .to_string(),
                    )
                })?;
                Ok(ResolvedCredential::ApiKey {
                    key,
                    source: format!("profile `{}` (api_key)", self.cfg.profile),
                })
            }
            AuthKind::ServiceAuth => {
                let now = Utc::now();
                if stored.is_access_token_fresh(now) {
                    return Ok(ResolvedCredential::BearerToken {
                        token: stored.access_token.unwrap_or_default(),
                        source: format!("profile `{}` (service_auth)", self.cfg.profile),
                        scope: stored.scope,
                    });
                }
                if stored.can_refresh(now) {
                    let refreshed = self.refresh_service_auth(&stored).await?;
                    return Ok(ResolvedCredential::BearerToken {
                        token: refreshed.access_token.unwrap_or_default(),
                        source: format!("profile `{}` (service_auth, refreshed)", self.cfg.profile),
                        scope: refreshed.scope,
                    });
                }
                Err(AppError::Auth(
                    "Stored agent credentials have expired. Run `reframe auth login` to reconnect."
                        .to_string(),
                ))
            }
        }
    }

    pub async fn refresh_service_auth(
        &self,
        stored: &StoredProfileCredentials,
    ) -> Result<StoredProfileCredentials, AppError> {
        let assertion = stored.identity_assertion.as_deref().ok_or_else(|| {
            AppError::Auth(
                "No identity_assertion stored for this profile. Run `reframe auth login`."
                    .to_string(),
            )
        })?;
        let issuer = stored
            .issuer
            .as_deref()
            .unwrap_or(self.cfg.site_url.as_str())
            .trim_end_matches('/');
        let token_url = format!("{issuer}/api/agent-auth/oauth2/token");
        let mut form = vec![
            ("grant_type", AGENT_AUTH_JWT_BEARER_GRANT.to_string()),
            ("assertion", assertion.to_string()),
            ("resource", self.cfg.mcp_url.clone()),
        ];
        if let Some(scope) = &stored.scope
            && !scope.trim().is_empty()
        {
            form.push(("scope", scope.clone()));
        }

        let resp = self
            .client
            .post(&token_url)
            .header(ACCEPT, "application/json")
            .form(&form)
            .send()
            .await?;
        let value = parse_json_response(resp).await?;
        let token_resp: TokenExchangeResponse = serde_json::from_value(value)?;

        let now = Utc::now();
        let expires_at = token_resp
            .expires_in
            .map(|secs| now + Duration::seconds(secs));
        let assertion_expires_at = token_resp
            .assertion_expires
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .or(stored.assertion_expires_at);

        let updated = StoredProfileCredentials {
            kind: AuthKind::ServiceAuth,
            api_key: stored.api_key.clone(),
            access_token: Some(token_resp.access_token),
            access_token_expires_at: expires_at,
            identity_assertion: token_resp
                .identity_assertion
                .or_else(|| stored.identity_assertion.clone()),
            assertion_expires_at,
            scope: token_resp.scope.or_else(|| stored.scope.clone()),
            issuer: Some(issuer.to_string()),
            updated_at: now,
        };
        save_profile(&self.cfg, updated.clone())?;
        Ok(updated)
    }

    pub fn bearer_header(secret: &str) -> Result<HeaderValue, AppError> {
        HeaderValue::from_str(&format!("Bearer {secret}"))
            .map_err(|_| AppError::Validation("Invalid credential header value".to_string()))
    }
}

pub fn parse_retry_after(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

pub async fn parse_json_response(resp: Response) -> Result<Value, AppError> {
    if !resp.status().is_success() {
        return Err(response_to_error(resp).await);
    }
    let text = resp.text().await?;
    if text.trim().is_empty() {
        return Ok(serde_json::json!({}));
    }
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Runtime(format!("Expected JSON response from server: {err}")))?;
    Ok(parsed)
}

pub async fn response_to_error(resp: Response) -> AppError {
    let status = resp.status();
    let retry_after_seconds = parse_retry_after(resp.headers());
    let body = resp.text().await.unwrap_or_default();

    if let Ok(problem) = serde_json::from_str::<ProblemDetails>(&body)
        && (problem.title.is_some()
            || problem.detail.is_some()
            || problem.error.is_some()
            || problem.message.is_some())
    {
        if status == StatusCode::TOO_MANY_REQUESTS {
            return AppError::RateLimited {
                message: problem.primary_message(),
                retry_after_seconds,
                hint: problem.hint,
            };
        }
        return AppError::Api {
            status: status.as_u16(),
            problem: Box::new(problem),
            retry_after_seconds,
        };
    }

    if status == StatusCode::TOO_MANY_REQUESTS {
        return AppError::RateLimited {
            message: if body.trim().is_empty() {
                "Too many requests".to_string()
            } else {
                body.trim().to_string()
            },
            retry_after_seconds,
            hint: None,
        };
    }

    let detail = if body.trim().is_empty() {
        status
            .canonical_reason()
            .unwrap_or("Request failed")
            .to_string()
    } else {
        body.trim().chars().take(400).collect()
    };

    AppError::Api {
        status: status.as_u16(),
        problem: Box::new(ProblemDetails {
            problem_type: None,
            title: status.canonical_reason().map(ToString::to_string),
            status: Some(status.as_u16()),
            code: None,
            detail: Some(detail),
            message: None,
            error: None,
            error_description: None,
            hint: None,
            docs_url: None,
            instance: None,
            index: None,
            field_errors: None,
        }),
        retry_after_seconds,
    }
}

#[allow(dead_code)]
fn _keep_auth_header_import() -> reqwest::header::HeaderName {
    AUTHORIZATION
}

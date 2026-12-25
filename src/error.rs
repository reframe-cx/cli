use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const EXIT_OK: u8 = 0;
pub const EXIT_RUNTIME: u8 = 1;
pub const EXIT_VALIDATION: u8 = 2;
pub const EXIT_AUTH: u8 = 3;
pub const EXIT_NOT_FOUND: u8 = 4;
pub const EXIT_CONFLICT: u8 = 5;
pub const EXIT_RATE_LIMITED: u8 = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub problem_type: Option<String>,
    pub title: Option<String>,
    pub status: Option<u16>,
    pub code: Option<String>,
    pub detail: Option<String>,
    pub message: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
    pub hint: Option<String>,
    pub docs_url: Option<String>,
    pub instance: Option<String>,
    pub index: Option<usize>,
    pub field_errors: Option<Vec<FieldError>>,
}

impl ProblemDetails {
    pub fn primary_message(&self) -> String {
        self.detail
            .clone()
            .or_else(|| self.error_description.clone())
            .or_else(|| self.message.clone())
            .or_else(|| self.error.clone())
            .or_else(|| self.title.clone())
            .unwrap_or_else(|| "Request failed".to_string())
    }

    pub fn error_code(&self) -> String {
        self.code
            .clone()
            .or_else(|| self.error.clone())
            .unwrap_or_else(|| "request_failed".to_string())
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Auth(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("Rate limit exceeded: {message}")]
    RateLimited {
        message: String,
        retry_after_seconds: Option<u64>,
        hint: Option<String>,
    },

    #[error("API error ({status}): {}", problem.primary_message())]
    Api {
        status: u16,
        problem: Box<ProblemDetails>,
        retry_after_seconds: Option<u64>,
    },

    #[error("MCP error: {message}")]
    Mcp { message: String, is_auth: bool },

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Runtime(String),
}

impl AppError {
    pub fn exit_code(&self) -> u8 {
        match self {
            AppError::Validation(_) => EXIT_VALIDATION,
            AppError::Auth(_) => EXIT_AUTH,
            AppError::NotFound(_) => EXIT_NOT_FOUND,
            AppError::Conflict(_) => EXIT_CONFLICT,
            AppError::RateLimited { .. } => EXIT_RATE_LIMITED,
            AppError::Api { status, .. } => match *status {
                400 | 422 => EXIT_VALIDATION,
                401 | 403 => EXIT_AUTH,
                404 => EXIT_NOT_FOUND,
                409 => EXIT_CONFLICT,
                429 => EXIT_RATE_LIMITED,
                _ => EXIT_RUNTIME,
            },
            AppError::Mcp { is_auth, .. } => {
                if *is_auth {
                    EXIT_AUTH
                } else {
                    EXIT_RUNTIME
                }
            }
            AppError::Network(_) | AppError::Io(_) | AppError::Json(_) | AppError::Runtime(_) => {
                EXIT_RUNTIME
            }
        }
    }

    pub fn to_json_value(&self) -> serde_json::Value {
        match self {
            AppError::Api {
                status,
                problem,
                retry_after_seconds,
            } => serde_json::json!({
                "ok": false,
                "status": status,
                "code": problem.error_code(),
                "title": problem.title,
                "detail": problem.primary_message(),
                "hint": problem.hint,
                "docs_url": problem.docs_url,
                "instance": problem.instance,
                "index": problem.index,
                "field_errors": problem.field_errors,
                "retry_after_seconds": retry_after_seconds,
                "exit_code": self.exit_code(),
            }),
            AppError::RateLimited {
                message,
                retry_after_seconds,
                hint,
            } => serde_json::json!({
                "ok": false,
                "status": 429,
                "code": "rate_limit_exceeded",
                "detail": message,
                "retry_after_seconds": retry_after_seconds,
                "hint": hint,
                "exit_code": self.exit_code(),
            }),
            AppError::Mcp { message, is_auth } => serde_json::json!({
                "ok": false,
                "code": if *is_auth { "unauthorized" } else { "mcp_error" },
                "detail": message,
                "exit_code": self.exit_code(),
            }),
            _ => serde_json::json!({
                "ok": false,
                "code": match self {
                    AppError::Validation(_) => "validation_error",
                    AppError::Auth(_) => "unauthorized",
                    AppError::NotFound(_) => "not_found",
                    AppError::Conflict(_) => "conflict",
                    AppError::Network(_) => "network_error",
                    AppError::Io(_) => "io_error",
                    AppError::Json(_) => "json_error",
                    _ => "runtime_error",
                },
                "detail": self.to_string(),
                "exit_code": self.exit_code(),
            }),
        }
    }
}

pub fn print_error(err: &AppError, as_json: bool, no_color: bool) {
    if as_json {
        let payload = err.to_json_value();
        eprintln!(
            "{}",
            serde_json::to_string(&payload).unwrap_or_else(|_| "{\"ok\":false}".to_string())
        );
        return;
    }

    let prefix = if no_color {
        "error:".to_string()
    } else {
        "error:".red().bold().to_string()
    };

    match err {
        AppError::Api {
            status,
            problem,
            retry_after_seconds,
        } => {
            let title = problem.title.as_deref().unwrap_or("API request failed");
            eprintln!("{prefix} [{status}] {title}: {}", problem.primary_message());
            if let Some(index) = problem.index {
                eprintln!("  item index: {index}");
            }
            if let Some(fields) = &problem.field_errors {
                for fe in fields {
                    eprintln!("  field `{}` ({}): {}", fe.field, fe.code, fe.message);
                }
            }
            if let Some(secs) = retry_after_seconds {
                eprintln!("  retry after: {secs}s");
            }
            if let Some(hint) = &problem.hint {
                let hint_label = if no_color {
                    "hint:".to_string()
                } else {
                    "hint:".cyan().bold().to_string()
                };
                eprintln!("  {hint_label} {hint}");
            }
            if let Some(docs) = &problem.docs_url {
                eprintln!("  docs: {docs}");
            }
        }
        AppError::RateLimited {
            message,
            retry_after_seconds,
            hint,
        } => {
            eprintln!("{prefix} [429] {message}");
            if let Some(secs) = retry_after_seconds {
                eprintln!("  retry after: {secs}s");
            }
            if let Some(hint) = hint {
                eprintln!("  hint: {hint}");
            }
        }
        _ => {
            eprintln!("{prefix} {err}");
        }
    }
}

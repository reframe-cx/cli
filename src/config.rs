use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::AppError;

pub const DEFAULT_SITE_URL: &str = "https://reframe.cx";
pub const DEFAULT_API_URL: &str = "https://a.reframe.cx";
pub const DEFAULT_MCP_URL: &str = "https://mcp.reframe.cx/client";
pub const DEFAULT_API_VERSION: &str = "v1";
pub const DEFAULT_PROFILE: &str = "default";

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub profile: String,
    pub site_url: String,
    pub api_url: String,
    pub mcp_url: String,
    pub api_key_override: Option<String>,
    pub token_override: Option<String>,
    pub dry_run: bool,
    pub confirm: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub no_color: bool,
    pub config_dir: PathBuf,
}

impl RuntimeConfig {
    pub fn resolve_config_dir() -> Result<PathBuf, AppError> {
        if let Ok(explicit) = std::env::var("REFRAME_CONFIG_DIR") {
            let trimmed = explicit.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }
        if let Some(proj) = ProjectDirs::from("cx", "reframe", "reframe") {
            return Ok(proj.config_dir().to_path_buf());
        }
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .ok_or_else(|| {
                AppError::Runtime("Unable to determine user config directory".to_string())
            })?;
        Ok(PathBuf::from(home).join(".config").join("reframe"))
    }

    pub fn credentials_path(&self) -> PathBuf {
        self.config_dir.join("credentials.json")
    }

    pub fn trim_url(raw: &str) -> String {
        raw.trim().trim_end_matches('/').to_string()
    }
}

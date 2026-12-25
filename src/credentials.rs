use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::config::RuntimeConfig;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    ApiKey,
    ServiceAuth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredProfileCredentials {
    pub kind: AuthKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token_expires_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity_assertion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assertion_expires_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl StoredProfileCredentials {
    pub fn is_access_token_fresh(&self, now: DateTime<Utc>) -> bool {
        let Some(token) = self.access_token.as_deref() else {
            return false;
        };
        if token.trim().is_empty() {
            return false;
        }
        match self.access_token_expires_at {
            Some(exp) => exp > now + Duration::seconds(60),
            None => true,
        }
    }

    pub fn can_refresh(&self, now: DateTime<Utc>) -> bool {
        let Some(assertion) = self.identity_assertion.as_deref() else {
            return false;
        };
        if assertion.trim().is_empty() {
            return false;
        }
        match self.assertion_expires_at {
            Some(exp) => exp > now + Duration::seconds(15),
            None => true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CredentialsFile {
    pub version: u8,
    pub profiles: BTreeMap<String, StoredProfileCredentials>,
}

impl CredentialsFile {
    pub fn load(path: &Path) -> Result<Self, AppError> {
        if !path.exists() {
            return Ok(Self {
                version: 1,
                profiles: BTreeMap::new(),
            });
        }
        let raw = fs::read_to_string(path)?;
        if raw.trim().is_empty() {
            return Ok(Self {
                version: 1,
                profiles: BTreeMap::new(),
            });
        }
        let parsed: Self = serde_json::from_str(&raw)?;
        Ok(parsed)
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
            set_dir_permissions(parent)?;
        }
        let payload = serde_json::to_string_pretty(self)?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, payload)?;
        set_file_permissions(&tmp_path)?;
        fs::rename(&tmp_path, path)?;
        set_file_permissions(path)?;
        Ok(())
    }
}

#[cfg(unix)]
fn set_file_permissions(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_file_permissions(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(unix)]
fn set_dir_permissions(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_dir_permissions(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

#[derive(Debug, Clone)]
pub enum ResolvedCredential {
    ApiKey {
        key: String,
        source: String,
    },
    BearerToken {
        token: String,
        source: String,
        scope: Option<String>,
    },
}

impl ResolvedCredential {
    pub fn raw_secret(&self) -> &str {
        match self {
            ResolvedCredential::ApiKey { key, .. } => key,
            ResolvedCredential::BearerToken { token, .. } => token,
        }
    }

    pub fn is_api_key(&self) -> bool {
        matches!(self, ResolvedCredential::ApiKey { .. })
    }
}

pub fn load_profile(cfg: &RuntimeConfig) -> Result<Option<StoredProfileCredentials>, AppError> {
    let file = CredentialsFile::load(&cfg.credentials_path())?;
    Ok(file.profiles.get(&cfg.profile).cloned())
}

pub fn save_profile(cfg: &RuntimeConfig, creds: StoredProfileCredentials) -> Result<(), AppError> {
    let path = cfg.credentials_path();
    let mut file = CredentialsFile::load(&path)?;
    file.version = 1;
    file.profiles.insert(cfg.profile.clone(), creds);
    file.save(&path)
}

pub fn delete_profile(cfg: &RuntimeConfig) -> Result<bool, AppError> {
    let path = cfg.credentials_path();
    if !path.exists() {
        return Ok(false);
    }
    let mut file = CredentialsFile::load(&path)?;
    let removed = file.profiles.remove(&cfg.profile).is_some();
    file.save(&path)?;
    Ok(removed)
}

pub fn list_profiles(
    cfg: &RuntimeConfig,
) -> Result<BTreeMap<String, StoredProfileCredentials>, AppError> {
    let file = CredentialsFile::load(&cfg.credentials_path())?;
    Ok(file.profiles)
}

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EnvKind {
    #[default]
    Dev,
    Staging,
    Prod,
}

impl EnvKind {
    pub fn label(&self) -> &'static str {
        match self {
            EnvKind::Dev => "DEV",
            EnvKind::Staging => "STG",
            EnvKind::Prod => "PROD",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            EnvKind::Dev => EnvKind::Staging,
            EnvKind::Staging => EnvKind::Prod,
            EnvKind::Prod => EnvKind::Dev,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AuthType {
    #[default]
    None,
    Basic,
    Bearer,
}

impl AuthType {
    pub fn label(&self) -> &'static str {
        match self {
            AuthType::None => "None",
            AuthType::Basic => "Basic Auth",
            AuthType::Bearer => "Bearer Token",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            AuthType::None => AuthType::Basic,
            AuthType::Basic => AuthType::Bearer,
            AuthType::Bearer => AuthType::None,
        }
    }
}

fn default_scheme() -> String {
    "http".to_string()
}
fn default_host() -> String {
    "localhost".to_string()
}
fn default_port() -> u16 {
    8983
}
fn default_base_path() -> String {
    "/solr".to_string()
}
fn default_timeout_ms() -> u64 {
    10_000
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SolrProfile {
    pub name: String,
    #[serde(default)]
    pub env: EnvKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default = "default_scheme")]
    pub scheme: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_base_path")]
    pub base_path: String,
    #[serde(default)]
    pub auth_type: AuthType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_env: Option<String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default)]
    pub insecure_tls: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_cert_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_core: Option<String>,
    #[serde(default)]
    pub read_only: bool,
}

impl Default for SolrProfile {
    fn default() -> Self {
        Self {
            name: "local".to_string(),
            env: EnvKind::Dev,
            url: None,
            scheme: default_scheme(),
            host: default_host(),
            port: default_port(),
            base_path: default_base_path(),
            auth_type: AuthType::None,
            username: None,
            password: None,
            password_env: None,
            password_cmd: None,
            token: None,
            token_env: None,
            timeout_ms: default_timeout_ms(),
            insecure_tls: false,
            ca_cert_path: None,
            default_core: None,
            read_only: false,
        }
    }
}

impl SolrProfile {
    /// Builds the normalized base URL without a trailing slash (e.g. `http://localhost:8983/solr`).
    pub fn base_url(&self) -> Result<String> {
        if let Some(raw) = &self.url {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let mut parsed =
                    Url::parse(trimmed).map_err(|e| anyhow!("Invalid URL '{}': {}", trimmed, e))?;
                // Strip embedded credentials from the base URL so headers carry auth cleanly
                let _ = parsed.set_username("");
                let _ = parsed.set_password(None);
                let s = parsed.to_string();
                return Ok(s.trim_end_matches('/').to_string());
            }
        }

        let scheme = if self.scheme.trim().is_empty() {
            "http"
        } else {
            self.scheme.trim()
        };
        let host = if self.host.trim().is_empty() {
            "localhost"
        } else {
            self.host.trim()
        };
        let bp = self.base_path.trim();
        let norm_bp = if bp.is_empty() || bp == "/" {
            String::new()
        } else if bp.starts_with('/') {
            bp.trim_end_matches('/').to_string()
        } else {
            format!("/{}", bp.trim_end_matches('/'))
        };

        let raw = format!("{}://{}:{}{}", scheme, host, self.port, norm_bp);
        let parsed = Url::parse(&raw).map_err(|e| anyhow!("Invalid Solr URL '{}': {}", raw, e))?;
        Ok(parsed.to_string().trim_end_matches('/').to_string())
    }

    pub fn display_endpoint(&self) -> String {
        self.base_url()
            .unwrap_or_else(|_| format!("{}://{}:{}", self.scheme, self.host, self.port))
    }

    pub fn resolve_password(&self) -> Option<String> {
        if let Some(env_name) = &self.password_env {
            if let Ok(val) = std::env::var(env_name) {
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
        if let Some(cmd) = &self.password_cmd {
            if !cmd.trim().is_empty() {
                if let Ok(out) = std::process::Command::new("sh").arg("-c").arg(cmd).output() {
                    if out.status.success() {
                        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if !s.is_empty() {
                            return Some(s);
                        }
                    }
                }
            }
        }
        self.password.as_deref().map(expand_env_syntax)
    }

    pub fn resolve_token(&self) -> Option<String> {
        if let Some(env_name) = &self.token_env {
            if let Ok(val) = std::env::var(env_name) {
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
        self.token.as_deref().map(expand_env_syntax)
    }

    pub fn from_adhoc_url(
        url_str: &str,
        default_core: Option<String>,
        read_only: bool,
        insecure_tls: bool,
    ) -> Result<Self> {
        let normalized = if url_str.contains("://") {
            url_str.to_string()
        } else {
            format!("http://{}", url_str)
        };
        let parsed = Url::parse(&normalized)
            .map_err(|e| anyhow!("Invalid --url '{}': {}", url_str, e))?;

        let scheme = parsed.scheme().to_string();
        let host = parsed.host_str().unwrap_or("localhost").to_string();
        let port = parsed.port_or_known_default().unwrap_or(8983);
        let path = parsed.path().trim_end_matches('/');
        let base_path = if path.is_empty() {
            "/solr".to_string()
        } else {
            path.to_string()
        };

        let (auth_type, username, password) = if !parsed.username().is_empty() {
            (
                AuthType::Basic,
                Some(parsed.username().to_string()),
                parsed.password().map(|p| p.to_string()),
            )
        } else {
            (AuthType::None, None, None)
        };

        Ok(Self {
            name: format!("adhoc-{}", host),
            env: EnvKind::Dev,
            url: None,
            scheme,
            host,
            port,
            base_path,
            auth_type,
            username,
            password,
            password_env: None,
            password_cmd: None,
            token: None,
            token_env: None,
            timeout_ms: default_timeout_ms(),
            insecure_tls,
            ca_cert_path: None,
            default_core,
            read_only,
        })
    }
}

/// Expands `${ENV_VAR}` if the whole string is wrapped in `${...}`.
fn expand_env_syntax(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.starts_with("${") && trimmed.ends_with('}') && trimmed.len() > 3 {
        let var = &trimmed[2..trimmed.len() - 1];
        if let Ok(val) = std::env::var(var) {
            return val;
        }
    }
    input.to_string()
}

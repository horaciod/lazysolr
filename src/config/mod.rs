pub mod history;
pub mod profile;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use history::{QueryHistory, QueryHistoryEntry};
pub use profile::{AuthType, EnvKind, SolrProfile};

fn default_theme() -> String {
    "dark".to_string()
}

fn default_lang() -> String {
    "spa".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub default_profile: Option<String>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default)]
    pub profiles: Vec<SolrProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_profile: Some("local".to_string()),
            theme: default_theme(),
            lang: default_lang(),
            profiles: vec![SolrProfile::default()],
        }
    }
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        if let Some(proj) = directories::ProjectDirs::from("com", "lazysolr", "lazysolr") {
            proj.config_dir().join("config.toml")
        } else {
            PathBuf::from("lazysolr.toml")
        }
    }

    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let content = std::fs::read_to_string(path)
                .with_context(|| format!("Failed to read config file {}", path.display()))?;
            let mut cfg: AppConfig = toml::from_str(&content)
                .with_context(|| format!("Failed to parse TOML in {}", path.display()))?;
            if cfg.profiles.is_empty() {
                cfg.profiles.push(SolrProfile::default());
            }
            Ok(cfg)
        } else {
            let cfg = AppConfig::default();
            // Best effort save on first launch
            let _ = cfg.save(path);
            Ok(cfg)
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)
            .with_context(|| format!("Failed to write config file {}", path.display()))?;
        Ok(())
    }

    pub fn upsert_profile(&mut self, profile: SolrProfile, original_name: Option<&str>) {
        let target = original_name.unwrap_or(&profile.name);
        if let Some(existing) = self.profiles.iter_mut().find(|p| p.name == target) {
            *existing = profile;
        } else {
            self.profiles.push(profile);
        }
    }

    pub fn delete_profile(&mut self, name: &str) -> bool {
        let before = self.profiles.len();
        self.profiles.retain(|p| p.name != name);
        if self.profiles.is_empty() {
            self.profiles.push(SolrProfile::default());
        }
        self.profiles.len() != before
    }

    pub fn find_profile_index(&self, name: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.name == name)
    }

    /// Resolves the active profile index from CLI flags (`--url`, `--profile`, `default_profile`)
    /// and applies CLI overrides (`--read-only`, `--core`, `--insecure`).
    /// When `strict_profile` is true, an unknown `--profile` name returns an error.
    pub fn resolve_profile(&mut self, cli: &crate::cli::Cli, strict_profile: bool) -> Result<usize> {
        let mut active_idx = 0;

        if let Some(url) = &cli.url {
            let adhoc = SolrProfile::from_adhoc_url(
                url,
                cli.core.clone(),
                cli.read_only,
                cli.insecure,
            )?;
            self.profiles.insert(0, adhoc);
            active_idx = 0;
        } else if let Some(p_name) = &cli.profile {
            if let Some(idx) = self.find_profile_index(p_name) {
                active_idx = idx;
            } else if strict_profile {
                anyhow::bail!("Profile '{}' not found in configuration", p_name);
            }
        } else if let Some(def) = &self.default_profile {
            if let Some(idx) = self.find_profile_index(def) {
                active_idx = idx;
            }
        }

        if let Some(p) = self.profiles.get_mut(active_idx) {
            if cli.read_only {
                p.read_only = true;
            }
            if cli.insecure {
                p.insecure_tls = true;
            }
            if let Some(core_override) = &cli.core {
                p.default_core = Some(core_override.clone());
            }
        }

        Ok(active_idx)
    }
}

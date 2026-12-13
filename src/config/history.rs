use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_HISTORY_ENTRIES: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryHistoryEntry {
    pub timestamp: DateTime<Utc>,
    pub profile: String,
    pub core: String,
    pub q: String,
    pub fq: Vec<String>,
    pub fl: String,
    pub sort: String,
    pub rows: u32,
    pub def_type: String,
    pub favorite: bool,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueryHistory {
    pub entries: Vec<QueryHistoryEntry>,
}

impl QueryHistory {
    pub fn default_path() -> PathBuf {
        if let Some(proj) = directories::ProjectDirs::from("com", "lazysolr", "lazysolr") {
            proj.data_local_dir().join("history.json")
        } else {
            PathBuf::from(".lazysolr-history.json")
        }
    }

    pub fn load(path: &PathBuf) -> Self {
        if let Ok(content) = std::fs::read_to_string(path) {
            if let Ok(history) = serde_json::from_str::<QueryHistory>(&content) {
                return history;
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn record(&mut self, entry: QueryHistoryEntry) {
        // Avoid duplicating identical consecutive entry
        if let Some(first) = self.entries.first() {
            if first.core == entry.core
                && first.q == entry.q
                && first.fq == entry.fq
                && first.fl == entry.fl
                && first.sort == entry.sort
                && first.def_type == entry.def_type
            {
                return;
            }
        }
        self.entries.insert(0, entry);
        // Trim non-favorites beyond limit
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let mut non_fav_count = 0usize;
            self.entries.retain(|e| {
                if e.favorite {
                    true
                } else {
                    non_fav_count += 1;
                    non_fav_count <= MAX_HISTORY_ENTRIES
                }
            });
        }
    }

    pub fn toggle_favorite(&mut self, index: usize) {
        if let Some(item) = self.entries.get_mut(index) {
            item.favorite = !item.favorite;
        }
    }
}

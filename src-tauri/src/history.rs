use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

use crate::config::config_dir;

const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub kind: String, // "dictate" | "edit"
    pub tone: String,
    pub text: String,
    #[serde(default)]
    pub selected_source: String,
    #[serde(default)]
    pub latency_ms: u64,
}

pub struct HistoryStore {
    path: PathBuf,
    entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn load_default() -> Self {
        Self::load(config_dir().join("history.json"))
    }

    pub fn load(path: PathBuf) -> Self {
        let entries = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<HistoryEntry>>(&raw).ok())
            .unwrap_or_default();
        Self { path, entries }
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            let _ = fs::write(&self.path, json);
        }
    }

    pub fn add(
        &mut self,
        text: String,
        kind: &str,
        tone: &str,
        selected_source: String,
        latency_ms: u64,
    ) -> HistoryEntry {
        let entry = HistoryEntry {
            id: Uuid::new_v4().to_string()[..12].to_string(),
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            kind: if kind == "edit" { "edit" } else { "dictate" }.into(),
            tone: tone.into(),
            text,
            selected_source,
            latency_ms,
        };
        self.entries.insert(0, entry.clone());
        if self.entries.len() > MAX_ENTRIES {
            self.entries.truncate(MAX_ENTRIES);
        }
        self.save();
        entry
    }

    pub fn list(&self, query: &str) -> Vec<HistoryEntry> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.entries.clone();
        }
        self.entries
            .iter()
            .filter(|e| {
                e.text.to_lowercase().contains(&q) || e.selected_source.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        if self.entries.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }
}

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

use crate::config::{config_dir, write_local_data};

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

    fn replace_entries(&mut self, entries: Vec<HistoryEntry>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?;
        write_local_data(&self.path, &json).map_err(|e| format!("Couldn’t save history: {e}"))?;
        self.entries = entries;
        Ok(())
    }

    pub fn add(
        &mut self,
        text: String,
        kind: &str,
        tone: &str,
        selected_source: String,
        latency_ms: u64,
    ) -> Result<HistoryEntry, String> {
        let entry = HistoryEntry {
            id: Uuid::new_v4().to_string()[..12].to_string(),
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            kind: if kind == "edit" { "edit" } else { "dictate" }.into(),
            tone: tone.into(),
            text,
            selected_source,
            latency_ms,
        };
        let mut entries = self.entries.clone();
        entries.insert(0, entry.clone());
        entries.truncate(MAX_ENTRIES);
        self.replace_entries(entries)?;
        Ok(entry)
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

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let mut entries = self.entries.clone();
        entries.retain(|entry| entry.id != id);
        if entries.len() != self.entries.len() {
            self.replace_entries(entries)?;
        }
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.replace_entries(Vec::new())
    }
}

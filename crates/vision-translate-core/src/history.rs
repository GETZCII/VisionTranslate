use crate::config::AppConfig;
use crate::error::CoreError;
use crate::languages::Language;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const MAX_HISTORY_ITEMS: usize = 50;

/// Single saved OCR/translation record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub timestamp: DateTime<Utc>,
    pub source_lang: Language,
    pub target_lang: Language,
    pub source_text: String,
    pub translated_text: String,
    pub ocr_backend: String,
    pub translator: String,
}

/// Persistent store of recent translations (bounded to 50 entries).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    /// Returns the path to `history.json`.
    pub fn file_path() -> PathBuf {
        AppConfig::app_data_dir().join("history.json")
    }

    /// Loads saved history from disk or returns an empty store.
    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<HistoryStore>(&raw) {
                return store;
            }
        }
        Self::default()
    }

    /// Saves current history entries to disk.
    pub fn save(&self) -> Result<(), CoreError> {
        let path = Self::file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| CoreError::Config(format!("Failed to serialize history: {e}")))?;
        fs::write(&path, json)?;
        Ok(())
    }

    /// Prepends a new entry and trims history to `MAX_HISTORY_ITEMS`.
    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.insert(0, entry);
        if self.entries.len() > MAX_HISTORY_ITEMS {
            self.entries.truncate(MAX_HISTORY_ITEMS);
        }
    }

    /// Clears all stored entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Renders history entries as clean Markdown for export or notes.
    pub fn export_markdown(&self) -> String {
        if self.entries.is_empty() {
            return "# VisionTranslate History\n\n_No translations recorded yet._\n".to_string();
        }

        let mut out = String::from("# VisionTranslate History\n\n");
        for entry in &self.entries {
            out.push_str(&format!(
                "## {} -> {} ({})\n",
                entry.source_lang.display_name(),
                entry.target_lang.display_name(),
                entry.timestamp.format("%Y-%m-%d %H:%M UTC")
            ));
            out.push_str(&format!(
                "- **Engines:** {} / {}\n\n",
                entry.ocr_backend, entry.translator
            ));
            out.push_str("**Source:**\n\n");
            out.push_str(&format!(
                "> {}\n\n",
                entry.source_text.replace('\n', "\n> ")
            ));
            out.push_str("**Translation:**\n\n");
            out.push_str(&format!(
                "> {}\n\n---\n\n",
                entry.translated_text.replace('\n', "\n> ")
            ));
        }
        out
    }
}

use crate::error::CoreError;
use crate::languages::Language;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// OCR engine selection strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OcrBackendChoice {
    /// Tries OS Native OCR (Windows) -> Tesseract -> OpenAI Vision (if key present).
    #[default]
    Auto,
    /// Windows Runtime `Windows.Media.Ocr` API (zero external install on Windows 10/11).
    WindowsNative,
    /// Local `tesseract` CLI executable.
    Tesseract,
    /// OpenAI Chat Completions Vision model.
    OpenAiVision,
}

impl OcrBackendChoice {
    /// All selectable OCR backend choices.
    pub fn all() -> &'static [OcrBackendChoice] {
        &[
            OcrBackendChoice::Auto,
            OcrBackendChoice::WindowsNative,
            OcrBackendChoice::Tesseract,
            OcrBackendChoice::OpenAiVision,
        ]
    }

    /// Display label for UI controls.
    pub fn display_name(self) -> &'static str {
        match self {
            OcrBackendChoice::Auto => "Auto (Native -> Tesseract -> OpenAI)",
            OcrBackendChoice::WindowsNative => "Windows Native OCR",
            OcrBackendChoice::Tesseract => "Tesseract OCR",
            OcrBackendChoice::OpenAiVision => "OpenAI Vision",
        }
    }
}

/// Translation backend selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TranslatorChoice {
    /// Unauthenticated Google Translate endpoint with MyMemory fallback.
    #[default]
    GoogleFree,
    /// MyMemory free translation API.
    MyMemory,
    /// Context-aware OpenAI Chat Completions LLM translator.
    OpenAiLlm,
}

impl TranslatorChoice {
    /// All selectable translator providers.
    pub fn all() -> &'static [TranslatorChoice] {
        &[
            TranslatorChoice::GoogleFree,
            TranslatorChoice::MyMemory,
            TranslatorChoice::OpenAiLlm,
        ]
    }

    /// Display label for UI controls.
    pub fn display_name(self) -> &'static str {
        match self {
            TranslatorChoice::GoogleFree => "Google Translate (Free)",
            TranslatorChoice::MyMemory => "MyMemory (Free)",
            TranslatorChoice::OpenAiLlm => "OpenAI LLM (Context-Aware)",
        }
    }
}

/// Domain hint used to preserve terminology, placeholders, or tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TranslationDomain {
    #[default]
    General,
    Gaming,
    Technical,
    Academic,
}

impl TranslationDomain {
    /// All selectable translation domains.
    pub fn all() -> &'static [TranslationDomain] {
        &[
            TranslationDomain::General,
            TranslationDomain::Gaming,
            TranslationDomain::Technical,
            TranslationDomain::Academic,
        ]
    }

    /// Display label for UI controls.
    pub fn display_name(self) -> &'static str {
        match self {
            TranslationDomain::General => "General",
            TranslationDomain::Gaming => "Gaming / UI",
            TranslationDomain::Technical => "Technical / Code",
            TranslationDomain::Academic => "Academic",
        }
    }

    /// Parses domain from CLI string.
    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "general" => Some(TranslationDomain::General),
            "gaming" | "game" | "ui" => Some(TranslationDomain::Gaming),
            "technical" | "tech" | "code" => Some(TranslationDomain::Technical),
            "academic" | "paper" => Some(TranslationDomain::Academic),
            _ => None,
        }
    }
}

/// Persistent user configuration stored under the OS config directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub source_lang: Language,
    pub target_lang: Language,
    pub ocr_backend: OcrBackendChoice,
    pub translator: TranslatorChoice,
    pub domain: TranslationDomain,
    pub openai_api_key: String,
    pub openai_base_url: String,
    pub openai_model: String,
    pub tesseract_path: String,
    pub auto_copy_result: bool,
    pub auto_translate_on_paste: bool,
    pub upscale_small_images: bool,
    pub dark_mode: bool,
    pub capture_region: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            source_lang: Language::English,
            target_lang: Language::Turkish,
            ocr_backend: OcrBackendChoice::Auto,
            translator: TranslatorChoice::GoogleFree,
            domain: TranslationDomain::General,
            openai_api_key: String::new(),
            openai_base_url: "https://api.openai.com/v1".to_string(),
            openai_model: "gpt-4o-mini".to_string(),
            tesseract_path: String::new(),
            auto_copy_result: false,
            auto_translate_on_paste: true,
            upscale_small_images: true,
            dark_mode: true,
            capture_region: String::new(),
        }
    }
}

impl AppConfig {
    /// Returns the OS-appropriate config directory for VisionTranslate.
    pub fn app_data_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("VisionTranslate")
    }

    /// Returns the path to `config.json`.
    pub fn config_file_path() -> PathBuf {
        Self::app_data_dir().join("config.json")
    }

    /// Loads configuration from disk or returns defaults if not yet created.
    pub fn load() -> Self {
        let path = Self::config_file_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
        Self::default()
    }

    /// Saves configuration to disk, creating parent directories if needed.
    pub fn save(&self) -> Result<(), CoreError> {
        let path = Self::config_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| CoreError::Config(format!("Failed to serialize config: {e}")))?;
        fs::write(&path, json)?;
        Ok(())
    }

    /// Resolves the OpenAI API key, giving priority to `OPENAI_API_KEY` env var.
    pub fn effective_openai_key(&self) -> Option<String> {
        if let Ok(env_key) = std::env::var("OPENAI_API_KEY") {
            let trimmed = env_key.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        let trimmed = self.openai_api_key.trim();
        if !trimmed.is_empty() {
            Some(trimmed.to_string())
        } else {
            None
        }
    }

    /// Normalized base URL without trailing slash.
    pub fn normalized_openai_base_url(&self) -> String {
        let trimmed = self.openai_base_url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            "https://api.openai.com/v1".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

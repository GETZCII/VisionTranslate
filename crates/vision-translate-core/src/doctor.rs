use crate::config::AppConfig;
use crate::ocr::{list_windows_ocr_languages, tesseract_version};
use crate::tts::is_tts_available;
use serde::{Deserialize, Serialize};

/// Diagnostic report of local OCR, TTS, and API readiness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemDiagnostics {
    pub os: String,
    pub windows_native_ocr_available: bool,
    pub windows_ocr_languages: Vec<String>,
    pub tesseract_available: bool,
    pub tesseract_path: Option<String>,
    pub tesseract_version: Option<String>,
    pub openai_key_configured: bool,
    pub openai_model: String,
    pub tts_available: bool,
    pub config_path: String,
}

impl SystemDiagnostics {
    /// Collects runtime environment diagnostics using the provided configuration.
    pub fn collect(config: &AppConfig) -> Self {
        let windows_langs = list_windows_ocr_languages();
        let windows_native_ocr_available = cfg!(target_os = "windows") && !windows_langs.is_empty();

        let tess = tesseract_version(&config.tesseract_path);
        let (tesseract_available, tesseract_path, tesseract_version) = match tess {
            Some((path, ver)) => (true, Some(path.display().to_string()), Some(ver)),
            None => (false, None, None),
        };

        Self {
            os: std::env::consts::OS.to_string(),
            windows_native_ocr_available,
            windows_ocr_languages: windows_langs,
            tesseract_available,
            tesseract_path,
            tesseract_version,
            openai_key_configured: config.effective_openai_key().is_some(),
            openai_model: config.openai_model.clone(),
            tts_available: is_tts_available(),
            config_path: AppConfig::config_file_path().display().to_string(),
        }
    }
}

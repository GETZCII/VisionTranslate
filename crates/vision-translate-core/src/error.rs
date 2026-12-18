use thiserror::Error;

/// Unified error type returned by `vision-translate-core` operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Standard I/O failure (reading images, config, or temporary files).
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Image decoding or encoding failure.
    #[error("Image processing error: {0}")]
    Image(String),

    /// No compatible OCR backend is available or configured.
    #[error("OCR backend unavailable: {0}")]
    OcrUnavailable(String),

    /// An OCR backend ran and failed to extract text.
    #[error("OCR failed: {0}")]
    OcrFailed(String),

    /// A translation provider failed to translate the input text.
    #[error("Translation failed: {0}")]
    TranslationFailed(String),

    /// OpenAI API key is required for the selected mode but missing.
    #[error("OpenAI API key missing. Set OPENAI_API_KEY or configure it in Settings.")]
    ApiKeyMissing,

    /// Configuration serialization or persistence error.
    #[error("Configuration error: {0}")]
    Config(String),

    /// Text-to-speech playback failed.
    #[error("Text-to-speech failed: {0}")]
    TtsFailed(String),
}

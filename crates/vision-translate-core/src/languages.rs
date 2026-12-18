use serde::{Deserialize, Serialize};
use std::fmt;

/// Languages supported across OCR, translation, and speech synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Language {
    /// Automatic language detection (valid as a source language).
    #[default]
    Auto,
    English,
    Turkish,
    German,
    French,
    Spanish,
    Italian,
    Portuguese,
    Russian,
    Japanese,
    Korean,
    ChineseSimplified,
    Arabic,
    Dutch,
    Polish,
    Ukrainian,
}

impl Language {
    /// All languages valid as a translation/OCR source.
    pub fn all_sources() -> &'static [Language] {
        &[
            Language::Auto,
            Language::English,
            Language::Turkish,
            Language::German,
            Language::French,
            Language::Spanish,
            Language::Italian,
            Language::Portuguese,
            Language::Russian,
            Language::Japanese,
            Language::Korean,
            Language::ChineseSimplified,
            Language::Arabic,
            Language::Dutch,
            Language::Polish,
            Language::Ukrainian,
        ]
    }

    /// All languages valid as a translation target (excludes `Auto`).
    pub fn all_targets() -> &'static [Language] {
        &[
            Language::Turkish,
            Language::English,
            Language::German,
            Language::French,
            Language::Spanish,
            Language::Italian,
            Language::Portuguese,
            Language::Russian,
            Language::Japanese,
            Language::Korean,
            Language::ChineseSimplified,
            Language::Arabic,
            Language::Dutch,
            Language::Polish,
            Language::Ukrainian,
        ]
    }

    /// Short ISO-style code used by translation APIs and the CLI.
    pub fn code(self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::English => "en",
            Language::Turkish => "tr",
            Language::German => "de",
            Language::French => "fr",
            Language::Spanish => "es",
            Language::Italian => "it",
            Language::Portuguese => "pt",
            Language::Russian => "ru",
            Language::Japanese => "ja",
            Language::Korean => "ko",
            Language::ChineseSimplified => "zh-CN",
            Language::Arabic => "ar",
            Language::Dutch => "nl",
            Language::Polish => "pl",
            Language::Ukrainian => "uk",
        }
    }

    /// BCP-47 locale tag used by Windows Native OCR and Text-to-Speech.
    pub fn bcp47(self) -> Option<&'static str> {
        match self {
            Language::Auto => None,
            Language::English => Some("en-US"),
            Language::Turkish => Some("tr-TR"),
            Language::German => Some("de-DE"),
            Language::French => Some("fr-FR"),
            Language::Spanish => Some("es-ES"),
            Language::Italian => Some("it-IT"),
            Language::Portuguese => Some("pt-PT"),
            Language::Russian => Some("ru-RU"),
            Language::Japanese => Some("ja-JP"),
            Language::Korean => Some("ko-KR"),
            Language::ChineseSimplified => Some("zh-CN"),
            Language::Arabic => Some("ar-SA"),
            Language::Dutch => Some("nl-NL"),
            Language::Polish => Some("pl-PL"),
            Language::Ukrainian => Some("uk-UA"),
        }
    }

    /// Tesseract OCR traineddata language code.
    pub fn tesseract_code(self) -> &'static str {
        match self {
            Language::Auto => "eng",
            Language::English => "eng",
            Language::Turkish => "tur",
            Language::German => "deu",
            Language::French => "fra",
            Language::Spanish => "spa",
            Language::Italian => "ita",
            Language::Portuguese => "por",
            Language::Russian => "rus",
            Language::Japanese => "jpn",
            Language::Korean => "kor",
            Language::ChineseSimplified => "chi_sim",
            Language::Arabic => "ara",
            Language::Dutch => "nld",
            Language::Polish => "pol",
            Language::Ukrainian => "ukr",
        }
    }

    /// Human-readable display name.
    pub fn display_name(self) -> &'static str {
        match self {
            Language::Auto => "Auto Detect",
            Language::English => "English",
            Language::Turkish => "Turkish",
            Language::German => "German",
            Language::French => "French",
            Language::Spanish => "Spanish",
            Language::Italian => "Italian",
            Language::Portuguese => "Portuguese",
            Language::Russian => "Russian",
            Language::Japanese => "Japanese",
            Language::Korean => "Korean",
            Language::ChineseSimplified => "Chinese (Simplified)",
            Language::Arabic => "Arabic",
            Language::Dutch => "Dutch",
            Language::Polish => "Polish",
            Language::Ukrainian => "Ukrainian",
        }
    }

    /// Parses a language code, locale tag, or English name (case-insensitive).
    pub fn from_code(s: &str) -> Option<Self> {
        let normalized = s.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "auto" | "detect" => Some(Language::Auto),
            "en" | "en-us" | "en-gb" | "eng" | "english" => Some(Language::English),
            "tr" | "tr-tr" | "tur" | "turkish" => Some(Language::Turkish),
            "de" | "de-de" | "deu" | "ger" | "german" => Some(Language::German),
            "fr" | "fr-fr" | "fra" | "fre" | "french" => Some(Language::French),
            "es" | "es-es" | "spa" | "spanish" => Some(Language::Spanish),
            "it" | "it-it" | "ita" | "italian" => Some(Language::Italian),
            "pt" | "pt-pt" | "pt-br" | "por" | "portuguese" => Some(Language::Portuguese),
            "ru" | "ru-ru" | "rus" | "russian" => Some(Language::Russian),
            "ja" | "ja-jp" | "jp" | "jpn" | "japanese" => Some(Language::Japanese),
            "ko" | "ko-kr" | "kor" | "korean" => Some(Language::Korean),
            "zh" | "zh-cn" | "zh-hans" | "chi_sim" | "chinese" => Some(Language::ChineseSimplified),
            "ar" | "ar-sa" | "ara" | "arabic" => Some(Language::Arabic),
            "nl" | "nl-nl" | "nld" | "dut" | "dutch" => Some(Language::Dutch),
            "pl" | "pl-pl" | "pol" | "polish" => Some(Language::Polish),
            "uk" | "uk-ua" | "ukr" | "ukrainian" => Some(Language::Ukrainian),
            _ => None,
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

pub mod capture;
pub mod config;
pub mod doctor;
pub mod error;
pub mod history;
pub mod image_prep;
pub mod languages;
pub mod ocr;
pub mod translate;
pub mod tts;

pub use capture::{capture_screen, CaptureRegion};
pub use config::{
    AppConfig, OcrBackendChoice, OpenAiVoice, TranslationDomain, TranslatorChoice, TtsBackendChoice,
};
pub use doctor::SystemDiagnostics;
pub use error::CoreError;
pub use history::{HistoryEntry, HistoryStore};
pub use image_prep::PreparedImage;
pub use languages::Language;
pub use ocr::{list_windows_ocr_languages, run_ocr, tesseract_version, OcrResult};
pub use translate::{
    run_translation, vision_translate_one_shot, TranslationRequest, TranslationResult,
    VisionTranslateOneShot,
};
pub use tts::{is_tts_available, split_tts_chunks, TtsController};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use image::{DynamicImage, Rgba, RgbaImage};
    use serde_json::json;

    #[test]
    fn test_language_code_roundtrip() {
        assert_eq!(Language::from_code("en"), Some(Language::English));
        assert_eq!(Language::from_code("TR-tr"), Some(Language::Turkish));
        assert_eq!(Language::from_code("japanese"), Some(Language::Japanese));
        assert_eq!(
            Language::from_code("zh-CN"),
            Some(Language::ChineseSimplified)
        );
        assert_eq!(Language::from_code("unknown-xyz"), None);

        assert_eq!(Language::Turkish.bcp47(), Some("tr-TR"));
        assert_eq!(Language::English.tesseract_code(), "eng");
        assert_eq!(Language::Auto.bcp47(), None);
    }

    #[test]
    fn test_parse_google_translate_payload_multiproposal() {
        let payload = json!([
            [
                ["Merhaba dünya. ", "Hello world. ", null, null, 1],
                [
                    "Açık kaynak yazılım gelecektir.",
                    "Open source software is the future.",
                    null,
                    null,
                    1
                ]
            ],
            null,
            "en"
        ]);

        let parsed = translate::parse_google_translate_payload(&payload).expect("should parse");
        assert_eq!(parsed.0, "Merhaba dünya. Açık kaynak yazılım gelecektir.");
        assert_eq!(parsed.1.as_deref(), Some("en"));
    }

    #[test]
    fn test_parse_mymemory_payload() {
        let payload = json!({
            "responseData": {
                "translatedText": "Açık kaynak yazılım"
            },
            "responseStatus": 200
        });

        let parsed = translate::parse_mymemory_payload(&payload).expect("should parse");
        assert_eq!(parsed, "Açık kaynak yazılım");
    }

    #[test]
    fn test_parse_one_shot_json_with_fences() {
        let raw = "```json\n{\"extracted_text\":\"Press E to open\",\"translated_text\":\"Açmak için E'ye basın\"}\n```";
        let (ext, tr) = translate::parse_one_shot_json(raw).expect("should parse fenced JSON");
        assert_eq!(ext, "Press E to open");
        assert_eq!(tr, "Açmak için E'ye basın");
    }

    #[test]
    fn test_image_prep_upscales_small_captures() {
        let img = RgbaImage::from_pixel(100, 40, Rgba([255, 255, 255, 255]));
        let dyn_img = DynamicImage::ImageRgba8(img);
        let prepared = PreparedImage::from_dynamic_image(dyn_img.clone(), true).unwrap();
        assert_eq!(prepared.width, 200);
        assert_eq!(prepared.height, 80);
        assert!(prepared.to_data_uri().starts_with("data:image/png;base64,"));

        let no_upscale = PreparedImage::from_dynamic_image(dyn_img, false).unwrap();
        assert_eq!(no_upscale.width, 100);
        assert_eq!(no_upscale.height, 40);
    }

    #[test]
    fn test_history_store_limit_and_markdown() {
        let mut store = HistoryStore::default();
        for idx in 0..60 {
            store.push(HistoryEntry {
                timestamp: Utc::now(),
                source_lang: Language::English,
                target_lang: Language::Turkish,
                source_text: format!("Line {idx}"),
                translated_text: format!("Satır {idx}"),
                ocr_backend: "Windows Native OCR".to_string(),
                translator: "Google Translate".to_string(),
            });
        }
        assert_eq!(store.entries.len(), 50);
        assert_eq!(store.entries[0].source_text, "Line 59");

        let md = store.export_markdown();
        assert!(md.contains("# VisionTranslate History"));
        assert!(md.contains("Line 59"));
        assert!(md.contains("Satır 59"));
    }

    #[test]
    fn test_config_serialization_roundtrip() {
        let cfg = AppConfig {
            source_lang: Language::Japanese,
            target_lang: Language::English,
            domain: TranslationDomain::Gaming,
            ..AppConfig::default()
        };
        let serialized = serde_json::to_string(&cfg).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&serialized).unwrap();
        assert_eq!(cfg, deserialized);
    }

    #[test]
    fn test_capture_region_parse_valid_and_invalid() {
        let parsed = CaptureRegion::parse("10, 20, 640, 480").expect("valid region");
        assert_eq!(
            parsed,
            CaptureRegion {
                x: 10,
                y: 20,
                width: 640,
                height: 480
            }
        );

        let neg_origin = CaptureRegion::parse("-1920,0,800,600").expect("negative monitor offset");
        assert_eq!(neg_origin.x, -1920);

        assert!(CaptureRegion::parse("0,0,0,100").is_err());
        assert!(CaptureRegion::parse("0,0,100").is_err());
        assert!(CaptureRegion::parse("abc,0,100,100").is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_windows_screen_capture_region() {
        let region = CaptureRegion {
            x: 0,
            y: 0,
            width: 160,
            height: 120,
        };
        let img = capture_screen(Some(region), false).expect("Windows GDI capture should succeed");
        assert_eq!(img.width, 160);
        assert_eq!(img.height, 120);
        assert!(!img.png_bytes.is_empty());
    }

    #[test]
    fn test_split_tts_chunks_turkish_and_long_sentences() {
        let sample = "Merhaba dünya! Bu yeni nöral ses motoru Türkçe karakterleri (ç, ğ, ı, ö, ş, ü) akıcı biçimde okur. İkinci cümle de burada devam ediyor.";
        let chunks = split_tts_chunks(sample, 60);
        assert!(chunks.len() >= 2);
        for chunk in &chunks {
            assert!(chunk.chars().count() <= 60);
            assert!(!chunk.is_empty());
        }

        let long_word = "a".repeat(25);
        let split_word = split_tts_chunks(&long_word, 10);
        assert_eq!(split_word.len(), 3);
        assert_eq!(split_word.concat(), long_word);
    }

    #[test]
    fn test_config_tts_fields_roundtrip() {
        let cfg = AppConfig {
            tts_backend: TtsBackendChoice::OpenAiNeural,
            openai_tts_voice: OpenAiVoice::Onyx,
            tts_speed_percent: 115,
            tts_volume_percent: 85,
            ..AppConfig::default()
        };
        let raw = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.tts_backend, TtsBackendChoice::OpenAiNeural);
        assert_eq!(parsed.openai_tts_voice, OpenAiVoice::Onyx);
        assert_eq!(parsed.tts_speed_percent, 115);
        assert_eq!(parsed.tts_volume_percent, 85);
    }
}

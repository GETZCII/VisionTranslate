use arboard::Clipboard;
use chrono::Utc;
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
use std::path::PathBuf;
use std::process;
use vision_translate_core::{
    capture_screen, run_ocr, run_translation, vision_translate_one_shot, AppConfig, CaptureRegion,
    CoreError, HistoryEntry, HistoryStore, Language, OcrBackendChoice, PreparedImage,
    SystemDiagnostics, TranslationDomain, TranslationRequest, TranslatorChoice, TtsController,
};

#[derive(Parser)]
#[command(
    name = "vt",
    version,
    about = "VisionTranslate CLI — Instant offline/AI OCR, translation, and TTS"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Extract text from an image file and translate it.
    Image(ImageArgs),
    /// Capture the screen (or a region) directly, run OCR, and translate it.
    Capture(CaptureArgs),
    /// Batch OCR and translate all images in a directory.
    Batch(BatchArgs),
    /// Read an image or text from the system clipboard and translate it.
    Clipboard(ClipboardArgs),
    /// Translate plain text directly.
    Text(TextArgs),
    /// Inspect local OCR engines, languages, TTS, and API readiness.
    Doctor {
        /// Print diagnostics as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List supported languages and CLI codes.
    Languages,
}

#[derive(Copy, Clone, ValueEnum)]
enum CliOcr {
    Auto,
    Windows,
    Tesseract,
    Openai,
}

impl From<CliOcr> for OcrBackendChoice {
    fn from(value: CliOcr) -> Self {
        match value {
            CliOcr::Auto => OcrBackendChoice::Auto,
            CliOcr::Windows => OcrBackendChoice::WindowsNative,
            CliOcr::Tesseract => OcrBackendChoice::Tesseract,
            CliOcr::Openai => OcrBackendChoice::OpenAiVision,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum CliTranslator {
    Google,
    Mymemory,
    Openai,
}

impl From<CliTranslator> for TranslatorChoice {
    fn from(value: CliTranslator) -> Self {
        match value {
            CliTranslator::Google => TranslatorChoice::GoogleFree,
            CliTranslator::Mymemory => TranslatorChoice::MyMemory,
            CliTranslator::Openai => TranslatorChoice::OpenAiLlm,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum CliDomain {
    General,
    Gaming,
    Technical,
    Academic,
}

impl From<CliDomain> for TranslationDomain {
    fn from(value: CliDomain) -> Self {
        match value {
            CliDomain::General => TranslationDomain::General,
            CliDomain::Gaming => TranslationDomain::Gaming,
            CliDomain::Technical => TranslationDomain::Technical,
            CliDomain::Academic => TranslationDomain::Academic,
        }
    }
}

#[derive(Args)]
struct ImageArgs {
    /// Path to image file (PNG, JPEG, BMP, WebP).
    file: PathBuf,
    #[arg(long, default_value = "en")]
    from: String,
    #[arg(long, default_value = "tr")]
    to: String,
    #[arg(long, value_enum)]
    ocr: Option<CliOcr>,
    #[arg(long, value_enum)]
    translator: Option<CliTranslator>,
    #[arg(long, value_enum)]
    domain: Option<CliDomain>,
    /// Speak the translated text aloud.
    #[arg(long)]
    speak: bool,
    /// Copy the translated text to the clipboard.
    #[arg(long)]
    copy: bool,
    /// Emit machine-readable JSON output.
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct CaptureArgs {
    /// Optional screen rectangle in virtual desktop coordinates: x,y,width,height
    #[arg(long)]
    region: Option<String>,
    /// Optional path to save the captured PNG screenshot.
    #[arg(long)]
    save: Option<PathBuf>,
    #[arg(long, default_value = "en")]
    from: String,
    #[arg(long, default_value = "tr")]
    to: String,
    #[arg(long, value_enum)]
    ocr: Option<CliOcr>,
    #[arg(long, value_enum)]
    translator: Option<CliTranslator>,
    #[arg(long, value_enum)]
    domain: Option<CliDomain>,
    /// Speak the translated text aloud.
    #[arg(long)]
    speak: bool,
    /// Copy the translated text to the clipboard.
    #[arg(long)]
    copy: bool,
    /// Emit machine-readable JSON output.
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct BatchArgs {
    /// Directory containing images (PNG, JPEG, BMP, WebP).
    dir: PathBuf,
    #[arg(long, default_value = "en")]
    from: String,
    #[arg(long, default_value = "tr")]
    to: String,
    #[arg(long, value_enum)]
    ocr: Option<CliOcr>,
    #[arg(long, value_enum)]
    translator: Option<CliTranslator>,
    #[arg(long, value_enum)]
    domain: Option<CliDomain>,
    /// Optional Markdown or JSON file path to write the batch report.
    #[arg(long)]
    output: Option<PathBuf>,
    /// Emit machine-readable JSON output.
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct ClipboardArgs {
    #[arg(long, default_value = "auto")]
    from: String,
    #[arg(long, default_value = "tr")]
    to: String,
    #[arg(long, value_enum)]
    ocr: Option<CliOcr>,
    #[arg(long, value_enum)]
    translator: Option<CliTranslator>,
    #[arg(long, value_enum)]
    domain: Option<CliDomain>,
    #[arg(long)]
    speak: bool,
    #[arg(long)]
    copy: bool,
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct TextArgs {
    /// Text to translate.
    input: String,
    #[arg(long, default_value = "auto")]
    from: String,
    #[arg(long, default_value = "tr")]
    to: String,
    #[arg(long, value_enum)]
    translator: Option<CliTranslator>,
    #[arg(long, value_enum)]
    domain: Option<CliDomain>,
    #[arg(long)]
    speak: bool,
    #[arg(long)]
    copy: bool,
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct CliOutput {
    source_lang: String,
    target_lang: String,
    extracted_text: String,
    translated_text: String,
    ocr_backend: Option<String>,
    translator_provider: String,
    ocr_ms: Option<u128>,
    translation_ms: u128,
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let base_config = AppConfig::load();

    match cli.command {
        Commands::Doctor { json } => {
            let diag = SystemDiagnostics::collect(&base_config);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&diag).map_err(|e| e.to_string())?
                );
            } else {
                println!("VisionTranslate System Diagnostics");
                println!("==================================");
                println!("OS                   : {}", diag.os);
                println!(
                    "Windows Native OCR   : {}",
                    if diag.windows_native_ocr_available {
                        format!("Available ({})", diag.windows_ocr_languages.join(", "))
                    } else {
                        "Not available".to_string()
                    }
                );
                println!(
                    "Tesseract OCR        : {}",
                    if diag.tesseract_available {
                        format!(
                            "Available ({} at {})",
                            diag.tesseract_version.unwrap_or_default(),
                            diag.tesseract_path.unwrap_or_default()
                        )
                    } else {
                        "Not found (optional fallback)".to_string()
                    }
                );
                println!(
                    "OpenAI API Key       : {}",
                    if diag.openai_key_configured {
                        format!("Configured (model: {})", diag.openai_model)
                    } else {
                        "Not configured (optional AI mode)".to_string()
                    }
                );
                println!(
                    "Text-to-Speech (TTS) : {}",
                    if diag.tts_available {
                        "Available"
                    } else {
                        "Unavailable"
                    }
                );
                println!("Config Path          : {}", diag.config_path);
            }
            Ok(())
        }
        Commands::Languages => {
            println!("{:<8} {:<22} {:<10} TESSERACT", "CODE", "NAME", "BCP-47");
            println!("{}", "-".repeat(54));
            for lang in Language::all_sources() {
                println!(
                    "{:<8} {:<22} {:<10} {}",
                    lang.code(),
                    lang.display_name(),
                    lang.bcp47().unwrap_or("-"),
                    lang.tesseract_code()
                );
            }
            Ok(())
        }
        Commands::Image(args) => {
            let source = parse_lang(&args.from)?;
            let target = parse_target_lang(&args.to)?;
            let cfg = override_config(&base_config, args.ocr, args.translator, args.domain);
            let img = PreparedImage::prepare_from_path(&args.file, cfg.upscale_small_images)
                .map_err(|e| e.to_string())?;
            let out = process_image_and_translate(&img, source, target, &cfg)?;
            finish_output(out, target, args.speak, args.copy, args.json, &cfg)
        }
        Commands::Capture(args) => {
            let source = parse_lang(&args.from)?;
            let target = parse_target_lang(&args.to)?;
            let cfg = override_config(&base_config, args.ocr, args.translator, args.domain);
            let region = match args.region.as_deref() {
                Some(spec) => Some(CaptureRegion::parse(spec).map_err(|e| e.to_string())?),
                None => None,
            };
            let img =
                capture_screen(region, cfg.upscale_small_images).map_err(|e| e.to_string())?;
            if let Some(save_path) = &args.save {
                std::fs::write(save_path, &img.png_bytes)
                    .map_err(|e| format!("Failed to save capture: {e}"))?;
            }
            let out = process_image_and_translate(&img, source, target, &cfg)?;
            finish_output(out, target, args.speak, args.copy, args.json, &cfg)
        }
        Commands::Batch(args) => {
            let source = parse_lang(&args.from)?;
            let target = parse_target_lang(&args.to)?;
            let cfg = override_config(&base_config, args.ocr, args.translator, args.domain);
            run_batch_command(&args, source, target, &cfg)
        }
        Commands::Clipboard(args) => {
            let source = parse_lang(&args.from)?;
            let target = parse_target_lang(&args.to)?;
            let cfg = override_config(&base_config, args.ocr, args.translator, args.domain);
            let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;

            if let Ok(img_data) = clipboard.get_image() {
                let prepared = PreparedImage::prepare_from_rgba(
                    img_data.width as u32,
                    img_data.height as u32,
                    img_data.bytes.as_ref(),
                    cfg.upscale_small_images,
                )
                .map_err(|e| e.to_string())?;
                let out = process_image_and_translate(&prepared, source, target, &cfg)?;
                finish_output(out, target, args.speak, args.copy, args.json, &cfg)
            } else if let Ok(text) = clipboard.get_text() {
                let out = process_text_translation(&text, source, target, &cfg)?;
                finish_output(out, target, args.speak, args.copy, args.json, &cfg)
            } else {
                Err("Clipboard does not contain an image or text.".to_string())
            }
        }
        Commands::Text(args) => {
            let source = parse_lang(&args.from)?;
            let target = parse_target_lang(&args.to)?;
            let cfg = override_config(&base_config, None, args.translator, args.domain);
            let out = process_text_translation(&args.input, source, target, &cfg)?;
            finish_output(out, target, args.speak, args.copy, args.json, &cfg)
        }
    }
}

fn parse_lang(code: &str) -> Result<Language, String> {
    Language::from_code(code).ok_or_else(|| format!("Unsupported language code: '{code}'"))
}

fn parse_target_lang(code: &str) -> Result<Language, String> {
    let lang = parse_lang(code)?;
    if lang == Language::Auto {
        return Err("Target language cannot be 'auto'.".to_string());
    }
    Ok(lang)
}

fn override_config(
    base: &AppConfig,
    ocr: Option<CliOcr>,
    translator: Option<CliTranslator>,
    domain: Option<CliDomain>,
) -> AppConfig {
    let mut cfg = base.clone();
    if let Some(o) = ocr {
        cfg.ocr_backend = o.into();
    }
    if let Some(t) = translator {
        cfg.translator = t.into();
    }
    if let Some(d) = domain {
        cfg.domain = d.into();
    }
    cfg
}

fn process_image_and_translate(
    img: &PreparedImage,
    source: Language,
    target: Language,
    cfg: &AppConfig,
) -> Result<CliOutput, String> {
    if cfg.ocr_backend == OcrBackendChoice::OpenAiVision
        && cfg.translator == TranslatorChoice::OpenAiLlm
    {
        let res = vision_translate_one_shot(img, source, target, cfg.domain, cfg)
            .map_err(|e| e.to_string())?;
        save_to_history(
            source,
            target,
            &res.extracted_text,
            &res.translated_text,
            &res.provider_used,
            &res.provider_used,
        );
        return Ok(CliOutput {
            source_lang: source.code().to_string(),
            target_lang: target.code().to_string(),
            extracted_text: res.extracted_text,
            translated_text: res.translated_text,
            ocr_backend: Some(res.provider_used.clone()),
            translator_provider: res.provider_used,
            ocr_ms: Some(res.duration_ms),
            translation_ms: 0,
        });
    }

    let ocr_res = run_ocr(img, source, cfg).map_err(|e| e.to_string())?;
    if ocr_res.text.trim().is_empty() {
        return Err(CoreError::OcrFailed("No text detected in image".to_string()).to_string());
    }

    let tr_res = run_translation(
        &TranslationRequest {
            text: ocr_res.text.clone(),
            source,
            target,
            domain: cfg.domain,
        },
        cfg,
    )
    .map_err(|e| e.to_string())?;

    save_to_history(
        source,
        target,
        &ocr_res.text,
        &tr_res.translated_text,
        &ocr_res.backend_used,
        &tr_res.provider_used,
    );

    Ok(CliOutput {
        source_lang: tr_res
            .detected_source
            .unwrap_or_else(|| source.code().to_string()),
        target_lang: target.code().to_string(),
        extracted_text: ocr_res.text,
        translated_text: tr_res.translated_text,
        ocr_backend: Some(ocr_res.backend_used),
        translator_provider: tr_res.provider_used,
        ocr_ms: Some(ocr_res.duration_ms),
        translation_ms: tr_res.duration_ms,
    })
}

fn process_text_translation(
    input: &str,
    source: Language,
    target: Language,
    cfg: &AppConfig,
) -> Result<CliOutput, String> {
    let tr_res = run_translation(
        &TranslationRequest {
            text: input.to_string(),
            source,
            target,
            domain: cfg.domain,
        },
        cfg,
    )
    .map_err(|e| e.to_string())?;

    save_to_history(
        source,
        target,
        input,
        &tr_res.translated_text,
        "Direct Text",
        &tr_res.provider_used,
    );

    Ok(CliOutput {
        source_lang: tr_res
            .detected_source
            .unwrap_or_else(|| source.code().to_string()),
        target_lang: target.code().to_string(),
        extracted_text: input.trim().to_string(),
        translated_text: tr_res.translated_text,
        ocr_backend: None,
        translator_provider: tr_res.provider_used,
        ocr_ms: None,
        translation_ms: tr_res.duration_ms,
    })
}

fn save_to_history(
    source_lang: Language,
    target_lang: Language,
    source_text: &str,
    translated_text: &str,
    ocr_backend: &str,
    translator: &str,
) {
    let mut store = HistoryStore::load();
    store.push(HistoryEntry {
        timestamp: Utc::now(),
        source_lang,
        target_lang,
        source_text: source_text.to_string(),
        translated_text: translated_text.to_string(),
        ocr_backend: ocr_backend.to_string(),
        translator: translator.to_string(),
    });
    let _ = store.save();
}

fn finish_output(
    out: CliOutput,
    target: Language,
    speak: bool,
    copy: bool,
    json: bool,
    cfg: &AppConfig,
) -> Result<(), String> {
    if copy {
        if let Ok(mut cb) = Clipboard::new() {
            let _ = cb.set_text(out.translated_text.clone());
        }
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
        );
    } else {
        if let Some(ocr) = &out.ocr_backend {
            println!(
                "[OCR: {ocr} ({} ms) | Translator: {} ({} ms)]",
                out.ocr_ms.unwrap_or(0),
                out.translator_provider,
                out.translation_ms
            );
            println!(
                "\n--- Extracted ({}) ---\n{}",
                out.source_lang, out.extracted_text
            );
        } else {
            println!(
                "[Translator: {} ({} ms)]",
                out.translator_provider, out.translation_ms
            );
        }
        println!(
            "\n--- Translation ({}) ---\n{}",
            out.target_lang, out.translated_text
        );
    }

    if speak {
        let tts = TtsController::new();
        tts.speak_blocking_with_config(&out.translated_text, target, cfg)
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[derive(Serialize)]
struct BatchItemOutput {
    file: String,
    ok: bool,
    extracted_text: Option<String>,
    translated_text: Option<String>,
    error: Option<String>,
}

fn is_supported_image_ext(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "bmp" | "webp")
    )
}

fn run_batch_command(
    args: &BatchArgs,
    source: Language,
    target: Language,
    cfg: &AppConfig,
) -> Result<(), String> {
    if !args.dir.is_dir() {
        return Err(format!("Not a directory: {}", args.dir.display()));
    }

    let mut files: Vec<PathBuf> = std::fs::read_dir(&args.dir)
        .map_err(|e| format!("Failed to read directory: {e}"))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_file() && is_supported_image_ext(path))
        .collect();
    files.sort();

    if files.is_empty() {
        return Err(format!(
            "No supported images (png, jpg, jpeg, bmp, webp) found in {}",
            args.dir.display()
        ));
    }

    let mut results = Vec::with_capacity(files.len());
    for path in &files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        match PreparedImage::prepare_from_path(path, cfg.upscale_small_images)
            .map_err(|e| e.to_string())
            .and_then(|img| process_image_and_translate(&img, source, target, cfg))
        {
            Ok(out) => results.push(BatchItemOutput {
                file: name,
                ok: true,
                extracted_text: Some(out.extracted_text),
                translated_text: Some(out.translated_text),
                error: None,
            }),
            Err(err) => results.push(BatchItemOutput {
                file: name,
                ok: false,
                extracted_text: None,
                translated_text: None,
                error: Some(err),
            }),
        }
    }

    let rendered = if args.json {
        serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?
    } else {
        let mut md = format!(
            "# VisionTranslate Batch Report ({} -> {})\n\n",
            source.code(),
            target.code()
        );
        for item in &results {
            md.push_str(&format!("## {}\n", item.file));
            if item.ok {
                md.push_str(&format!(
                    "- **Source:** {}\n- **Translation:** {}\n\n",
                    item.extracted_text.as_deref().unwrap_or(""),
                    item.translated_text.as_deref().unwrap_or("")
                ));
            } else {
                md.push_str(&format!(
                    "- **Error:** {}\n\n",
                    item.error.as_deref().unwrap_or("Unknown error")
                ));
            }
        }
        md
    };

    if let Some(output_path) = &args.output {
        std::fs::write(output_path, &rendered)
            .map_err(|e| format!("Failed to write report: {e}"))?;
    }
    println!("{rendered}");

    let failed = results.iter().filter(|r| !r.ok).count();
    if failed == results.len() {
        Err("All images in batch failed OCR/translation.".to_string())
    } else {
        Ok(())
    }
}

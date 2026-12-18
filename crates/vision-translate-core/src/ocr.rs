use crate::config::{AppConfig, OcrBackendChoice};
use crate::error::CoreError;
use crate::image_prep::PreparedImage;
use crate::languages::Language;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Result of running an OCR engine on a prepared image.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OcrResult {
    pub text: String,
    pub backend_used: String,
    pub duration_ms: u128,
}

/// Runs OCR using the configured strategy (`Auto`, `WindowsNative`, `Tesseract`, or `OpenAiVision`).
pub fn run_ocr(
    image: &PreparedImage,
    source_lang: Language,
    config: &AppConfig,
) -> Result<OcrResult, CoreError> {
    match config.ocr_backend {
        OcrBackendChoice::WindowsNative => run_windows_native_ocr(image, source_lang),
        OcrBackendChoice::Tesseract => run_tesseract_ocr(image, source_lang, config),
        OcrBackendChoice::OpenAiVision => run_openai_vision_ocr(image, source_lang, config),
        OcrBackendChoice::Auto => run_auto_ocr(image, source_lang, config),
    }
}

fn run_auto_ocr(
    image: &PreparedImage,
    source_lang: Language,
    config: &AppConfig,
) -> Result<OcrResult, CoreError> {
    let mut errors: Vec<String> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        match run_windows_native_ocr(image, source_lang) {
            Ok(res) if !res.text.trim().is_empty() => return Ok(res),
            Ok(res) => return Ok(res),
            Err(err) => errors.push(format!("Windows Native OCR: {err}")),
        }
    }

    match run_tesseract_ocr(image, source_lang, config) {
        Ok(res) => return Ok(res),
        Err(err) => errors.push(format!("Tesseract OCR: {err}")),
    }

    if config.effective_openai_key().is_some() {
        match run_openai_vision_ocr(image, source_lang, config) {
            Ok(res) => return Ok(res),
            Err(err) => errors.push(format!("OpenAI Vision OCR: {err}")),
        }
    }

    Err(CoreError::OcrUnavailable(errors.join(" | ")))
}

/// Lists installed Windows OCR recognizer language tags (e.g., `"en-US"`).
#[cfg(target_os = "windows")]
pub fn list_windows_ocr_languages() -> Vec<String> {
    use windows::Media::Ocr::OcrEngine;

    let handle = std::thread::spawn(|| -> Vec<String> {
        let mut tags = Vec::new();
        if let Ok(langs) = OcrEngine::AvailableRecognizerLanguages() {
            for lang in langs {
                if let Ok(tag) = lang.LanguageTag() {
                    tags.push(tag.to_string());
                }
            }
        }
        tags
    });

    handle.join().unwrap_or_default()
}

#[cfg(not(target_os = "windows"))]
pub fn list_windows_ocr_languages() -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "windows")]
pub fn run_windows_native_ocr(
    image: &PreparedImage,
    source_lang: Language,
) -> Result<OcrResult, CoreError> {
    let png_bytes = image.png_bytes.clone();
    let started = Instant::now();

    // Run WinRT IAsyncOperation::get() on an isolated MTA worker thread to avoid STA GUI deadlocks.
    let worker = std::thread::spawn(move || -> Result<String, CoreError> {
        windows_ocr_worker(&png_bytes, source_lang)
            .map_err(|e| CoreError::OcrFailed(format!("Windows WinRT OCR error: {e}")))
    });

    let text = worker
        .join()
        .map_err(|_| CoreError::OcrFailed("Windows OCR worker thread panicked".to_string()))??;

    Ok(OcrResult {
        text,
        backend_used: "Windows Native OCR".to_string(),
        duration_ms: started.elapsed().as_millis(),
    })
}

#[cfg(not(target_os = "windows"))]
pub fn run_windows_native_ocr(
    _image: &PreparedImage,
    _source_lang: Language,
) -> Result<OcrResult, CoreError> {
    Err(CoreError::OcrUnavailable(
        "Windows Native OCR is only available on Windows 10/11".to_string(),
    ))
}

#[cfg(target_os = "windows")]
fn windows_ocr_worker(png_bytes: &[u8], source_lang: Language) -> windows::core::Result<String> {
    use windows::core::{Interface, HSTRING};
    use windows::Globalization::Language as WinLanguage;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, IRandomAccessStream, InMemoryRandomAccessStream};

    let stream = InMemoryRandomAccessStream::new()?;
    let out_stream = stream.GetOutputStreamAt(0)?;
    let writer = DataWriter::CreateDataWriter(&out_stream)?;
    writer.WriteBytes(png_bytes)?;
    writer.StoreAsync()?.get()?;
    writer.DetachStream()?;
    stream.Seek(0)?;

    let ir_stream: IRandomAccessStream = stream.cast()?;
    let decoder = BitmapDecoder::CreateAsync(&ir_stream)?.get()?;
    let bitmap = decoder.GetSoftwareBitmapAsync()?.get()?;

    let engine = if let Some(bcp47) = source_lang.bcp47() {
        let win_lang = WinLanguage::CreateLanguage(&HSTRING::from(bcp47))?;
        match OcrEngine::TryCreateFromLanguage(&win_lang) {
            Ok(eng) => eng,
            Err(_) => OcrEngine::TryCreateFromUserProfileLanguages()?,
        }
    } else {
        OcrEngine::TryCreateFromUserProfileLanguages()?
    };

    let ocr_result = engine.RecognizeAsync(&bitmap)?.get()?;
    let lines = ocr_result.Lines()?;
    let mut collected = Vec::new();
    for line in lines {
        let line_text = line.Text()?.to_string();
        let trimmed = line_text.trim();
        if !trimmed.is_empty() {
            collected.push(trimmed.to_string());
        }
    }

    if collected.is_empty() {
        Ok(ocr_result.Text()?.to_string().trim().to_string())
    } else {
        Ok(collected.join("\n"))
    }
}

/// Discovers the Tesseract executable using user config, PATH, or common Windows install paths.
pub fn find_tesseract_binary(custom_path: &str) -> Option<PathBuf> {
    let trimmed = custom_path.trim();
    if !trimmed.is_empty() {
        let candidate = PathBuf::from(trimmed);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if is_executable_in_path("tesseract") {
        return Some(PathBuf::from("tesseract"));
    }

    #[cfg(target_os = "windows")]
    {
        let mut candidates = vec![
            PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"),
        ];
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local_app)
                    .join("Programs")
                    .join("Tesseract-OCR")
                    .join("tesseract.exe"),
            );
        }
        for candidate in candidates {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

fn is_executable_in_path(bin: &str) -> bool {
    let mut cmd = Command::new(bin);
    cmd.arg("--version");
    apply_no_window(&mut cmd);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// Returns the version string of an available Tesseract binary, if installed.
pub fn tesseract_version(custom_path: &str) -> Option<(PathBuf, String)> {
    let bin = find_tesseract_binary(custom_path)?;
    let mut cmd = Command::new(&bin);
    cmd.arg("--version");
    apply_no_window(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let first_line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("tesseract")
        .trim()
        .to_string();
    Some((bin, first_line))
}

pub fn run_tesseract_ocr(
    image: &PreparedImage,
    source_lang: Language,
    config: &AppConfig,
) -> Result<OcrResult, CoreError> {
    let bin = find_tesseract_binary(&config.tesseract_path).ok_or_else(|| {
        CoreError::OcrUnavailable(
            "Tesseract binary not found in PATH or C:\\Program Files\\Tesseract-OCR".to_string(),
        )
    })?;

    let started = Instant::now();
    let temp_path = create_unique_temp_png_path();
    std::fs::write(&temp_path, &image.png_bytes)?;

    let lang_arg = source_lang.tesseract_code();
    let mut cmd = Command::new(&bin);
    cmd.arg(&temp_path).arg("stdout").arg("-l").arg(lang_arg);
    apply_no_window(&mut cmd);

    let output = cmd.output();
    let _ = std::fs::remove_file(&temp_path);

    let output =
        output.map_err(|e| CoreError::OcrFailed(format!("Failed to launch tesseract: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CoreError::OcrFailed(format!(
            "Tesseract exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(OcrResult {
        text,
        backend_used: format!("Tesseract ({})", Path::new(&bin).display()),
        duration_ms: started.elapsed().as_millis(),
    })
}

fn create_unique_temp_png_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("vt_ocr_{pid}_{nanos}.png"))
}

pub(crate) fn http_agent() -> Result<ureq::Agent, CoreError> {
    let tls = ureq::native_tls::TlsConnector::new()
        .map_err(|e| CoreError::TranslationFailed(format!("TLS initialization failed: {e}")))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .build())
}

pub fn run_openai_vision_ocr(
    image: &PreparedImage,
    source_lang: Language,
    config: &AppConfig,
) -> Result<OcrResult, CoreError> {
    let api_key = config
        .effective_openai_key()
        .ok_or(CoreError::ApiKeyMissing)?;

    let started = Instant::now();
    let endpoint = format!("{}/chat/completions", config.normalized_openai_base_url());
    let model = if config.openai_model.trim().is_empty() {
        "gpt-4o-mini"
    } else {
        config.openai_model.trim()
    };

    let lang_hint = if source_lang == Language::Auto {
        "Detect the language automatically.".to_string()
    } else {
        format!(
            "The primary language in the image is {}.",
            source_lang.display_name()
        )
    };

    let payload = json!({
        "model": model,
        "temperature": 0.0,
        "messages": [
            {
                "role": "system",
                "content": "You are a precise OCR engine. Extract all visible text from the image exactly as written, preserving line breaks. Return only the extracted text with no commentary or markdown fences."
            },
            {
                "role": "user",
                "content": [
                    {
                        "type": "text",
                        "text": format!("Extract all visible text from this image. {lang_hint}")
                    },
                    {
                        "type": "image_url",
                        "image_url": {
                            "url": image.to_data_uri()
                        }
                    }
                ]
            }
        ]
    });

    let agent = http_agent().map_err(|e| CoreError::OcrFailed(e.to_string()))?;
    let resp = agent
        .post(&endpoint)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| CoreError::OcrFailed(format!("OpenAI Vision request failed: {e}")))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| CoreError::OcrFailed(format!("Invalid JSON from OpenAI Vision: {e}")))?;

    let text = extract_openai_message_content(&body).ok_or_else(|| {
        CoreError::OcrFailed("OpenAI Vision returned no text content".to_string())
    })?;

    Ok(OcrResult {
        text,
        backend_used: format!("OpenAI Vision ({model})"),
        duration_ms: started.elapsed().as_millis(),
    })
}

pub(crate) fn extract_openai_message_content(body: &Value) -> Option<String> {
    body.get("choices")?
        .get(0)?
        .get("message")?
        .get("content")?
        .as_str()
        .map(|s| s.trim().to_string())
}

#[cfg(target_os = "windows")]
pub(crate) fn apply_no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn apply_no_window(_cmd: &mut Command) {}

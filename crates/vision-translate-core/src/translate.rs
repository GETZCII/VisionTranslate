use crate::config::{AppConfig, TranslationDomain, TranslatorChoice};
use crate::error::CoreError;
use crate::image_prep::PreparedImage;
use crate::languages::Language;
use crate::ocr::{extract_openai_message_content, http_agent};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Instant;

/// Parameters for a text translation call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationRequest {
    pub text: String,
    pub source: Language,
    pub target: Language,
    pub domain: TranslationDomain,
}

/// Output produced by a translation provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TranslationResult {
    pub translated_text: String,
    pub detected_source: Option<String>,
    pub provider_used: String,
    pub duration_ms: u128,
}

/// Combined output for single-call OpenAI Vision OCR + Translation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VisionTranslateOneShot {
    pub extracted_text: String,
    pub translated_text: String,
    pub provider_used: String,
    pub duration_ms: u128,
}

/// Translates text using the selected provider (`GoogleFree`, `MyMemory`, or `OpenAiLlm`).
pub fn run_translation(
    req: &TranslationRequest,
    config: &AppConfig,
) -> Result<TranslationResult, CoreError> {
    let trimmed = req.text.trim();
    if trimmed.is_empty() {
        return Err(CoreError::TranslationFailed(
            "Input text is empty".to_string(),
        ));
    }

    if req.target == Language::Auto {
        return Err(CoreError::TranslationFailed(
            "Target language cannot be 'Auto Detect'".to_string(),
        ));
    }

    match config.translator {
        TranslatorChoice::GoogleFree => match translate_google_free(req) {
            Ok(res) => Ok(res),
            Err(google_err) => {
                if req.source != Language::Auto {
                    if let Ok(fallback) = translate_mymemory(req) {
                        return Ok(TranslationResult {
                            provider_used: format!("{} (fallback)", fallback.provider_used),
                            ..fallback
                        });
                    }
                }
                Err(google_err)
            }
        },
        TranslatorChoice::MyMemory => translate_mymemory(req),
        TranslatorChoice::OpenAiLlm => translate_openai_llm(req, config),
    }
}

/// Parses the JSON array returned by `translate.googleapis.com/translate_a/single`.
pub fn parse_google_translate_payload(body: &Value) -> Option<(String, Option<String>)> {
    let segments = body.get(0)?.as_array()?;
    let mut translated = String::new();
    for seg in segments {
        if let Some(chunk) = seg.get(0).and_then(|v| v.as_str()) {
            translated.push_str(chunk);
        }
    }
    let detected = body.get(2).and_then(|v| v.as_str()).map(str::to_string);
    if translated.trim().is_empty() {
        None
    } else {
        Some((translated.trim().to_string(), detected))
    }
}

/// Parses the JSON response returned by `api.mymemory.translated.net/get`.
pub fn parse_mymemory_payload(body: &Value) -> Option<String> {
    let text = body
        .get("responseData")?
        .get("translatedText")?
        .as_str()?
        .trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn translate_google_free(req: &TranslationRequest) -> Result<TranslationResult, CoreError> {
    let started = Instant::now();
    let sl = urlencoding::encode(req.source.code());
    let tl = urlencoding::encode(req.target.code());
    let q = urlencoding::encode(req.text.trim());
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={sl}&tl={tl}&dt=t&q={q}"
    );

    let agent = http_agent()?;
    let resp = agent
        .get(&url)
        .set("User-Agent", "VisionTranslate/2.0")
        .call()
        .map_err(|e| CoreError::TranslationFailed(format!("Google Translate error: {e}")))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| CoreError::TranslationFailed(format!("Invalid Google JSON: {e}")))?;

    let (translated_text, detected_source) = parse_google_translate_payload(&body)
        .ok_or_else(|| CoreError::TranslationFailed("Empty Google Translate response".into()))?;

    Ok(TranslationResult {
        translated_text,
        detected_source,
        provider_used: "Google Translate".to_string(),
        duration_ms: started.elapsed().as_millis(),
    })
}

fn translate_mymemory(req: &TranslationRequest) -> Result<TranslationResult, CoreError> {
    if req.source == Language::Auto {
        return Err(CoreError::TranslationFailed(
            "MyMemory requires an explicit source language (not Auto)".to_string(),
        ));
    }

    let started = Instant::now();
    let langpair = format!("{}|{}", req.source.code(), req.target.code());
    let q = urlencoding::encode(req.text.trim());
    let pair_enc = urlencoding::encode(&langpair);
    let url = format!("https://api.mymemory.translated.net/get?q={q}&langpair={pair_enc}");

    let agent = http_agent()?;
    let resp = agent
        .get(&url)
        .set("User-Agent", "VisionTranslate/2.0")
        .call()
        .map_err(|e| CoreError::TranslationFailed(format!("MyMemory request error: {e}")))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| CoreError::TranslationFailed(format!("Invalid MyMemory JSON: {e}")))?;

    let translated_text = parse_mymemory_payload(&body)
        .ok_or_else(|| CoreError::TranslationFailed("Empty MyMemory translation".into()))?;

    Ok(TranslationResult {
        translated_text,
        detected_source: Some(req.source.code().to_string()),
        provider_used: "MyMemory".to_string(),
        duration_ms: started.elapsed().as_millis(),
    })
}

fn domain_instruction(domain: TranslationDomain) -> &'static str {
    match domain {
        TranslationDomain::General => {
            "Produce natural, fluent, idiomatic translations preserving formatting and line breaks."
        }
        TranslationDomain::Gaming => {
            "This text comes from a video game UI, HUD, or dialogue. Preserve placeholders ({0}, %s, [KEY]), keybinds, item/skill proper nouns when appropriate, and keep concise UI pacing."
        }
        TranslationDomain::Technical => {
            "This text is technical/developer documentation or terminal output. Never translate code identifiers, CLI flags, file paths, or JSON/HTML tags."
        }
        TranslationDomain::Academic => {
            "Use precise academic terminology and a formal register while preserving citations and equations."
        }
    }
}

fn translate_openai_llm(
    req: &TranslationRequest,
    config: &AppConfig,
) -> Result<TranslationResult, CoreError> {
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

    let source_desc = if req.source == Language::Auto {
        "the detected source language".to_string()
    } else {
        req.source.display_name().to_string()
    };

    let system_prompt = format!(
        "You are an expert translator. Translate from {} to {}. {} Return ONLY the translated text with no quotes or extra explanation.",
        source_desc,
        req.target.display_name(),
        domain_instruction(req.domain)
    );

    let payload = json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": req.text.trim() }
        ]
    });

    let agent = http_agent()?;
    let resp = agent
        .post(&endpoint)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| CoreError::TranslationFailed(format!("OpenAI LLM request failed: {e}")))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| CoreError::TranslationFailed(format!("Invalid OpenAI JSON: {e}")))?;

    let translated_text = extract_openai_message_content(&body).ok_or_else(|| {
        CoreError::TranslationFailed("OpenAI LLM returned empty translation".to_string())
    })?;

    Ok(TranslationResult {
        translated_text,
        detected_source: None,
        provider_used: format!("OpenAI ({model})"),
        duration_ms: started.elapsed().as_millis(),
    })
}

/// Performs OCR and context-aware translation in a single OpenAI Vision request.
pub fn vision_translate_one_shot(
    image: &PreparedImage,
    source: Language,
    target: Language,
    domain: TranslationDomain,
    config: &AppConfig,
) -> Result<VisionTranslateOneShot, CoreError> {
    if target == Language::Auto {
        return Err(CoreError::TranslationFailed(
            "Target language cannot be 'Auto Detect'".to_string(),
        ));
    }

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

    let source_hint = if source == Language::Auto {
        "Detect the source language automatically.".to_string()
    } else {
        format!("Source language: {}.", source.display_name())
    };

    let payload = json!({
        "model": model,
        "temperature": 0.1,
        "response_format": { "type": "json_object" },
        "messages": [
            {
                "role": "system",
                "content": format!(
                    "You extract text from images and translate it into {}. {} Return valid JSON strictly with two string keys: \"extracted_text\" and \"translated_text\".",
                    target.display_name(),
                    domain_instruction(domain)
                )
            },
            {
                "role": "user",
                "content": [
                    {
                        "type": "text",
                        "text": format!("Transcribe all visible text and translate it to {}. {source_hint}", target.display_name())
                    },
                    {
                        "type": "image_url",
                        "image_url": { "url": image.to_data_uri() }
                    }
                ]
            }
        ]
    });

    let agent = http_agent()?;
    let resp = agent
        .post(&endpoint)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| CoreError::TranslationFailed(format!("OpenAI Vision-Translate error: {e}")))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| CoreError::TranslationFailed(format!("Invalid JSON response: {e}")))?;

    let content = extract_openai_message_content(&body).ok_or_else(|| {
        CoreError::TranslationFailed("Empty response from OpenAI Vision-Translate".into())
    })?;

    let parsed = parse_one_shot_json(&content).ok_or_else(|| {
        CoreError::TranslationFailed("OpenAI response did not match expected JSON schema".into())
    })?;

    Ok(VisionTranslateOneShot {
        extracted_text: parsed.0,
        translated_text: parsed.1,
        provider_used: format!("OpenAI Vision ({model})"),
        duration_ms: started.elapsed().as_millis(),
    })
}

/// Parses `{"extracted_text": "...", "translated_text": "..."}` even if wrapped in code fences.
pub fn parse_one_shot_json(raw: &str) -> Option<(String, String)> {
    let cleaned = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let v: Value = serde_json::from_str(cleaned).ok()?;
    let extracted = v.get("extracted_text")?.as_str()?.trim().to_string();
    let translated = v.get("translated_text")?.as_str()?.trim().to_string();
    Some((extracted, translated))
}

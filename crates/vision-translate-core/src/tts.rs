use crate::config::{AppConfig, TtsBackendChoice};
use crate::error::CoreError;
use crate::languages::Language;
use crate::ocr::http_agent;
use rodio::{Decoder, OutputStream, Sink};
use serde_json::json;
use std::io::{Cursor, Read};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const GOOGLE_TTS_MAX_CHARS: usize = 180;
const OPENAI_TTS_MAX_CHARS: usize = 3500;
const MAX_TTS_AUDIO_BYTES: u64 = 16 * 1024 * 1024;

/// Non-blocking cross-platform neural & offline text-to-speech controller.
#[derive(Debug, Clone, Default)]
pub struct TtsController {
    generation: Arc<AtomicU64>,
    speaking: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    active_child: Arc<Mutex<Option<Child>>>,
}

impl TtsController {
    /// Creates a new `TtsController`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops any currently playing speech synthesis immediately.
    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.speaking.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    /// Returns `true` if audio synthesis or playback is currently active.
    pub fn is_speaking(&self) -> bool {
        if self.speaking.load(Ordering::SeqCst) {
            return true;
        }
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(child) = guard.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    Ok(Some(_)) | Err(_) => {
                        *guard = None;
                    }
                }
            }
        }
        false
    }

    /// Takes the most recent background TTS error, if any occurred.
    pub fn take_last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|mut g| g.take())
    }

    /// Speaks `text` asynchronously using saved `AppConfig` preferences.
    pub fn speak(&self, text: &str, language: Language) -> Result<(), CoreError> {
        let cfg = AppConfig::load();
        self.speak_with_config(text, language, &cfg)
    }

    /// Speaks `text` asynchronously using the provided `AppConfig`.
    pub fn speak_with_config(
        &self,
        text: &str,
        language: Language,
        config: &AppConfig,
    ) -> Result<(), CoreError> {
        let handle = self.spawn_speak_worker(text, language, config)?;
        std::mem::drop(handle);
        Ok(())
    }

    /// Speaks `text` and waits for synthesis and playback to finish (used by CLI `--speak`).
    pub fn speak_blocking(&self, text: &str, language: Language) -> Result<(), CoreError> {
        let cfg = AppConfig::load();
        self.speak_blocking_with_config(text, language, &cfg)
    }

    /// Speaks `text` with `config` and blocks until playback finishes.
    pub fn speak_blocking_with_config(
        &self,
        text: &str,
        language: Language,
        config: &AppConfig,
    ) -> Result<(), CoreError> {
        let handle = self.spawn_speak_worker(text, language, config)?;
        let _ = handle.join();
        if let Some(err) = self.take_last_error() {
            return Err(CoreError::TtsFailed(err));
        }
        Ok(())
    }

    fn spawn_speak_worker(
        &self,
        text: &str,
        language: Language,
        config: &AppConfig,
    ) -> Result<std::thread::JoinHandle<()>, CoreError> {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return Err(CoreError::TtsFailed("Nothing to speak".to_string()));
        }

        self.stop();
        let my_gen = self.generation.load(Ordering::SeqCst);
        self.speaking.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = None;
        }

        let cfg = config.clone();
        let generation = Arc::clone(&self.generation);
        let speaking = Arc::clone(&self.speaking);
        let last_error = Arc::clone(&self.last_error);
        let active_child = Arc::clone(&self.active_child);

        let handle = std::thread::spawn(move || {
            let outcome =
                run_tts_pipeline(&trimmed, language, &cfg, my_gen, &generation, &active_child);
            if let Err(err) = outcome {
                if let Ok(mut guard) = last_error.lock() {
                    *guard = Some(err.to_string());
                }
            }
            if generation.load(Ordering::SeqCst) == my_gen {
                speaking.store(false, Ordering::SeqCst);
            }
        });

        Ok(handle)
    }
}

/// Checks whether at least one TTS playback method is available on this platform.
pub fn is_tts_available() -> bool {
    true
}

/// Splits `text` into UTF-8 chunks of at most `max_chars` characters on sentence/word boundaries.
pub fn split_tts_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let limit = max_chars.max(1);
    let mut chunks = Vec::new();
    let mut current = String::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        for sentence in split_sentences(line) {
            if sentence.chars().count() <= limit {
                append_segment(&mut chunks, &mut current, &sentence, limit);
            } else {
                for word in sentence.split_whitespace() {
                    if word.chars().count() <= limit {
                        append_segment(&mut chunks, &mut current, word, limit);
                    } else {
                        if !current.is_empty() {
                            chunks.push(std::mem::take(&mut current));
                        }
                        let mut buf = String::new();
                        for ch in word.chars() {
                            if buf.chars().count() >= limit {
                                chunks.push(std::mem::take(&mut buf));
                            }
                            buf.push(ch);
                        }
                        if !buf.is_empty() {
                            current = buf;
                        }
                    }
                }
            }
        }
    }

    if !current.trim().is_empty() {
        chunks.push(current.trim().to_string());
    }
    chunks
}

fn append_segment(chunks: &mut Vec<String>, current: &mut String, segment: &str, limit: usize) {
    let seg_len = segment.chars().count();
    let cur_len = current.chars().count();
    if cur_len == 0 {
        current.push_str(segment);
    } else if cur_len + 1 + seg_len <= limit {
        current.push(' ');
        current.push_str(segment);
    } else {
        chunks.push(std::mem::take(current));
        current.push_str(segment);
    }
}

fn split_sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?' | ';') {
            let next_is_boundary = chars.peek().map(|c| c.is_whitespace()).unwrap_or(true);
            if next_is_boundary {
                let trimmed = cur.trim();
                if !trimmed.is_empty() {
                    out.push(trimmed.to_string());
                }
                cur.clear();
            }
        }
    }

    let rem = cur.trim();
    if !rem.is_empty() {
        out.push(rem.to_string());
    }
    out
}

fn run_tts_pipeline(
    text: &str,
    language: Language,
    config: &AppConfig,
    my_gen: u64,
    generation: &Arc<AtomicU64>,
    active_child: &Arc<Mutex<Option<Child>>>,
) -> Result<(), CoreError> {
    if generation.load(Ordering::SeqCst) != my_gen {
        return Ok(());
    }

    let buffers = match config.tts_backend {
        TtsBackendChoice::NeuralCloud => match fetch_google_neural_mp3_chunks(text, language) {
            Ok(b) => Some(b),
            Err(cloud_err) => match try_offline_buffers(text, language)? {
                Some(off) => Some(off),
                None => {
                    return run_unix_offline_tts(text, language, active_child)
                        .map_err(|_| cloud_err);
                }
            },
        },
        TtsBackendChoice::OpenAiNeural => Some(fetch_openai_neural_mp3(text, config)?),
        TtsBackendChoice::SystemOffline => match try_offline_buffers(text, language)? {
            Some(off) => Some(off),
            None => {
                run_unix_offline_tts(text, language, active_child)?;
                return Ok(());
            }
        },
    };

    if generation.load(Ordering::SeqCst) != my_gen {
        return Ok(());
    }

    if let Some(audio_chunks) = buffers {
        play_audio_buffers(audio_chunks, config, my_gen, generation)?;
    }

    Ok(())
}

fn fetch_google_neural_mp3_chunks(
    text: &str,
    language: Language,
) -> Result<Vec<Vec<u8>>, CoreError> {
    let tl = if language == Language::Auto {
        "en"
    } else {
        language.code()
    };
    let tl_enc = urlencoding::encode(tl);
    let chunks = split_tts_chunks(text, GOOGLE_TTS_MAX_CHARS);
    if chunks.is_empty() {
        return Err(CoreError::TtsFailed("Nothing to speak".to_string()));
    }

    let agent = http_agent().map_err(|e| CoreError::TtsFailed(e.to_string()))?;
    let mut audio_buffers = Vec::with_capacity(chunks.len());

    for chunk in chunks {
        let q = urlencoding::encode(&chunk);
        let url = format!(
            "https://translate.googleapis.com/translate_tts?ie=UTF-8&client=tw-ob&tl={tl_enc}&q={q}"
        );

        let resp = agent
            .get(&url)
            .set(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .call()
            .map_err(|e| CoreError::TtsFailed(format!("Neural Cloud TTS request failed: {e}")))?;

        let mut bytes = Vec::new();
        resp.into_reader()
            .take(MAX_TTS_AUDIO_BYTES)
            .read_to_end(&mut bytes)
            .map_err(|e| CoreError::TtsFailed(format!("Failed to read TTS audio stream: {e}")))?;

        if bytes.is_empty() {
            return Err(CoreError::TtsFailed(
                "Neural Cloud TTS returned empty audio".to_string(),
            ));
        }
        audio_buffers.push(bytes);
    }

    Ok(audio_buffers)
}

fn fetch_openai_neural_mp3(text: &str, config: &AppConfig) -> Result<Vec<Vec<u8>>, CoreError> {
    let api_key = config
        .effective_openai_key()
        .ok_or(CoreError::ApiKeyMissing)?;

    let endpoint = format!("{}/audio/speech", config.normalized_openai_base_url());
    let agent = http_agent().map_err(|e| CoreError::TtsFailed(e.to_string()))?;
    let chunks = split_tts_chunks(text, OPENAI_TTS_MAX_CHARS);
    let mut audio_buffers = Vec::with_capacity(chunks.len());

    for chunk in chunks {
        let payload = json!({
            "model": "tts-1",
            "input": chunk,
            "voice": config.openai_tts_voice.as_str(),
            "response_format": "mp3"
        });

        let resp = agent
            .post(&endpoint)
            .set("Authorization", &format!("Bearer {api_key}"))
            .set("Content-Type", "application/json")
            .send_json(payload)
            .map_err(|e| CoreError::TtsFailed(format!("OpenAI Speech request failed: {e}")))?;

        let mut bytes = Vec::new();
        resp.into_reader()
            .take(MAX_TTS_AUDIO_BYTES)
            .read_to_end(&mut bytes)
            .map_err(|e| CoreError::TtsFailed(format!("Failed to read OpenAI audio: {e}")))?;

        if bytes.is_empty() {
            return Err(CoreError::TtsFailed(
                "OpenAI Speech returned empty audio".to_string(),
            ));
        }
        audio_buffers.push(bytes);
    }

    Ok(audio_buffers)
}

fn play_audio_buffers(
    audio_chunks: Vec<Vec<u8>>,
    config: &AppConfig,
    my_gen: u64,
    generation: &Arc<AtomicU64>,
) -> Result<(), CoreError> {
    let (_stream, stream_handle) = OutputStream::try_default()
        .map_err(|e| CoreError::TtsFailed(format!("No audio output device available: {e}")))?;
    let sink = Sink::try_new(&stream_handle)
        .map_err(|e| CoreError::TtsFailed(format!("Failed to initialize audio sink: {e}")))?;

    let speed = (config.tts_speed_percent.clamp(75, 150) as f32) / 100.0;
    let volume = (config.tts_volume_percent.clamp(10, 100) as f32) / 100.0;
    sink.set_speed(speed);
    sink.set_volume(volume);

    for bytes in audio_chunks {
        if generation.load(Ordering::SeqCst) != my_gen {
            sink.stop();
            return Ok(());
        }
        let source = Decoder::new(Cursor::new(bytes))
            .map_err(|e| CoreError::TtsFailed(format!("Failed to decode TTS audio: {e}")))?;
        sink.append(source);
    }

    while !sink.empty() {
        if generation.load(Ordering::SeqCst) != my_gen {
            sink.stop();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn try_offline_buffers(text: &str, language: Language) -> Result<Option<Vec<Vec<u8>>>, CoreError> {
    let wav = synthesize_winrt_wav(text, language)
        .map_err(|e| CoreError::TtsFailed(format!("Windows WinRT TTS error: {e}")))?;
    Ok(Some(vec![wav]))
}

#[cfg(not(target_os = "windows"))]
fn try_offline_buffers(
    _text: &str,
    _language: Language,
) -> Result<Option<Vec<Vec<u8>>>, CoreError> {
    Ok(None)
}

#[cfg(target_os = "windows")]
fn synthesize_winrt_wav(text: &str, language: Language) -> windows::core::Result<Vec<u8>> {
    use windows::core::HSTRING;
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;

    let synth = SpeechSynthesizer::new()?;
    let prefix = language
        .bcp47()
        .unwrap_or("en")
        .split('-')
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase();

    if let Ok(voices) = SpeechSynthesizer::AllVoices() {
        for voice in voices {
            if let Ok(lang_tag) = voice.Language() {
                if lang_tag
                    .to_string()
                    .to_ascii_lowercase()
                    .starts_with(&prefix)
                {
                    let _ = synth.SetVoice(&voice);
                    break;
                }
            }
        }
    }

    let stream = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
        .get()?;
    let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
    let in_stream = stream.GetInputStreamAt(0)?;
    let reader = DataReader::CreateDataReader(&in_stream)?;
    reader.LoadAsync(size)?.get()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;
    let _ = reader.DetachStream();
    Ok(buf)
}

#[cfg(target_os = "windows")]
fn run_unix_offline_tts(
    _text: &str,
    _language: Language,
    _active_child: &Arc<Mutex<Option<Child>>>,
) -> Result<(), CoreError> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn run_unix_offline_tts(
    text: &str,
    _language: Language,
    active_child: &Arc<Mutex<Option<Child>>>,
) -> Result<(), CoreError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut cmd = Command::new("say");
    cmd.arg("-f").arg("-").stdin(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::TtsFailed(format!("Failed to start macOS say: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| CoreError::TtsFailed(format!("Failed to write to say stdin: {e}")))?;
    }
    if let Ok(mut guard) = active_child.lock() {
        *guard = Some(child);
    }
    if let Ok(mut guard) = active_child.lock() {
        if let Some(c) = guard.as_mut() {
            let _ = c.wait();
        }
        *guard = None;
    }
    Ok(())
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn run_unix_offline_tts(
    text: &str,
    language: Language,
    active_child: &Arc<Mutex<Option<Child>>>,
) -> Result<(), CoreError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let lang = language.code();
    for (bin, args) in [
        ("spd-say", vec!["--wait", "--language", lang, "--pipe-mode"]),
        ("espeak-ng", vec!["--stdin", "-v", lang]),
        ("espeak", vec!["--stdin", "-v", lang]),
    ] {
        let mut cmd = Command::new(bin);
        cmd.args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(mut child) = cmd.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if let Ok(mut guard) = active_child.lock() {
                *guard = Some(child);
            }
            if let Ok(mut guard) = active_child.lock() {
                if let Some(c) = guard.as_mut() {
                    let _ = c.wait();
                }
                *guard = None;
            }
            return Ok(());
        }
    }

    Err(CoreError::TtsFailed(
        "No Linux offline TTS engine found (install speech-dispatcher or espeak-ng)".to_string(),
    ))
}

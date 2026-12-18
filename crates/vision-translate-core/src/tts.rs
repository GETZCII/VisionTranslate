use crate::error::CoreError;
use crate::languages::Language;
#[cfg(target_os = "windows")]
use crate::ocr::apply_no_window;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Non-blocking cross-platform text-to-speech controller with stop support.
#[derive(Debug, Clone, Default)]
pub struct TtsController {
    active_child: Arc<Mutex<Option<Child>>>,
}

impl TtsController {
    /// Creates a new `TtsController`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops any currently playing speech synthesis process.
    pub fn stop(&self) {
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    /// Returns `true` if a speech process is currently running.
    pub fn is_speaking(&self) -> bool {
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(child) = guard.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    Ok(Some(_)) | Err(_) => {
                        *guard = None;
                        return false;
                    }
                }
            }
        }
        false
    }

    /// Speaks `text` asynchronously using OS-native speech synthesis without blocking the caller.
    pub fn speak(&self, text: &str, language: Language) -> Result<(), CoreError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(CoreError::TtsFailed("Nothing to speak".to_string()));
        }

        self.stop();

        let child = spawn_tts_process(trimmed, language)?;
        if let Ok(mut guard) = self.active_child.lock() {
            *guard = Some(child);
        }
        Ok(())
    }

    /// Speaks `text` and waits for playback to complete (useful for CLI `--speak`).
    pub fn speak_blocking(&self, text: &str, language: Language) -> Result<(), CoreError> {
        self.speak(text, language)?;
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.wait();
            }
        }
        Ok(())
    }
}

/// Checks whether an OS text-to-speech command appears available.
pub fn is_tts_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("which")
            .arg("say")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        for bin in ["spd-say", "espeak-ng", "espeak"] {
            if Command::new("which")
                .arg(bin)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
            {
                return true;
            }
        }
        false
    }
}

#[cfg(target_os = "windows")]
fn spawn_tts_process(text: &str, language: Language) -> Result<Child, CoreError> {
    let culture_prefix = language
        .bcp47()
        .unwrap_or("en")
        .split('-')
        .next()
        .unwrap_or("en");
    // Text is streamed over stdin so arbitrary OCR/user input never undergoes shell interpolation.
    let ps_script = format!(
        "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; \
         $text = [Console]::In.ReadToEnd(); \
         if ([string]::IsNullOrWhiteSpace($text)) {{ exit 0 }}; \
         Add-Type -AssemblyName System.Speech; \
         $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         $match = $s.GetInstalledVoices() | Where-Object {{ $_.Enabled -and $_.VoiceInfo.Culture.Name -like '{culture_prefix}*' }} | Select-Object -First 1; \
         if ($match) {{ $s.SelectVoice($match.VoiceInfo.Name) }}; \
         $s.Speak($text)"
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    apply_no_window(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::TtsFailed(format!("Failed to start PowerShell TTS: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| CoreError::TtsFailed(format!("Failed to write text to TTS stdin: {e}")))?;
    }

    Ok(child)
}

#[cfg(target_os = "macos")]
fn spawn_tts_process(text: &str, _language: Language) -> Result<Child, CoreError> {
    let mut cmd = Command::new("say");
    cmd.arg("-f").arg("-").stdin(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::TtsFailed(format!("Failed to start macOS say: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| CoreError::TtsFailed(format!("Failed to write text to say stdin: {e}")))?;
    }
    Ok(child)
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn spawn_tts_process(text: &str, language: Language) -> Result<Child, CoreError> {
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
            return Ok(child);
        }
    }

    Err(CoreError::TtsFailed(
        "No Linux TTS engine found (install speech-dispatcher or espeak-ng)".to_string(),
    ))
}

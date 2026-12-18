# AGENTS.md — Coding Agent & OpenAI Codex Guide

This repository uses a pure-Rust Cargo workspace so both human contributors and automated coding agents (such as OpenAI Codex) can build, lint, test, and verify changes deterministically.

## Workspace Architecture

- `crates/vision-translate-core`: Pure-Rust core library (`Language`, `AppConfig`, `PreparedImage`, OCR engines, translation providers, `TtsController`, `HistoryStore`, `SystemDiagnostics`).
- `crates/vision-translate-cli`: Fast terminal binary (`vt`) built with `clap`.
- `crates/vision-translate-gui`: Cross-platform native desktop application (`vision-translate`) built with `eframe` / `egui` (`glow` backend).

## Standard Verification Commands

Run all checks from the workspace root before opening a Pull Request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Engineering & Security Rules

1. **Zero C/C++ build dependencies:** Keep `ureq` (`native-tls` + `default-features = false`), `eframe` (`glow` + `default-features = false`), and `image` free of heavy C/C++ sys-crates so Windows GNU/MSVC, Linux, and macOS builds remain fast and portable.
2. **Thread safety for WinRT:** Never invoke WinRT `.get()` directly on the `eframe` GUI STA thread. Always run Windows Native OCR inside an isolated worker thread (`std::thread::spawn`).
3. **Command & shell safety:** Never interpolate OCR or user-provided text into shell command strings. Pass TTS text via `stdin` (UTF-8) to child processes.
4. **No secrets in repo:** Never commit API keys (`OPENAI_API_KEY`) or personal config files.
5. **Platform isolation:** Keep Windows-only `windows` crate calls strictly behind `#[cfg(target_os = "windows")]` and provide clean fallbacks or errors for Linux/macOS so CI stays green on all three OS runners.

## Pull Request Checklist

- [ ] New pure-logic functions include unit tests in `crates/vision-translate-core/src/lib.rs`.
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass cleanly.
- [ ] `CHANGELOG.md` and `README.md` are updated when user-facing CLI flags, settings, or backends change.

# Changelog

All notable changes to **VisionTranslate** are documented in this file.

## [2.2.0] - 2026-12-18

### Added & Changed
- **Natural Neural Cloud TTS (New Default):** Replaced robotic Windows SAPI5 subprocess speech with an in-process pure-Rust `rodio` (`symphonia-mp3` + `symphonia-wav`) audio engine streaming natural Neural Cloud voices across 15+ languages with automatic offline fallback.
- **OpenAI Neural Speech (`/v1/audio/speech`):** Added selectable OpenAI studio voices (`Nova`, `Alloy`, `Ash`, `Coral`, `Onyx`, `Sage`, `Shimmer`).
- **Upgraded Windows Offline Fallback:** Uses native WinRT `Windows.Media.SpeechSynthesis.SpeechSynthesizer` (OneCore voices) instead of legacy SAPI5 PowerShell calls.
- **Voice Controls & Preview:** Added `Speech Speed` (75%–150%), `Volume` (10%–100%), and Turkish/English **Test Voice** preview buttons in Settings.

## [2.1.0] - 2026-12-18

### Added
- **Native Screen Capture (`vision-translate-core::capture`):** Direct OS screen capture using Win32 GDI (`BitBlt` / `GetDIBits`) on Windows, `screencapture` on macOS, and `grim` / `gnome-screenshot` / `import` on Linux, with optional `x,y,width,height` region cropping.
- **CLI `vt capture` & `vt batch`:** Capture the screen directly from the terminal (`vt capture --region x,y,w,h --save out.png`) or batch-process an entire folder of screenshots into Markdown/JSON (`vt batch <dir> --output report.md`).
- **GUI `Capture Screen` Button & Region Setting:** Capture and translate the full virtual desktop or a configured screen region in one click from the toolbar.
- **`crates.io` Packaging Readiness:** Added workspace `keywords`, `categories`, `readme`, and versioned internal dependency declarations across all three crates.

## [2.0.0] - 2026-12-18

### Added
- **Complete Pure-Rust Rewrite:** Rebuilt from the ground up as a 3-crate Cargo workspace (`vision-translate-core`, `vision-translate-cli`, `vision-translate-gui`).
- **Zero-Install Windows Native OCR:** Uses `Windows.Media.Ocr` (`WinRT`) via an isolated MTA worker thread—no mandatory external Tesseract installation needed on Windows 10/11.
- **Multi-Engine Fallback:** Supports `Auto` (Windows Native -> Tesseract -> OpenAI Vision), manual Tesseract discovery, and OpenAI Vision (`gpt-4o-mini` / `gpt-4o` / custom compatible endpoints).
- **Context-Aware LLM & Free Translation:** Supports Google Translate (free), MyMemory (free), and OpenAI LLM translation with domain hints (`General`, `Gaming`, `Technical`, `Academic`), plus single-call `vision_translate_one_shot`.
- **15+ Languages:** Auto-detect source plus English, Turkish, German, French, Spanish, Italian, Portuguese, Russian, Japanese, Korean, Chinese (Simplified), Arabic, Dutch, Polish, and Ukrainian.
- **New `vt` CLI:** Subcommands for `image`, `clipboard`, `text`, `doctor`, and `languages` with `--json`, `--speak`, and `--copy` flags.
- **Native Desktop GUI (`eframe`/`egui`):** Dark/Light themes, `Ctrl+V` clipboard image/text paste, drag-and-drop image support, automatic 2x upscaling for small UI/game screenshots, collapsible image preview, searchable history with Markdown export, and non-blocking TTS with Stop support.
- **Open-Source Tooling:** Added `AGENTS.md`, GitHub Actions CI (`ubuntu`, `windows`, `macos`), automated release packaging with SHA256 checksums, unit tests, and community templates.

## [1.0.0] - 2025-12-28

### Added
- Initial Python / Tkinter release (`VisionTranslate1.0.zip`) with English-to-Turkish Tesseract OCR, `Ctrl+V` clipboard support, Google Translate, and Windows TTS.

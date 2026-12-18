# Changelog

All notable changes to **VisionTranslate** are documented in this file.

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

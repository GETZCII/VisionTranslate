# VisionTranslate v2.0

**Instant, lightweight, pure-Rust screen OCR, translation, and text-to-speech — for desktop and CLI.**

[![CI](https://github.com/GETZCII/VisionTranslate/actions/workflows/ci.yml/badge.svg)](https://github.com/GETZCII/VisionTranslate/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

VisionTranslate lets gamers, developers, students, and readers grab any screenshot (`Win+Shift+S` / `Ctrl+V`), drop an image file, or run a terminal command (`vt`) to extract text, translate across **15+ languages**, and listen to native pronunciation.

---

## What's New in v2.0 (Pure-Rust Rewrite)

Version 1.0 was a 43 MB bundled Python + Tkinter `.exe` limited to English -> Turkish and required manually installing Tesseract into `C:\Program Files\Tesseract-OCR`. **Version 2.0 is a complete rewrite from scratch in pure Rust:**

| Feature | v1.0 (Python / Tkinter) | v2.0 (Pure Rust Workspace) |
| --- | --- | --- |
| **Binary Footprint** | ~43 MB bundled `.exe` | Compact native Rust binaries (`vision-translate` + `vt`) |
| **Windows Setup** | Mandatory Tesseract installer | **Zero-install Windows Native OCR** (`Windows.Media.Ocr`) out of the box |
| **OCR Engines** | Tesseract only | `Auto` chain: **Windows Native -> Tesseract -> OpenAI Vision** |
| **Translation** | Google Translate (EN -> TR) | **Google Free**, **MyMemory**, and **OpenAI LLM** (context/domain-aware) |
| **Languages** | English -> Turkish | **15+ languages** + Auto-Detect + 1-click swap |
| **Interfaces** | Desktop GUI only | **Native `egui` Desktop GUI** + **`vt` CLI** (`--json`, `--speak`, `--copy`) |
| **Game & UI Clarity** | Raw image pass-through | Automatic **2x upscaling** for small HUD/tooltip captures |
| **Platforms** | Windows only | **Windows, Linux, and macOS** |

---

## Key Features

- **Zero-Install Offline OCR on Windows:** Automatically uses the built-in Windows 10/11 WinRT `OcrEngine` on an isolated background thread so the UI never freezes.
- **Optional AI Vision & Context-Aware Translation:** Switch OCR and/or Translator to OpenAI (`gpt-4o-mini`, `gpt-4o`, or any OpenAI-compatible base URL) with domain prompts for **General**, **Gaming / UI**, **Technical / Code**, and **Academic** text.
- **One-Shot Vision Mode:** When both OCR and Translator are set to OpenAI, VisionTranslate extracts and translates in a single API call.
- **Instant Clipboard & Drag-and-Drop:** Press `Ctrl+V` anywhere in the app or drag & drop PNG/JPEG/BMP/WebP files.
- **Natural Neural Text-to-Speech (v2.2):** Speaks source or translated text in-process via `rodio` using natural **Neural Cloud** voices (free across 15+ languages), optional **OpenAI Neural Speech** (`Nova`, `Alloy`, `Ash`, `Coral`, `Onyx`, `Sage`, `Shimmer`), or upgraded offline OS voices (WinRT OneCore on Windows, `say` on macOS, `spd-say`/`espeak-ng` on Linux), with speed/volume sliders and instant **Stop** control.
- **History & Markdown Export:** Keeps your last 50 translations searchable locally and exports cleanly to Markdown.

---

## Quick Start

### 1. Download Prebuilt Binaries or Install via Cargo
Grab the latest archive for Windows, Linux, or macOS from [**GitHub Releases**](https://github.com/GETZCII/VisionTranslate/releases), or install via Cargo (once published on crates.io):

```bash
cargo install vision-translate-cli
cargo install vision-translate-gui
```

### 2. Run the Desktop App
Launch `vision-translate` (`vision-translate.exe` on Windows):
1. Take a screenshot (`Win+Shift+S` on Windows).
2. Press **`Ctrl+V`** inside VisionTranslate (or drag & drop an image).
3. View extracted text + translation side-by-side, copy, or click **Speak**.

### 3. Use the `vt` CLI

```bash
# Check local OCR languages, Tesseract, TTS, and OpenAI configuration
vt doctor

# Extract text from an image and translate English -> Turkish
vt image screenshot.png --from en --to tr

# Capture your screen directly (or a specific x,y,width,height region) and translate
vt capture --from en --to tr
vt capture --region 100,100,800,300 --save capture.png --from en --to tr --json

# Batch OCR & translate an entire folder of screenshots into a Markdown report
vt batch ./screenshots --from en --to tr --output translations.md

# Translate whatever image or text is currently on your clipboard as JSON
vt clipboard --to tr --json

# Translate text with Gaming domain context and speak aloud
vt text "Press [E] to salvage core components" --from en --to tr --domain gaming --speak

# List supported languages
vt languages
```

---

## Configuration & OpenAI Mode

Settings are stored in your OS config folder (`%APPDATA%\VisionTranslate\config.json` on Windows, `~/.config/VisionTranslate/config.json` on Linux/macOS).

To use **OpenAI Vision** or **OpenAI LLM Translation**, either enter your key in **Settings** or set the environment variable:

```bash
export OPENAI_API_KEY="sk-..."
```

*(You can also point `OpenAI Base URL` to any OpenAI-compatible local/cloud endpoint.)*

---

## Building from Source

### Prerequisites
- Rust stable toolchain (`1.80+`) via [rustup](https://rustup.rs/)
- On Linux:
  ```bash
  sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libasound2-dev pkg-config
  ```

### Build & Test

```bash
git clone https://github.com/GETZCII/VisionTranslate.git
cd VisionTranslate

cargo test --workspace
cargo build --workspace --release
```

Compiled binaries will be in `target/release/vision-translate` and `target/release/vt`.

---

## Contributing & AI Coding Agents

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) (structured instructions for OpenAI Codex and automated coding agents).

---

## Türkçe Özet (v2.0)

**VisionTranslate v2.0**, Python ve Tkinter tabanlı 43 MB'lık v1.0 sürümünün **tamamen sıfırdan saf Rust ile** yeniden yazılmış halidir:

- **Ek Kurulum Gerektirmez:** Windows 10/11 üzerinde gömülü **Windows Native OCR** motorunu otomatik kullanır; harici Tesseract kurulumu zorunlu değildir.
- **Çoklu Motor & Yapay Zeka Desteği:** İsteğe bağlı olarak Tesseract veya **OpenAI Vision / GPT (`gpt-4o-mini`, `gpt-4o`)** ile oyun, teknik veya akademik bağlama duyarlı çeviri yapabilir.
- **15+ Dil & İki Arayüz:** Hem modern koyu/açık temalı masaüstü uygulaması (`vision-translate`) hem de hızlı terminal aracı (`vt`) içerir.
- **Pano ve Sürükle-Bırak:** `Win+Shift+S` ile ekran görüntüsü alıp uygulamada `Ctrl+V` yapmanız yeterlidir.

---

## Author

Developed by **Muhammed Berat YILMAZ ([GETZCII](https://github.com/GETZCII))** — Licensed under [GPL-3.0](LICENSE).

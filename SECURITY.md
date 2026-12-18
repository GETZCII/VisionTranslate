# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in **VisionTranslate** (for example, unsafe command execution, credential handling issues, or parsing panics on crafted images):

1. Please **do not** open a public GitHub issue with exploit details.
2. Open a private GitHub Security Advisory via the repository's **Security -> Advisories** tab, or email the maintainer (`beratyilmaz3423@gmail.com`) with reproduction steps.
3. We aim to acknowledge reports within 72 hours and ship a patch release promptly.

## Security Design Notes

- **Local-First by Default:** Screenshots stay on your machine when using Windows Native OCR or local Tesseract.
- **No Shell Interpolation for TTS/OCR:** All OCR and TTS text is passed safely via temporary files or UTF-8 `stdin` pipes—never interpolated into shell command strings.
- **API Keys:** `OPENAI_API_KEY` can be supplied via environment variable so keys never need to be stored on disk.

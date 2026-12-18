# Contributing to VisionTranslate

Thank you for helping improve **VisionTranslate**!

## Getting Started

1. Install stable Rust (`rustup`, `clippy`, `rustfmt`).
2. Clone the repository:
   ```bash
   git clone https://github.com/GETZCII/VisionTranslate.git
   cd VisionTranslate
   ```
3. Run the verification suite:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

On Linux, install the GUI windowing dependencies first:

```bash
sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libasound2-dev pkg-config
```

## Guidelines

- Keep `vision-translate-core` modular and well-tested.
- Avoid introducing C/C++ build-time dependencies (`cc` / `openssl-sys` / `ring`) so builds stay lightweight across Windows, Linux, and macOS.
- Read [AGENTS.md](AGENTS.md) if you are using an AI coding assistant or Codex.
- Follow the [Pull Request template](.github/PULL_REQUEST_TEMPLATE.md) when submitting changes.

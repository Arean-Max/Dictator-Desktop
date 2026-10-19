<div align="center">

<h1>Dictator Desktop</h1>

<p>Lightweight, zero-telemetry Rust fork of Telegram Dictator for Linux and Windows</p>

![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust)
![License](https://img.shields.io/badge/License-MIT-blue?style=flat-square)
![Platforms](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-1f1f1f?style=flat-square)

**English** | [Русский](README.ru.md)

</div>

---

## Why I built this

The upstream [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) targets only macOS 14+ with SwiftUI, Apple Virtualization, AVFoundation, and Keychain APIs. Running it on Linux or Windows meant either heavy Electron wrappers or brittle scripts.

Dictator Desktop rewrites the core runtime, localhost LLM proxy, secret vault, sandbox runner, Telegram Bot bridge, and SettingsMono UI natively in Rust. No WebView runtime, no JVM or Python background memory services, and zero outbound analytics.

## Features

- **Low RAM footprint**: Built with `eframe` (`glow`), embedded `rusqlite` (`bundled`), lazy audio buffers allocated only while recording, and automatic idle unloading of local `llama-server` processes.
- **Zero telemetry**: Analytics SDKs, telemetry reporters, and background beacons are stripped out. Activity stays in a local redacted 256-line journal and local SQLite database.
- **Local AI and Hugging Face Hub**: 2-click switching between Ollama, LM Studio, `llama.cpp`, downloaded GGUF models, and opt-in API providers, plus built-in Hugging Face search, RAM estimation, and SHA-256 verified downloads.
- **Session-safe Telegram access**: Connects strictly through an isolated `@BotFather` bot token over HTTPS Bot API with 8-character single-use `/pair` codes, rate limiting, and per-action rules (`Allow`, `Ask`, `Never`). Personal MTProto sessions are never touched.
- **Isolated execution and encrypted secrets**: Runs shell commands via Bubblewrap (`bwrap`), Podman, or Docker with network access disabled by default, injects API keys at the localhost proxy from an Argon2 + XChaCha20-Poly1305 encrypted vault, and scrubs secret strings from outputs and logs.
- **Offline voice dictation**: Lazy microphone capture (`libpulse-simple` on Linux, `winmm` on Windows) paired with local `whisper.cpp` models and the live `DotScope` waveform strip.

## Quick Start

### Install from Releases (Linux & Windows)

- **Windows**: Download `dictator-desktop-v*-windows-x64-setup.exe` (installer with Start Menu, Desktop shortcut, PATH integration, and uninstaller) or the portable `windows-x86_64.zip` from [GitHub Releases](https://github.com/Arean-Max/Dictator-Desktop/releases). Verify checksums with `SHA256SUMS.txt`.
- **Debian / Ubuntu**: Download `dictator-desktop_*_amd64.deb` and run `sudo apt install ./dictator-desktop_*_amd64.deb`.
- **Fedora / Arch / Other Linux**: Download `dictator-desktop-v*-linux-x86_64.tar.gz`, extract it, and run `./install.sh` (installs user-level binaries, `.desktop` launcher, and icon into `~/.local`).

### Prerequisites (when building from source)

- Rust stable toolchain (`1.85+`, edition `2024`)
- Optional runtimes depending on what you enable:
  - Local LLMs: `ollama`, LM Studio, or `llama-server`
  - Sandbox isolation on Linux: `bwrap` (`bubblewrap`), `podman`, or `docker`
  - Offline voice transcription: `whisper-cli`

### Build and Run

```bash
git clone https://github.com/Arean-Max/Dictator-Desktop.git
cd Dictator-Desktop

cargo test --workspace
cargo build --release --workspace
```

Launch the desktop interface:

```bash
./target/release/dictator-desktop
```

Run headless background proxy + IPC daemon mode:

```bash
./target/release/dictator-desktop --daemon
```

Inspect runtime health from the CLI:

```bash
./target/release/dictator doctor
./target/release/dictator hf search qwen3
```

## Security & FAQ

**Can connecting Telegram risk my main account session?**
No. Dictator Desktop never logs into MTProto as a user client. It only polls a bot created with `@BotFather`, ignores groups, bots, edits, and forwards, and locks control to the paired owner ID.

**Where are secrets stored?**
Credentials are stored in `vault.enc` (`0600` permissions on Unix) encrypted with Argon2 + XChaCha20-Poly1305 and never written to config files or passed into model sandboxes.

**Does the sandbox allow internet access by default?**
No. Network access is disabled by default (`--unshare-net` on Bubblewrap, `--network none` on containers) and can be toggled from **Computer** or **Privacy & Security**.

## License

MIT - see [LICENSE](LICENSE).

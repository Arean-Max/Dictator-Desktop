<p align="center">
  <a href="https://github.com/Arean-Max/Dictator-Desktop">
    <picture>
      <source srcset="docs/logo-dark.png" media="(prefers-color-scheme: dark)">
      <source srcset="docs/logo-light.png" media="(prefers-color-scheme: light)">
      <img src="docs/logo.png" alt="Dictator Desktop logo" width="460">
    </picture>
  </a>
</p>

<p align="center">Lightweight, zero-telemetry Rust fork of Telegram Dictator for Linux and Windows.</p>
<p align="center">
  <a href="https://github.com/Arean-Max/Dictator-Desktop/releases"><img alt="Releases" src="https://img.shields.io/github/v/release/Arean-Max/Dictator-Desktop?style=flat-square&color=emerald" /></a>
  <a href="https://github.com/Arean-Max/Dictator-Desktop/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Arean-Max/Dictator-Desktop/ci.yml?style=flat-square&label=CI" /></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/License-MIT-blue?style=flat-square" /></a>
  <a href="https://github.com/Arean-Max/Dictator-Desktop/releases"><img alt="Platform" src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20(x64)-informational?style=flat-square" /></a>
  <a href="Cargo.toml"><img alt="Rust" src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust" /></a>
  <a href="https://github.com/TelegramMessenger/Dictator"><img alt="Fork of" src="https://img.shields.io/badge/Fork-TelegramMessenger%2FDictator-blue?style=flat-square&logo=github" /></a>
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.ru.md">Русский</a>
</p>

[![Dictator Desktop Preview](docs/screenshots/preview.png)](https://github.com/Arean-Max/Dictator-Desktop/releases)

---

### Why I built this

The upstream [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) only targets macOS 14+ using SwiftUI, Apple Virtualization, AVFoundation, and macOS Keychain. Bringing it to Linux and Windows via Electron wrappers or fragile Python services meant heavy RAM usage and brittle dependencies.

Dictator Desktop rewrites the entire stack natively in Rust (`eframe` + `glow`, `tokio`, bundled `rusqlite`):

- **Minimal memory, zero bloat**: Native binary under 8 MB without Chromium/WebView runtimes, Java daemons, or background telemetry beacons. Includes automatic software-GL fallback on Linux when GPU VRAM is constrained.
- **Zero telemetry by design**: No analytics SDKs or crash uploaders. Activity stays strictly local in SQLite and a redacted 256-line journal.
- **Local AI & Hugging Face Hub**: Switch cleanly between Hugging Face GGUF models, `llama-server`, Ollama, LM Studio, or opt-in cloud APIs (OpenAI, Anthropic, Gemini, OpenRouter, custom endpoints) routed through a localhost redacting proxy.
- **Session-safe Telegram bridge**: Connects exclusively via a `@BotFather` bot token using 8-character single-use `/pair` codes and per-tool approval rules (`Allow`, `Ask`, `Never`). Your personal MTProto account session is never touched.
- **Sandboxed execution & encrypted vault**: Shell actions run inside Bubblewrap (`bwrap`), Podman, or Docker with network disabled by default (`--unshare-net` / `--network none`), while API keys live inside `vault.enc` encrypted with Argon2 + XChaCha20-Poly1305.
- **Offline voice dictation**: Built-in 16 kHz microphone capture (`libpulse-simple` on Linux, Win32 `waveIn` on Windows), live 13-column `DotScope` visualizer, synthesized cues, and one-click `whisper.cpp` downloads.

> [!TIP]
> **Built-in Productivity Features Worth Trying First:**
> - **Actionable Feature Search**: Type `openai`, `claude`, `ollama`, `theme`, `whisper`, or `telegram` into the top-left **Search** bar to jump directly to live connect/toggle controls right in the results.
> - **Updates & One-Click Runtimes**: Open the **Updates** tab to download prebuilt `whisper-cli` and `llama-server` binaries directly from upstream releases without compiling C++.
> - **Tray & Headless Daemon**: Close the window with **Keep in background tray** enabled (or pass `--daemon`) to keep the Telegram bridge and local proxy running silently.

---

### How to Download & Run (Beginner's Guide)

If you are new to GitHub, installing takes under a minute:

1. Click on [**Releases**](https://github.com/Arean-Max/Dictator-Desktop/releases) on the right side of this page.
2. Pick the build for your operating system:
   - **Windows**: Download **`dictator-desktop-v*-windows-x64-setup.exe`** (full installer with Start Menu, Desktop shortcut, user `PATH`, and uninstaller) or extract **`dictator-desktop-v*-windows-x86_64.zip`** for a portable install (`dictator-desktop.exe` + `dictator.exe`).
   - **Debian / Ubuntu**: Download **`dictator-desktop_*_amd64.deb`** and run:
     ```bash
     sudo apt install ./dictator-desktop_*_amd64.deb
     ```
   - **Fedora / Arch / Other Linux**: Download **`dictator-desktop-v*-linux-x86_64.tar.gz`**, extract it, and run `./install.sh` to install `dictator-desktop`, `dictator`, desktop entry, and icon into `~/.local`.
   - Checksums for every artifact are published in `SHA256SUMS.txt`.
3. **If Windows shows a blue SmartScreen popup ("Windows protected your PC")**:
   - Do not worry. Windows shows this warning for independent open-source executables without an annual corporate EV certificate.
   - Click **"More info"** -> **"Run anyway"**.
   - Every release binary is compiled directly on GitHub Actions from this public source code with zero telemetry and zero closed binaries.

---

### Quick Start: 3 Simple Steps

1. Launch **Dictator Desktop** (`dictator-desktop.exe` on Windows or `dictator-desktop` on Linux).
2. Open **Model** (or type a provider name in **Search**) to select a local Hugging Face GGUF / Ollama / LM Studio runtime, or add an API key inside **Secrets**.
3. Click **Start** in the top card (or trigger **Dictation** with your hotkey for offline speech-to-text, or pair a `@BotFather` bot in **Telegram**).

---

### FAQ

#### Can connecting Telegram risk my main account or leak chats?
**No.** Dictator Desktop never logs into MTProto as a user client and never reads your personal session files. It only polls a bot you create with `@BotFather` over the official HTTPS Bot API, ignores groups, bots, forwards, and edits, and locks all commands to the single owner ID verified via `/pair`.

#### Where are API keys and tokens stored?
All credentials are encrypted locally inside `vault.enc` (`0600` permissions on Unix) using Argon2 + XChaCha20-Poly1305. Keys are never written in plain text to `config.json`, never passed into sandboxed child processes, and automatically redacted from proxy responses and activity logs.

#### Does the sandbox allow internet access or unrestricted shell commands?
Network access inside the sandbox is **disabled by default** (`--unshare-net` on Bubblewrap, `--network none` on Podman/Docker) and can be toggled on the **Computer** or platform permissions page. Mutating file, terminal, browser, or tool calls also respect your per-action policy (`Allow`, `Ask`, `Never`) with interactive confirmation prompts.

#### Does voice dictation work completely offline?
Yes. Audio capture runs natively via PulseAudio (`libpulse-simple`) on Linux and WinMM double-buffered `waveIn` on Windows, and speech transcription uses local `whisper-cli` + `ggml-*.bin` models stored in your local models directory without sending audio to cloud servers.

---

### Build from source (for developers)

**Prerequisites**: Rust stable toolchain (`1.85+`, edition `2024`). Optional runtime tools: `ollama` / `llama-server`, `whisper-cli`, and on Linux `bwrap` (`bubblewrap`), `podman`, or `docker`.

```bash
git clone https://github.com/Arean-Max/Dictator-Desktop.git
cd Dictator-Desktop

cargo test --workspace
cargo build --release --workspace
```

Run the desktop app, headless daemon, or inspect runtime diagnostics:

```bash
./target/release/dictator-desktop           # GUI + tray + daemon
./target/release/dictator-desktop --daemon  # Headless proxy + IPC daemon
./target/release/dictator doctor            # Inspect sandbox, RAM, and runtime state
./target/release/dictator hf search qwen3   # Search GGUF models from CLI
```

Package installers locally:

```bash
bash packaging/linux/build-linux.sh                # Creates .tar.gz and .deb in dist/
pwsh -File packaging/windows/build-windows.ps1     # Creates .zip and NSIS -setup.exe in dist/
```

---

### Contributors

- [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) - Original macOS design and upstream project concept
- [Arean-Max](https://github.com/Arean-Max) - Cross-platform Rust implementation, UI, and maintenance

---

### License

[MIT](LICENSE) - free to use, modify, and share.

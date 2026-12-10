# Changelog

## v0.2.0 - 2026-12-10

### Upstream Sync (TelegramMessenger/Dictator Dec 4 - Dec 9)
- **Custom OpenAI & Responses API Endpoints**: Added `Custom Endpoint` provider with configurable name, base URL, API mode (`Auto`, `Chat Completions`, `Responses`), per-endpoint `Send reasoning effort` toggle, global `Reasoning effort` (`Auto` / `Low` / `Medium` / `High`), auto-detected or manual context window sizing (`200,000` unknown default), `strict: false` tool schemas with `additionalProperties: true`, and session `prompt_cache_key`.
- **Vault Secret Encoding Redaction**: Extended `SecretVault` redaction to strip Hex, padded/unpadded/shifted/URL-safe Base64, full URL percent-encoded, and mixed partial percent-encoded secret forms across proxy requests, responses, and journals.
- **MCP Environment & Command Hardening**: Added quoted shell command parsing and blocked dangerous reserved environment overrides (`LD_PRELOAD`, `DYLD_*`, `SSL_CERT_FILE`, proxy/toolchain/provider base URLs) plus inline env & secret disclosures.
- **Telegram Bot & Permissions Upgrades**: Added `Saved Messages` policy control, inline `Always allow` buttons (automatically suppressed in Lockdown Mode or tainted sessions), `telegram.json` tamper seal verification with diff preview & one-click restore, per-group/forum-topic isolated histories, `/stop` turn cancellation across DM and groups, confirmation timeout handling without false refusal, and unique random temp audio naming.
- **Memory & Agent Hygiene**: Added Gregorian `YYYY-MM-DD` date formatting, explicit saved-note framing for recalled memories, history marker sanitization (`<folded-history>`, `expand_history`), transient outage filtering, bounded context compaction, HTTP `Range` resumable model downloads, and updated Feature Search controls.

## v0.1.0 - 2026-12-07

### Features
- Monochrome cross-platform desktop UI (`Dictator Desktop`) and CLI (`dictator`) for Linux and Windows.
- Offline voice dictation with 16kHz audio capture (`libpulse-simple` on Linux, `winmm.dll` double-buffered `waveIn` on Windows), DotScope 13-column visualizer, synthesized audio cues (`DictationTone`), hold/toggle hotkeys with `Esc` cancel, microphone selector, and auto-activation of downloaded Whisper models.
- Zero-telemetry encrypted credential vault (`Argon2id` + `XChaCha20-Poly1305`) paired with a localhost LLM proxy enforcing token allowlists, daily quota caps, Anthropic <-> OpenAI tool translation, and response/journal secret redaction.
- Autonomous 16-tool agent harness (file read/write/edit/search, sandboxed terminal, SQLite memory & persistent tasks, SSRF-guarded web search/fetch, stdio MCP client) with interactive user confirmation before mutating actions.
- Remote Telegram Bot integration with constant-time `/pair` owner binding, voice note transcription, file attachments, and inline approval callbacks.
- Actionable Feature Search (`Search` bar queries providers like `OpenAI`, `Claude`, `Ollama`, theme, language, dictation, and plugin toggles with live controls) and non-selectable static UI labels.
- Automated design/UI, functional/E2E, and CLI accuracy suites (29 tests verified on `ubuntu-latest` and `windows-latest`), plus Linux (`.deb`, `.tar.gz`) and Windows (`-setup.exe`, `.zip`) release packaging.

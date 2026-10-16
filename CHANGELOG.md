# Changelog

## v0.1.0 - 2026-12-07

### Features
- Monochrome cross-platform desktop UI (`Dictator Desktop`) and CLI (`dictator`) for Linux and Windows.
- Offline voice dictation with 16kHz audio capture (`libpulse-simple` on Linux, `winmm.dll` double-buffered `waveIn` on Windows), DotScope 13-column visualizer, synthesized audio cues (`DictationTone`), hold/toggle hotkeys with `Esc` cancel, microphone selector, and auto-activation of downloaded Whisper models.
- Zero-telemetry encrypted credential vault (`Argon2id` + `XChaCha20-Poly1305`) paired with a localhost LLM proxy enforcing token allowlists, daily quota caps, Anthropic <-> OpenAI tool translation, and response/journal secret redaction.
- Autonomous 16-tool agent harness (file read/write/edit/search, sandboxed terminal, SQLite memory & persistent tasks, SSRF-guarded web search/fetch, stdio MCP client) with interactive user confirmation before mutating actions.
- Remote Telegram Bot integration with constant-time `/pair` owner binding, voice note transcription, file attachments, and inline approval callbacks.
- Actionable Feature Search (`Search` bar queries providers like `OpenAI`, `Claude`, `Ollama`, theme, language, dictation, and plugin toggles with live controls) and non-selectable static UI labels.
- Automated design/UI, functional/E2E, and CLI accuracy suites (29 tests verified on `ubuntu-latest` and `windows-latest`), plus Linux (`.deb`, `.tar.gz`) and Windows (`-setup.exe`, `.zip`) release packaging.

# Changelog

## v0.2.2 - 2026-12-17

### Upstream Sync (TelegramMessenger/Dictator Dec 10 - Dec 17)
- **AI/ML API Provider & Key Removal Guard**: Added built-in `aimlapi` provider (`https://api.aimlapi.com/v1`, `openai/chat-completions` chat model filtering, 1-token chat API key verification against public `/models`, and hosted `https://mcp.aimlapi.com/mcp` online app with custom triangle vector icon). Added active-provider key removal guards and Vault failure reporting across Model Account controls.
- **SSE MCP Transport & Resumable Runtime Downloads**: Added streaming `text/event-stream` (`data:` JSON-RPC) frame parsing for HTTP/HTTPS MCP servers returning early on matching response IDs without hanging. Upgraded `llama-server` / `whisper-cli` GitHub asset downloads with `Range` byte resume, backoff retries, stall timeouts, HTTP 404 clarity, and pinned release fallbacks.
- **Dictation Vocabulary, Recent History & Whisper Controls**: Added `Custom Vocabulary` (`vocabulary.json` with `0600` permissions, whole-word sentence-capitalized replacement, chain/overlap/nested/conflict checks, AI cleanup glossary prompts, and Whisper hints), in-memory `Recent Dictations` history (`Off / 1 / 5 / 10` limit and `Copy Last Dictation`), curated Whisper model selector (`Tiny`, `Base`, `Small`, `Medium`, `Turbo`, `Large`), auto-detect language shortlist with `"auto"` normalization, pre-encoding `24 MiB` WAV limit check, and Tap-mode cancel hotkey conflict protection.
- **Telegram Bot, Memory Search & Unicode Query Fixes**: Ignored Telegram service events (`forum_topic_created`, `pinned_message`, `new_chat_title`) cleanly, handled callback queries without `.message`, omitted empty text placeholders on file-only replies, collapsed consecutive polling errors with monotonic `offset`, added whole-token SQLite memory search (`search_memories`), and unified Unicode whitespace tokenization across Feature Search.

## v0.2.1 - 2026-12-10

### Full Cross-Platform Upstream Parity (Speko, Phone Calls, Remote SSH & Guardrails)
- **Speko Online App & Phone Calls (`Bland AI` & `SpekoProvider`)**: Added Speko (`https://dictator.speko.ai/mcp`) to Connected Apps with custom pixel S icon and bilingual descriptions, plus `Phone Calls` service configuration on Plugins supporting provider selection (`Bland AI` / `Speko`), per-provider encrypted Vault API keys (`PHONE_BLAND_API_KEY` / `PHONE_SPEKO_API_KEY`), caller numbers, live balance/key checks, `phone_call` agent tool, and call provider ledger tracking.
- **Remote Hermes Host over SSH**: Added `AgentBackend::Remote` (`Local` / `Remote SSH`), OpenSSH config parser supporting recursive `Include` directives and alias discovery, hardened non-interactive `ssh_tunnel_argv` (`BatchMode=yes`, `ForwardAgent=no`, `ForwardX11=no`, `PermitLocalCommand=no`, without trusting unknown host keys automatically), `dictator remote-credentials --script` + `dictator config set`, and strict pre-body bearer auth + route allowlisting (`/llm/v1/chat/completions`, `/llm/v1/models`) in `dictator-proxy`.
- **Approval Queue, Update Host Window & Local Tool `Never` Rules**: Replaced single pending confirmation with a FIFO `PendingChatConfirm` queue (`1 / N` badge) so unanswered cards never hide subsequent requests, added `UpdateNetworkWindow` package-host allowance and out-of-band warnings during engine installs, added explicit `Never` option on confirmation prompts + `Plugins` tool rule controls with automatic migration of prior tool refusals and clear agent explanations.
- **Deep Memory Progress, Account Switching & Backup Rotation**: Added `DeepMemoryInstallState` progress and retry (`Try Again`) UI on `Memory`, `Reset Account` OAuth registration/workspace cleanup for switching ChatGPT accounts, 3-slot backup rotation (`-2`, `-3`) preserving earliest copies, inline attachment failure diagnostics, and sandbox workspace `opencode.json` directory permissions.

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

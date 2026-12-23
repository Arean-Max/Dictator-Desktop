use dictator_core::{AgentBackend, PhoneCallProviderId, ReasoningEffort, ThemeMode, UiLanguage};
use dictator_guard::ActionRule;
use eframe::egui::Ui;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, ModalState, ModelTargetSlot};
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, card, caption, choice_tabs, inset_divider, mono_switch, page_header, pill_button,
    primary_pill_button, setting_row,
};

#[derive(Clone)]
enum FeatureKind {
    ConnectProvider(&'static str),
    OpenSecret(&'static str),
    OpenModelPicker(ModelTargetSlot),
    OpenHuggingFace,
    UnloadRam,
    ToggleAutoSpeed,
    ToggleInternet,
    ToggleAutoApprove,
    ReasoningEffortSelector,
    ToggleCustomSendsEffort,
    SavedMessagesRuleSelector,
    PhoneProviderSelector,
    ConnectSpeko,
    ToggleRemoteBackend,
    InstallDeepMemory,
    ResetChatGptAccount,
    ToggleDictationLive,
    ToggleDictateAnywhere,
    CycleHotkey,
    ToggleDictationMode,
    ToggleDictationSounds,
    ToggleDictationCleanup,
    ToggleCopyOnly,
    CopyLastDictation,
    SetDictationHistoryLimit,
    OpenVocabulary,
    ThemeSelector,
    LanguageSelector,
    ToggleAgentRunning,
    ToggleKeepAwake,
    ToggleTrayOnClose,
    ToggleLaunchAtLogin,
    ToggleLockdown,
    ResetMemoryModal,
    CheckUpdates,
    AboutModal,
    OpenSection(Section),
}

struct FeatureSpec {
    icon: IconKind,
    title_ru: &'static str,
    title_en: &'static str,
    sub_ru: &'static str,
    sub_en: &'static str,
    keywords: &'static str,
    kind: FeatureKind,
}

const FEATURES: &[FeatureSpec] = &[
    FeatureSpec {
        icon: IconKind::OpenAi,
        title_ru: "Подключить OpenAI",
        title_en: "Connect OpenAI",
        sub_ru: "Переключает провайдер ИИ на OpenAI (api.openai.com)",
        sub_en: "Switches AI runtime provider to OpenAI (api.openai.com)",
        keywords: "openai gpt gpt-4 gpt4 chatgpt o1 o3 api провайдер ии модель",
        kind: FeatureKind::ConnectProvider("openai"),
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "API-ключ OpenAI (OPENAI_API_KEY)",
        title_en: "OpenAI API Key (OPENAI_API_KEY)",
        sub_ru: "Перейти в Секреты для сохранения ключа OpenAI",
        sub_en: "Open Secrets vault with OPENAI_API_KEY prefilled",
        keywords: "openai api key secret vault ключ секрет token",
        kind: FeatureKind::OpenSecret("OPENAI_API_KEY"),
    },
    FeatureSpec {
        icon: IconKind::Claude,
        title_ru: "Подключить Claude (Anthropic)",
        title_en: "Connect Claude (Anthropic)",
        sub_ru: "Переключает провайдер ИИ на Anthropic Claude",
        sub_en: "Switches AI runtime provider to Anthropic Claude",
        keywords: "claude anthropic sonnet opus haiku api провайдер ии модель",
        kind: FeatureKind::ConnectProvider("anthropic"),
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "API-ключ Anthropic (ANTHROPIC_API_KEY)",
        title_en: "Anthropic API Key (ANTHROPIC_API_KEY)",
        sub_ru: "Перейти в Секреты для сохранения ключа Claude",
        sub_en: "Open Secrets vault with ANTHROPIC_API_KEY prefilled",
        keywords: "anthropic claude api key secret vault ключ секрет",
        kind: FeatureKind::OpenSecret("ANTHROPIC_API_KEY"),
    },
    FeatureSpec {
        icon: IconKind::Ollama,
        title_ru: "Подключить Ollama (локально)",
        title_en: "Connect Ollama (Local)",
        sub_ru: "Локальный рантайм без отправки данных в облако",
        sub_en: "Local runtime on 127.0.0.1:11434 with zero cloud upload",
        keywords: "ollama qwen llama mistral local локальн модель",
        kind: FeatureKind::ConnectProvider("ollama"),
    },
    FeatureSpec {
        icon: IconKind::HuggingFace,
        title_ru: "Подключить Hugging Face (GGUF)",
        title_en: "Connect Hugging Face (Local GGUF)",
        sub_ru: "Локальный запуск и загрузка GGUF моделей",
        sub_en: "Pull and run offline quantized GGUF models locally",
        keywords: "huggingface hf gguf download скачать модель",
        kind: FeatureKind::ConnectProvider("hf-local"),
    },
    FeatureSpec {
        icon: IconKind::Ollama,
        title_ru: "Подключить LM Studio",
        title_en: "Connect LM Studio",
        sub_ru: "Локальный OpenAI-совместимый сервер на порту 1234",
        sub_en: "Local OpenAI-compatible runtime on port 1234",
        keywords: "lmstudio lm studio 1234 локальн модель",
        kind: FeatureKind::ConnectProvider("lmstudio"),
    },
    FeatureSpec {
        icon: IconKind::Ollama,
        title_ru: "Подключить llama.cpp Server",
        title_en: "Connect llama.cpp Server",
        sub_ru: "Локальный llama-server на 127.0.0.1:8080",
        sub_en: "Local llama-server runtime on 127.0.0.1:8080",
        keywords: "llamacpp llama.cpp server 8080 локальн",
        kind: FeatureKind::ConnectProvider("llamacpp"),
    },
    FeatureSpec {
        icon: IconKind::KeyChip,
        title_ru: "Подключить OpenRouter",
        title_en: "Connect OpenRouter",
        sub_ru: "Единый шлюз к множеству облачных моделей",
        sub_en: "Switch AI provider to OpenRouter gateway",
        keywords: "openrouter api key провайдер шлюз",
        kind: FeatureKind::ConnectProvider("openrouter"),
    },
    FeatureSpec {
        icon: IconKind::KeyChip,
        title_ru: "Подключить Grok (xAI)",
        title_en: "Connect Grok (xAI)",
        sub_ru: "Переключает провайдер ИИ на xAI Grok",
        sub_en: "Switch AI provider to xAI Grok",
        keywords: "xai grok api провайдер",
        kind: FeatureKind::ConnectProvider("xai"),
    },
    FeatureSpec {
        icon: IconKind::KeyChip,
        title_ru: "Подключить Custom OpenAI / Responses",
        title_en: "Connect Custom OpenAI / Responses",
        sub_ru: "Свой endpoint (vLLM, LiteLLM, DeepSeek), API-режим и окно контекста",
        sub_en: "Custom OpenAI-compatible URL, Responses API mode, and context window",
        keywords: "custom endpoint vllm litellm deepseek responses openai api url контекст",
        kind: FeatureKind::ConnectProvider("custom"),
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "API-ключ Custom Endpoint (CUSTOM_API_KEY)",
        title_en: "Custom Endpoint Key (CUSTOM_API_KEY)",
        sub_ru: "Перейти в Секреты для сохранения ключа своего сервера ИИ",
        sub_en: "Open Secrets vault with CUSTOM_API_KEY prefilled",
        keywords: "custom api key secret vault ключ секрет",
        kind: FeatureKind::OpenSecret("CUSTOM_API_KEY"),
    },
    FeatureSpec {
        icon: IconKind::Sparkle,
        title_ru: "Выбрать модель ИИ",
        title_en: "Choose AI Model",
        sub_ru: "Открыть список доступных локальных и облачных моделей",
        sub_en: "Open model picker for local and cloud models",
        keywords: "model picker choose openai claude ollama модель выбор список",
        kind: FeatureKind::OpenModelPicker(ModelTargetSlot::Main),
    },
    FeatureSpec {
        icon: IconKind::Bolt,
        title_ru: "Выбрать быструю модель",
        title_en: "Choose Fast Model",
        sub_ru: "Лёгкая модель для быстрых операций и очистки диктовки",
        sub_en: "Lightweight model for quick cleanup and fast lane tasks",
        keywords: "fast model cleanup speed быстрая модель",
        kind: FeatureKind::OpenModelPicker(ModelTargetSlot::Fast),
    },
    FeatureSpec {
        icon: IconKind::HuggingFace,
        title_ru: "Поиск GGUF в Hugging Face Hub",
        title_en: "Browse Hugging Face Hub",
        sub_ru: "Открыть каталог и загрузчик квантованных моделей",
        sub_en: "Open GGUF model catalog and downloader",
        keywords: "hf huggingface download catalog скачать gguf",
        kind: FeatureKind::OpenHuggingFace,
    },
    FeatureSpec {
        icon: IconKind::Model,
        title_ru: "Выгрузить модель из ОЗУ",
        title_en: "Unload Idle Model RAM",
        sub_ru: "Останавливает локальный llama-server и освобождает память",
        sub_en: "Stops local llama-server to reclaim memory",
        keywords: "unload ram memory озу выгрузить память",
        kind: FeatureKind::UnloadRam,
    },
    FeatureSpec {
        icon: IconKind::Bolt,
        title_ru: "Автоматическая скорость ИИ",
        title_en: "Automatic Speed Routing",
        sub_ru: "Агент сам выбирает между быстрой и основной моделью",
        sub_en: "Automatically routes simple turns to fast model",
        keywords: "speed auto fast routing скорость маршрут",
        kind: FeatureKind::ToggleAutoSpeed,
    },
    FeatureSpec {
        icon: IconKind::Search,
        title_ru: "Доступ в интернет для агента",
        title_en: "Internet Access",
        sub_ru: "Разрешает web_search и fetch_url с защитой от SSRF",
        sub_en: "Allows SSRF-checked web search and page fetching",
        keywords: "internet web online offline network поиск сеть интернет",
        kind: FeatureKind::ToggleInternet,
    },
    FeatureSpec {
        icon: IconKind::Terminal,
        title_ru: "Выполнять команды без спроса",
        title_en: "Run Commands Without Asking",
        sub_ru: "Автоподтверждение записи файлов и команд в песочнице",
        sub_en: "Auto-approve sandbox edits and shell actions",
        keywords: "auto approve terminal commands без подтверждения команды",
        kind: FeatureKind::ToggleAutoApprove,
    },
    FeatureSpec {
        icon: IconKind::Sparkle,
        title_ru: "Глубина размышлений модели",
        title_en: "Model Reasoning Effort",
        sub_ru: "Переключает reasoning_effort (Auto / Low / Medium / High)",
        sub_en: "Controls reasoning_effort across OpenAI, xAI, OpenRouter, and custom APIs",
        keywords: "reasoning effort thinking low medium high размышления глубина",
        kind: FeatureKind::ReasoningEffortSelector,
    },
    FeatureSpec {
        icon: IconKind::Bolt,
        title_ru: "Передавать reasoning_effort на свой URL",
        title_en: "Send Reasoning Effort to Custom URL",
        sub_ru: "Отправлять параметр глубины размышлений на custom OpenAI-сервер",
        sub_en: "Toggle forwarding reasoning_effort to your custom endpoint",
        keywords: "custom effort reasoning endpoint передавать",
        kind: FeatureKind::ToggleCustomSendsEffort,
    },
    FeatureSpec {
        icon: IconKind::Telegram,
        title_ru: "Доступ к Избранному (Saved Messages)",
        title_en: "Saved Messages Read Rule",
        sub_ru: "Разрешать, спрашивать или запрещать чтение Избранного в Telegram",
        sub_en: "Configure Allow / Ask / Never for reading Saved Messages in Telegram",
        keywords: "saved messages избранное telegram permission rule",
        kind: FeatureKind::SavedMessagesRuleSelector,
    },
    FeatureSpec {
        icon: IconKind::Phone,
        title_ru: "Провайдер звонков (Bland AI / Speko)",
        title_en: "Phone Calls Provider (Bland AI / Speko)",
        sub_ru: "Выбирает сервис для исходящих звонков на вкладке Плагины",
        sub_en: "Choose active voice call backend in Plugins",
        keywords: "phone call bland speko звонки телефон провайдер",
        kind: FeatureKind::PhoneProviderSelector,
    },
    FeatureSpec {
        icon: IconKind::Speko,
        title_ru: "Подключить Speko MCP",
        title_en: "Connect Speko MCP",
        sub_ru: "Подключает https://dictator.speko.ai/mcp для озвучки, звонков и секретаря",
        sub_en: "Pre-fills Speko online MCP endpoint in Plugins",
        keywords: "speko mcp voice calls narration звонки озвучка",
        kind: FeatureKind::ConnectSpeko,
    },
    FeatureSpec {
        icon: IconKind::Terminal,
        title_ru: "Удалённый агент по SSH (Remote Hermes)",
        title_en: "Remote Hermes Backend (SSH)",
        sub_ru: "Переключает выполнение между локальной песочницей и SSH-хостом",
        sub_en: "Toggle Local Sandbox vs Remote SSH tunnel execution",
        keywords: "remote ssh hermes tunnel backend удаленный",
        kind: FeatureKind::ToggleRemoteBackend,
    },
    FeatureSpec {
        icon: IconKind::Memory,
        title_ru: "Установить Deep Memory",
        title_en: "Install / Re-verify Deep Memory",
        sub_ru: "Запускает инициализацию локального индекса памяти SQLite",
        sub_en: "Initialize or verify embedded SQLite Deep Memory index",
        keywords: "deep memory sqlite install index память",
        kind: FeatureKind::InstallDeepMemory,
    },
    FeatureSpec {
        icon: IconKind::OpenAi,
        title_ru: "Сбросить сессию аккаунта ChatGPT",
        title_en: "Reset ChatGPT Account Registration",
        sub_ru: "Очищает registration/host_id для входа в другой аккаунт или workspace",
        sub_en: "Clear saved ChatGPT client/workspace linkage before switching accounts",
        keywords: "chatgpt oauth switch account workspace reset смена аккаунта",
        kind: FeatureKind::ResetChatGptAccount,
    },
    FeatureSpec {
        icon: IconKind::Dictation,
        title_ru: "Запустить или остановить диктовку",
        title_en: "Start / Stop Dictation",
        sub_ru: "Мгновенная запись голоса с микрофона и распознавание",
        sub_en: "Start or finish voice capture immediately",
        keywords: "dictate dictation voice record речь голос микрофон диктовка",
        kind: FeatureKind::ToggleDictationLive,
    },
    FeatureSpec {
        icon: IconKind::Dictation,
        title_ru: "Диктовка везде по клавише",
        title_en: "Dictate Anywhere",
        sub_ru: "Глобальный перехват клавиши диктовки во всех окнах",
        sub_en: "Global hotkey listener across all desktop apps",
        keywords: "dictate anywhere global hotkey везде диктовка",
        kind: FeatureKind::ToggleDictateAnywhere,
    },
    FeatureSpec {
        icon: IconKind::Keyboard,
        title_ru: "Горячая клавиша диктовки",
        title_en: "Dictation Shortcut",
        sub_ru: "Быстрый выбор клавиши запуска (Alt / Ctrl+Space / F8 / Super)",
        sub_en: "Switch trigger shortcut directly",
        keywords: "shortcut hotkey alt ctrl space f8 super сочетание клавиша",
        kind: FeatureKind::CycleHotkey,
    },
    FeatureSpec {
        icon: IconKind::Bolt,
        title_ru: "Режим нажатия (Hold / Toggle)",
        title_en: "Shortcut Mode (Hold / Toggle)",
        sub_ru: "Удержание или переключение кнопкой с отменой по Esc",
        sub_en: "Switch between hold-to-talk and toggle-with-Esc mode",
        keywords: "hold toggle esc mode режим клавиша отмена",
        kind: FeatureKind::ToggleDictationMode,
    },
    FeatureSpec {
        icon: IconKind::Dictation,
        title_ru: "Звуки диктовки",
        title_en: "Dictation Sounds",
        sub_ru: "Включить сигналы старта/вставки и проиграть тест",
        sub_en: "Enable start/stop chimes and test audio cue",
        keywords: "sound audio tone beep chime звук сигнал аудио",
        kind: FeatureKind::ToggleDictationSounds,
    },
    FeatureSpec {
        icon: IconKind::Wand,
        title_ru: "Обработка диктовки через ИИ",
        title_en: "Clean Up Dictation With AI",
        sub_ru: "Исправляет пунктуацию и опечатки после Whisper",
        sub_en: "Post-process Whisper transcript via active AI model",
        keywords: "cleanup punctuation whisper ai пунктуация обработка текст",
        kind: FeatureKind::ToggleDictationCleanup,
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "Только копировать (не вставлять)",
        title_en: "Copy Instead of Pasting",
        sub_ru: "Класть текст в буфер без имитации Ctrl+V",
        sub_en: "Write dictation output to clipboard without keystroke paste",
        keywords: "clipboard copy paste буфер копировать вставка",
        kind: FeatureKind::ToggleCopyOnly,
    },
    FeatureSpec {
        icon: IconKind::Theme,
        title_ru: "Тема оформления",
        title_en: "Appearance Theme",
        sub_ru: "Мгновенное переключение Светлой, Тёмной и Авто темы",
        sub_en: "Switch between Light, Dark, and System monochrome themes",
        keywords: "theme light dark auto тема светлая темная тёмная авто дизайн",
        kind: FeatureKind::ThemeSelector,
    },
    FeatureSpec {
        icon: IconKind::Sparkle,
        title_ru: "Язык интерфейса",
        title_en: "Interface Language",
        sub_ru: "Переключение между русским (RU) и английским (EN)",
        sub_en: "Switch interface language between RU and EN",
        keywords: "language locale ru en русский английский язык",
        kind: FeatureKind::LanguageSelector,
    },
    FeatureSpec {
        icon: IconKind::Power,
        title_ru: "Состояние агента (Старт / Стоп)",
        title_en: "Agent Power (Start / Stop)",
        sub_ru: "Запустить или остановить фонового агента и прокси",
        sub_en: "Toggle active agent runtime and local proxy",
        keywords: "agent start stop running статус агент запустить остановить",
        kind: FeatureKind::ToggleAgentRunning,
    },
    FeatureSpec {
        icon: IconKind::Sun,
        title_ru: "Не давать ПК засыпать",
        title_en: "Keep Computer Awake",
        sub_ru: "Блокирует сон ОС во время активной работы агента",
        sub_en: "Inhibit idle sleep while the agent is active",
        keywords: "awake sleep idle экран сон засыпать",
        kind: FeatureKind::ToggleKeepAwake,
    },
    FeatureSpec {
        icon: IconKind::Tray,
        title_ru: "Работать в фоне при закрытии",
        title_en: "Keep in Background Tray",
        sub_ru: "Закрытие окна скрывает приложение в трей вместо выхода",
        sub_en: "Hide to background tray when closing window",
        keywords: "tray background close window трей фон закрытие",
        kind: FeatureKind::ToggleTrayOnClose,
    },
    FeatureSpec {
        icon: IconKind::Power,
        title_ru: "Запускать при входе в систему",
        title_en: "Open at Login",
        sub_ru: "Создать запись автозапуска при старте ОС",
        sub_en: "Launch Dictator daemon automatically on OS login",
        keywords: "autostart login startup boot автозапуск старт",
        kind: FeatureKind::ToggleLaunchAtLogin,
    },
    FeatureSpec {
        icon: IconKind::Privacy,
        title_ru: "Режим Lockdown (жёсткая изоляция)",
        title_en: "Privacy Lockdown Mode",
        sub_ru: "Блокирует авто-подтверждения и внешний вывод",
        sub_en: "Require explicit confirmation and restrict external egress",
        keywords: "privacy lockdown security isolate приватность защита изоляция",
        kind: FeatureKind::ToggleLockdown,
    },
    FeatureSpec {
        icon: IconKind::Computer,
        title_ru: "Песочница, терминал и файлы ~/work",
        title_en: "Computer Sandbox & Terminal",
        sub_ru: "Мониторинг ЦП/ОЗУ, терминал и просмотр файлов",
        sub_en: "CPU/RAM usage, sandbox shell, and workspace browser",
        keywords: "computer sandbox bwrap terminal shell cpu ram disk файлы компьютер песочница",
        kind: FeatureKind::OpenSection(Section::Computer),
    },
    FeatureSpec {
        icon: IconKind::Telegram,
        title_ru: "Telegram-бот и @BotFather",
        title_en: "Telegram Bot & Pairing",
        sub_ru: "Подключение личного бота и одноразовый код /pair",
        sub_en: "Configure @BotFather token and owner pairing",
        keywords: "telegram bot botfather pair remote permissions телеграм бот",
        kind: FeatureKind::OpenSection(Section::Telegram),
    },
    FeatureSpec {
        icon: IconKind::Memory,
        title_ru: "Память SQLite и задачи",
        title_en: "SQLite Memory & Tasks",
        sub_ru: "Просмотр сохранённых фактов и активных напоминаний",
        sub_en: "Browse saved memories, lookup, and persistent tasks",
        keywords: "memory sqlite facts tasks reminders remember память факты задачи",
        kind: FeatureKind::OpenSection(Section::Memory),
    },
    FeatureSpec {
        icon: IconKind::Memory,
        title_ru: "Сбросить всю память SQLite",
        title_en: "Forget All Memories",
        sub_ru: "Открыть окно подтверждения полной очистки памяти",
        sub_en: "Open confirmation modal to wipe SQLite memories",
        keywords: "reset forget wipe memory delete очистить удалить память",
        kind: FeatureKind::ResetMemoryModal,
    },
    FeatureSpec {
        icon: IconKind::Plugins,
        title_ru: "Плагины и MCP серверы",
        title_en: "Plugins & MCP Servers",
        sub_ru: "Управление интеграциями, сервисами и локальным MCP",
        sub_en: "Manage connected apps, services, and custom MCP servers",
        keywords: "plugins addons mcp servers github notion figma linear плагины",
        kind: FeatureKind::OpenSection(Section::Plugins),
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "Хранилище секретов (SecretVault)",
        title_en: "Encrypted Secret Vault",
        sub_ru: "Argon2 + XChaCha20-Poly1305 ключи и токены",
        sub_en: "Manage encrypted API keys and passphrases",
        keywords: "secrets vault password key token api hf_token секреты хранилище",
        kind: FeatureKind::OpenSection(Section::Secrets),
    },
    FeatureSpec {
        icon: IconKind::Updates,
        title_ru: "Проверить обновления",
        title_en: "Check for Updates",
        sub_ru: "Запросить последний релиз Dictator Desktop на GitHub",
        sub_en: "Check latest Dictator Desktop release on GitHub",
        keywords: "updates release version github обновления версия",
        kind: FeatureKind::CheckUpdates,
    },
    FeatureSpec {
        icon: IconKind::AimL,
        title_ru: "Подключить AI/ML API",
        title_en: "Connect AI/ML API",
        sub_ru: "Переключает провайдер ИИ на AI/ML API (api.aimlapi.com/v1)",
        sub_en: "Switches AI runtime provider to AI/ML API chat models",
        keywords: "aimlapi aiml ai/ml api claude sonnet chat провайдер ии модель",
        kind: FeatureKind::ConnectProvider("aimlapi"),
    },
    FeatureSpec {
        icon: IconKind::Secrets,
        title_ru: "API-ключ AI/ML API (AIMLAPI_API_KEY)",
        title_en: "AI/ML API Key (AIMLAPI_API_KEY)",
        sub_ru: "Перейти в Секреты для сохранения ключа AI/ML API",
        sub_en: "Open Secrets vault with AIMLAPI_API_KEY prefilled",
        keywords: "aimlapi aiml api key secret vault ключ секрет",
        kind: FeatureKind::OpenSecret("AIMLAPI_API_KEY"),
    },
    FeatureSpec {
        icon: IconKind::Home,
        title_ru: "О программе Dictator",
        title_en: "About Dictator",
        sub_ru: "Открыть сведения о сборке, версии и лицензии MIT",
        sub_en: "Open version, platform, and license summary dialog",
        keywords: "about version info license о программе версия",
        kind: FeatureKind::AboutModal,
    },
    FeatureSpec {
        icon: IconKind::Dictation,
        title_ru: "Скопировать последнюю диктовку",
        title_en: "Copy Last Dictation",
        sub_ru: "Копирует последний распознанный текст в буфер обмена",
        sub_en: "Copies the most recent dictation result to the clipboard",
        keywords: "copy last dictation clipboard history скопировать диктовку буфер",
        kind: FeatureKind::CopyLastDictation,
    },
    FeatureSpec {
        icon: IconKind::Dictation,
        title_ru: "Лимит истории диктовки",
        title_en: "Dictation History Limit",
        sub_ru: "Выбирает хранение 0, 1, 5 или 10 последних диктовок",
        sub_en: "Sets how many recent dictations are retained (Off / 1 / 5 / 10)",
        keywords: "dictation history limit off 1 5 10 история диктовки",
        kind: FeatureKind::SetDictationHistoryLimit,
    },
    FeatureSpec {
        icon: IconKind::Wand,
        title_ru: "Пользовательский словарь диктовки",
        title_en: "Custom Dictation Vocabulary",
        sub_ru: "Настройка замен услышано -> записано и подсказок Whisper",
        sub_en: "Configure heard -> written replacements and Whisper hints",
        keywords: "vocabulary dictionary terms hints whisper glossary словарь диктовки",
        kind: FeatureKind::OpenVocabulary,
    },
    FeatureSpec {
        icon: IconKind::Chat,
        title_ru: "Открыть чат с ассистентом",
        title_en: "Open Assistant Chat",
        sub_ru: "Перейти в диалог с локальным или облачным ИИ",
        sub_en: "Open tool-enabled AI assistant chat",
        keywords: "chat assistant prompt ассистент чат диалог",
        kind: FeatureKind::OpenSection(Section::Chat),
    },
];

pub fn tokenize_search_query(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

pub fn match_feature_titles(query: &str, lang: UiLanguage) -> Vec<&'static str> {
    let words = tokenize_search_query(query);
    if words.is_empty() {
        return Vec::new();
    }
    FEATURES
        .iter()
        .filter(|f| feature_matches(f, &words))
        .map(|f| tr(lang, f.title_ru, f.title_en))
        .collect()
}

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let query = state.search_query.trim().to_string();
    let words = tokenize_search_query(&query);

    let matched: Vec<&'static FeatureSpec> = FEATURES
        .iter()
        .filter(|f| feature_matches(f, &words))
        .collect();
    let matched_plugins: Vec<usize> = state
        .plugins
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let hay = format!("{} {} {} plugin плагин", p.id, p.title, p.summary).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .map(|(idx, _)| idx)
        .collect();

    page_header(
        ui,
        theme,
        IconKind::Search,
        tr(lang, "Поиск по функциям", "Feature Search"),
        &format!(
            "{}: \"{query}\" ({} {})",
            tr(lang, "Запрос", "Query"),
            matched.len() + matched_plugins.len(),
            tr(lang, "совпадений", "matches"),
        ),
    );

    ui.horizontal(|ui| {
        if pill_button(ui, theme, tr(lang, "Очистить поиск", "Clear search"), false, true).clicked() {
            state.search_query.clear();
        }
    });

    if matched.is_empty() && matched_plugins.is_empty() {
        caption(ui, theme, tr(lang, "Ничего не найдено", "No matching features"));
        card(ui, theme, |ui| {
            ui.label(bold_text(
                tr(
                    lang,
                    "Попробуйте ввести openai, claude, ollama, диктовка, тема или lock",
                    "Try openai, claude, ollama, dictation, theme, or vault",
                ),
                12.5,
                theme.muted,
            ));
        });
        return;
    }

    if !matched.is_empty() {
        caption(ui, theme, tr(lang, "Доступные действия", "Matching Functions"));
        card(ui, theme, |ui| {
            for (idx, spec) in matched.iter().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 36.0);
                }
                draw_feature_row(ui, theme, state, spec);
            }
        });
    }

    if !matched_plugins.is_empty() {
        caption(ui, theme, tr(lang, "Плагины", "Plugins"));
        card(ui, theme, |ui| {
            let mut changed = false;
            for (pos, idx) in matched_plugins.iter().enumerate() {
                if pos > 0 {
                    inset_divider(ui, theme, 36.0);
                }
                let p = &mut state.plugins[*idx];
                setting_row(ui, theme, Some(IconKind::Plugins), p.title, Some(p.summary), |ui| {
                    if mono_switch(ui, theme, &mut p.enabled, true).changed() {
                        changed = true;
                    }
                });
            }
            if changed {
                state.save_plugin_flags();
            }
        });
    }
}

fn feature_matches(f: &FeatureSpec, words: &[String]) -> bool {
    if words.is_empty() {
        return false;
    }
    let hay = format!(
        "{} {} {} {} {}",
        f.title_ru, f.title_en, f.sub_ru, f.sub_en, f.keywords
    )
    .to_lowercase();
    words.iter().all(|w| hay.contains(w))
}

fn draw_feature_row(ui: &mut Ui, theme: MonoTheme, state: &mut AppState, spec: &FeatureSpec) {
    let lang = state.config.language;
    setting_row(
        ui,
        theme,
        Some(spec.icon),
        tr(lang, spec.title_ru, spec.title_en),
        Some(tr(lang, spec.sub_ru, spec.sub_en)),
        |ui| match spec.kind {
            FeatureKind::ConnectProvider(pid) => {
                let active = state.config.provider == pid;
                let lbl = if active {
                    tr(lang, "Подключён", "Connected")
                } else {
                    tr(lang, "Подключить", "Connect")
                };
                if primary_pill_button(ui, theme, lbl, !active).clicked() {
                    if state.config.provider != pid {
                        state.chat_pending_queue.clear();
                        state.chat_generation = state.chat_generation.saturating_add(1);
                    }
                    state.config.provider = pid.into();
                    if pid == "custom" {
                        state.model_show_add = true;
                    } else {
                        state.config.custom_base_url.clear();
                    }
                    state.sync_ipc_snapshot();
                    state.probe_provider(pid);
                    state.notice = Some(format!(
                        "{}: {}",
                        tr(lang, "Провайдер переключён", "Provider switched"),
                        state.current_provider().title
                    ));
                }
                ui.add_space(4.0);
                if pill_button(ui, theme, tr(lang, "Настроить", "Open"), false, true).clicked() {
                    state.section = Section::Model;
                    state.search_query.clear();
                }
            }
            FeatureKind::OpenSecret(secret_name) => {
                if pill_button(ui, theme, tr(lang, "Открыть Секреты", "Open Secrets"), false, true).clicked() {
                    state.vault_secret_name = secret_name.into();
                    state.section = Section::Secrets;
                    state.search_query.clear();
                }
            }
            FeatureKind::OpenModelPicker(ref slot) => {
                if primary_pill_button(ui, theme, tr(lang, "Выбрать", "Choose"), true).clicked() {
                    let pid = state.config.provider.clone();
                    state.probe_provider(&pid);
                    state.refresh_local_models();
                    state.active_modal = Some(ModalState::ModelPicker {
                        slot: slot.clone(),
                        filter: String::new(),
                    });
                }
            }
            FeatureKind::OpenHuggingFace => {
                if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                    state.model_show_add = true;
                    state.section = Section::Model;
                    state.search_query.clear();
                }
            }
            FeatureKind::UnloadRam => {
                if pill_button(ui, theme, tr(lang, "Выгрузить", "Unload"), false, true).clicked() {
                    state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                    state.notice = Some(tr(lang, "Локальная модель выгружена", "Unloaded idle model").into());
                }
            }
            FeatureKind::ToggleAutoSpeed => {
                mono_switch(ui, theme, &mut state.config.auto_speed, true);
            }
            FeatureKind::ToggleInternet => {
                mono_switch(ui, theme, &mut state.config.internet_access, true);
            }
            FeatureKind::ToggleAutoApprove => {
                mono_switch(ui, theme, &mut state.config.auto_approve, true);
            }
            FeatureKind::ReasoningEffortSelector => {
                let mut eff_idx = match state.config.reasoning_effort {
                    ReasoningEffort::Auto => 0,
                    ReasoningEffort::Low => 1,
                    ReasoningEffort::Medium => 2,
                    ReasoningEffort::High => 3,
                };
                let labels = [
                    tr(lang, "Авто", "Auto"),
                    tr(lang, "Низкая", "Low"),
                    tr(lang, "Средняя", "Medium"),
                    tr(lang, "Высокая", "High"),
                ];
                if choice_tabs(ui, theme, &labels, &mut eff_idx) {
                    state.config.reasoning_effort = match eff_idx {
                        1 => ReasoningEffort::Low,
                        2 => ReasoningEffort::Medium,
                        3 => ReasoningEffort::High,
                        _ => ReasoningEffort::Auto,
                    };
                }
            }
            FeatureKind::ToggleCustomSendsEffort => {
                mono_switch(ui, theme, &mut state.config.custom_sends_effort, true);
            }
            FeatureKind::SavedMessagesRuleSelector => {
                let labels = match lang {
                    UiLanguage::Ru => ["Всегда", "Спросить", "Никогда"],
                    UiLanguage::En => ["Allow", "Ask", "Never"],
                };
                let mut idx = match state.telegram.policy.saved_messages {
                    ActionRule::Allow => 0,
                    ActionRule::Ask => 1,
                    ActionRule::Never => 2,
                };
                if choice_tabs(ui, theme, &labels, &mut idx) {
                    state.telegram.policy.saved_messages = match idx {
                        0 => ActionRule::Allow,
                        2 => ActionRule::Never,
                        _ => ActionRule::Ask,
                    };
                    state.save_telegram_state();
                }
            }
            FeatureKind::PhoneProviderSelector => {
                let mut idx = match state.config.phone_provider {
                    PhoneCallProviderId::Bland => 0,
                    PhoneCallProviderId::Speko => 1,
                };
                if choice_tabs(ui, theme, &["Bland AI", "Speko"], &mut idx) {
                    let next = if idx == 1 {
                        PhoneCallProviderId::Speko
                    } else {
                        PhoneCallProviderId::Bland
                    };
                    state.switch_phone_provider(next);
                }
            }
            FeatureKind::ConnectSpeko => {
                if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.mcp_name_input = "speko".into();
                    state.mcp_url_input = "https://dictator.speko.ai/mcp".into();
                    state.mcp_command_input.clear();
                    state.plugins_tab = 0;
                    state.section = Section::Plugins;
                }
            }
            FeatureKind::ToggleRemoteBackend => {
                let mut idx = usize::from(state.config.is_remote_backend());
                if choice_tabs(ui, theme, &[tr(lang, "Локальный", "Local"), "Remote SSH"], &mut idx) {
                    let next = if idx == 1 {
                        AgentBackend::Remote
                    } else {
                        AgentBackend::Local
                    };
                    state.set_agent_backend(next);
                }
            }
            FeatureKind::InstallDeepMemory => {
                if primary_pill_button(ui, theme, tr(lang, "Запустить", "Install"), !state.config.is_remote_backend()).clicked() {
                    state.start_deep_memory_install();
                    state.section = Section::Memory;
                }
            }
            FeatureKind::ResetChatGptAccount => {
                if pill_button(ui, theme, tr(lang, "Сбросить", "Reset"), true, true).clicked() {
                    state.reset_chatgpt_account();
                }
            }
            FeatureKind::ToggleDictationLive => {
                let rec = state.capture.is_some();
                let lbl = if rec {
                    tr(lang, "Стоп", "Stop")
                } else {
                    tr(lang, "Начать", "Start")
                };
                if primary_pill_button(ui, theme, lbl, true).clicked() {
                    state.toggle_dictation();
                }
            }
            FeatureKind::ToggleDictateAnywhere => {
                mono_switch(ui, theme, &mut state.dictation_enabled, true);
            }
            FeatureKind::CycleHotkey => {
                let keys = ["Alt", "Ctrl+Space", "F8", "Super"];
                let mut idx = keys.iter().position(|k| *k == state.config.dictation_hotkey).unwrap_or(0);
                if choice_tabs(ui, theme, &keys, &mut idx) {
                    state.config.dictation_hotkey = keys[idx].into();
                }
            }
            FeatureKind::ToggleDictationMode => {
                mono_switch(ui, theme, &mut state.config.dictation_toggle_mode, true);
            }
            FeatureKind::ToggleDictationSounds => {
                if pill_button(ui, theme, tr(lang, "Тест", "Play"), false, state.config.dictation_sounds).clicked() {
                    state.test_dictation_sound();
                }
                ui.add_space(6.0);
                mono_switch(ui, theme, &mut state.config.dictation_sounds, true);
            }
            FeatureKind::ToggleDictationCleanup => {
                mono_switch(ui, theme, &mut state.dictation_ai_cleanup, true);
            }
            FeatureKind::ToggleCopyOnly => {
                mono_switch(ui, theme, &mut state.config.dictation_copy_only, true);
            }
            FeatureKind::CopyLastDictation => {
                let has_copy = state.dictation_history.latest().is_some() || !state.last_transcript.is_empty();
                if pill_button(ui, theme, tr(lang, "Копировать", "Copy"), false, has_copy).clicked() {
                    state.copy_last_dictation(Some(ui.ctx()));
                }
            }
            FeatureKind::SetDictationHistoryLimit => {
                let limits = [0u8, 1, 5, 10];
                let mut idx = limits
                    .iter()
                    .position(|l| *l == state.config.dictation_history_limit)
                    .unwrap_or(1);
                if choice_tabs(ui, theme, &[tr(lang, "Выкл", "Off"), "1", "5", "10"], &mut idx) {
                    let lim = limits[idx];
                    state.config.dictation_history_limit = lim;
                    state.dictation_history.set_limit(lim);
                }
            }
            FeatureKind::OpenVocabulary => {
                if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                    state.section = Section::Dictation;
                    state.search_query.clear();
                }
            }
            FeatureKind::ThemeSelector => {
                let mut idx = match state.config.theme {
                    ThemeMode::Light => 0,
                    ThemeMode::Dark => 1,
                    ThemeMode::System => 2,
                };
                let labels = match lang {
                    UiLanguage::Ru => ["Светлая", "Тёмная", "Авто"],
                    UiLanguage::En => ["Light", "Dark", "Auto"],
                };
                if choice_tabs(ui, theme, &labels, &mut idx) {
                    state.config.theme = match idx {
                        0 => ThemeMode::Light,
                        1 => ThemeMode::Dark,
                        _ => ThemeMode::System,
                    };
                }
            }
            FeatureKind::LanguageSelector => {
                let mut idx = usize::from(state.config.language == UiLanguage::En);
                if choice_tabs(ui, theme, &["RU", "EN"], &mut idx) {
                    state.config.language = if idx == 1 { UiLanguage::En } else { UiLanguage::Ru };
                }
            }
            FeatureKind::ToggleAgentRunning => {
                let lbl = if state.agent_running {
                    tr(lang, "Остановить", "Stop")
                } else {
                    tr(lang, "Запустить", "Start")
                };
                if primary_pill_button(ui, theme, lbl, true).clicked() {
                    state.toggle_agent_running();
                }
            }
            FeatureKind::ToggleKeepAwake => {
                mono_switch(ui, theme, &mut state.config.keep_awake, true);
            }
            FeatureKind::ToggleTrayOnClose => {
                mono_switch(ui, theme, &mut state.config.tray_only_on_close, true);
            }
            FeatureKind::ToggleLaunchAtLogin => {
                mono_switch(ui, theme, &mut state.config.launch_at_login, true);
            }
            FeatureKind::ToggleLockdown => {
                mono_switch(ui, theme, &mut state.config.lockdown, true);
            }
            FeatureKind::ResetMemoryModal => {
                if pill_button(ui, theme, tr(lang, "Сбросить", "Reset"), true, true).clicked() {
                    state.active_modal = Some(ModalState::ConfirmResetMemory);
                }
            }
            FeatureKind::CheckUpdates => {
                if primary_pill_button(ui, theme, tr(lang, "Проверить", "Check"), !state.app_update_checking).clicked() {
                    state.section = Section::Updates;
                    state.search_query.clear();
                    state.check_github_updates();
                }
            }
            FeatureKind::AboutModal => {
                if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                    state.active_modal = Some(ModalState::About);
                }
            }
            FeatureKind::OpenSection(sec) => {
                if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                    state.section = sec;
                    state.search_query.clear();
                }
            }
        },
    );
}

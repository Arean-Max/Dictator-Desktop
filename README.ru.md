<p align="center">
  <a href="https://github.com/Arean-Max/Dictator-Desktop">
    <picture>
      <source srcset="docs/logo-dark.png" media="(prefers-color-scheme: dark)">
      <source srcset="docs/logo-light.png" media="(prefers-color-scheme: light)">
      <img src="docs/logo.png" alt="Dictator Desktop logo" width="460">
    </picture>
  </a>
</p>

<p align="center">Лёгкий и приватный Rust-форк Telegram Dictator для Linux и Windows без телеметрии.</p>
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

### Зачем я это сделал

Оригинальный [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) работает только на macOS 14+ и завязан на SwiftUI, Apple Virtualization, AVFoundation и Keychain. Переносить его на Linux и Windows через Electron или тяжёлые Python-сервисы означало получить прожорливый комбайн.

Dictator Desktop переписывает всё ядро целиком на нативном Rust (`eframe` + `glow`, `tokio`, встроенный `rusqlite`):

- **Минимум памяти, ноль лишнего**: нативный бинарник весом менее 8 МБ без Chromium/WebView, JVM или скрытых фоновых служб. На Linux встроен автопереход на программный рендер при нехватке видеопамяти GPU.
- **Ноль телеметрии**: нет никакой аналитики и автоотправки отчётов. Вся история хранится только у вас в локальной SQLite и 256-строчном журнале с авто-вырезанием секретов.
- **Локальные модели и Hugging Face Hub**: мгновенное переключение между GGUF-моделями с Hugging Face, `llama-server`, Ollama, LM Studio или облачными API (OpenAI, Anthropic, Gemini, OpenRouter, свои endpoint'ы) через локальный прокси.
- **Безопасное подключение Telegram**: работает только через отдельный бот-токен от `@BotFather` с одноразовым 8-символьным кодом `/pair` и матрицей разрешений (`Allow`, `Ask`, `Never`). Личная MTProto-сессия аккаунта не используется.
- **Песочница и шифрование секретов**: команды агента запускаются в Bubblewrap (`bwrap`), Podman или Docker с отключенным по умолчанию интернетом (`--unshare-net` / `--network none`), а ключи хранятся в `vault.enc` (Argon2 + XChaCha20-Poly1305).
- **Полностью офлайн-диктовка**: нативный захват звука 16 кГц (`libpulse-simple` на Linux, Win32 `waveIn` на Windows), визуализатор `DotScope`, звуковые сигналы и загрузка `whisper.cpp` в один клик.

> [!TIP]
> **Полезные фишки, которые стоит попробовать сразу:**
> - **Живой поиск по функциям**: введите в левый верхний поиск `openai`, `claude`, `ollama`, `тема`, `whisper` или `telegram` - прямо в выдаче появятся готовые кнопки подключения и переключатели.
> - **Раздел Updates**: скачивает готовые бинарники `whisper-cli` и `llama-server` напрямую из релизов, без ручной компиляции C++.
> - **Фон и трей**: при включённом тумблере **Keep in background tray** (или запуске с `--daemon`) прокси и Telegram-бот продолжают работать после закрытия окна.

---

### Как скачать и запустить (для тех, кто первый раз на GitHub)

Если вы раньше не скачивали программы с GitHub, всё занимает меньше минуты:

1. Нажмите [**Releases (Релизы)**](https://github.com/Arean-Max/Dictator-Desktop/releases) в правой колонке этой страницы.
2. Выберите пакет под вашу систему:
   - **Windows**: скачайте **`dictator-desktop-v*-windows-x64-setup.exe`** (установщик с ярлыками в «Пуск» / рабочий стол, `PATH` и деинсталлятором) либо портативный **`dictator-desktop-v*-windows-x86_64.zip`** (`dictator-desktop.exe` + CLI `dictator.exe`).
   - **Debian / Ubuntu**: скачайте **`dictator-desktop_*_amd64.deb`** и установите:
     ```bash
     sudo apt install ./dictator-desktop_*_amd64.deb
     ```
   - **Fedora / Arch / Другие Linux**: скачайте **`dictator-desktop-v*-linux-x86_64.tar.gz`**, распакуйте архив и запустите `./install.sh` (установит бинарники, иконку и ярлык меню в `~/.local`).
   - Контрольные суммы всех файлов всегда лежат в `SHA256SUMS.txt`.
3. **Если Windows покажет синее окно SmartScreen («Система Windows защитила ваш компьютер»)**:
   - Не переживайте. Windows показывает это окно для любых бесплатных программ от независимых разработчиков без купленного корпоративного сертификата.
   - Нажмите **"Подробнее"** (More info) -> **"Выполнить в любом случае"** (Run anyway).
   - Все релизные файлы собираются автоматически прямо на серверах GitHub Actions из открытого исходного кода. Ноль телеметрии и ноль закрытых вставок.

---

### Быстрый старт: 3 простых шага

1. Запустите **Dictator Desktop** (`dictator-desktop.exe` на Windows или `dictator-desktop` на Linux).
2. Во вкладке **Model** (или через верхний поиск **Search**) выберите локальную модель (Hugging Face GGUF / Ollama / LM Studio) либо добавьте API-ключ во вкладке **Secrets**.
3. Нажмите **Start** на главной карточке (либо используйте горячую клавишу **Dictation** для голосового ввода или привяжите бота от `@BotFather` во вкладке **Telegram**).

---

### Частые вопросы (FAQ)

#### Не заблокируют ли мой основной аккаунт Telegram?
**Нет.** Dictator Desktop никогда не входит в MTProto-сессию пользователя и не имеет доступа к вашим личным чатам. Работа идёт только через отдельного бота `@BotFather` по официальному HTTPS Bot API: бот игнорирует группы, других ботов, пересылки и правки, а после одноразового `/pair` слушает только ваш Telegram ID.

#### Где и как хранятся ключи API и токены?
Все ключи шифруются локально в файле `vault.enc` (права `0600` на Unix) алгоритмом Argon2 + XChaCha20-Poly1305. Секреты не сохраняются в открытом виде в `config.json`, не передаются в окружение процессов песочницы и автоматически вырезаются из ответов прокси и журнала.

#### Есть ли у песочницы доступ к интернету и дискам?
По умолчанию доступ в сеть внутри песочницы **отключён** (`--unshare-net` в Bubblewrap, `--network none` в Podman/Docker) и управляется в **Computer** или настройках безопасности. Потенциально опасные действия с файлами, терминалом и инструментами подчиняются политике (`Allow`, `Ask`, `Never`) с окном подтверждения.

#### Работает ли голосовой ввод полностью офлайн?
Да. Запись звука идёт нативно через PulseAudio (`libpulse-simple`) на Linux или двойную буферизацию WinMM `waveIn` на Windows, а распознавание выполняется локально через `whisper-cli` и модели `ggml-*.bin` без отправки аудио на сторонние серверы.

---

### Сборка из исходного кода (для разработчиков)

**Требования**: стабильный компилятор Rust (`1.85+`, edition `2024`). По желанию для модулей: `ollama` / `llama-server`, `whisper-cli`, а на Linux `bwrap` (`bubblewrap`), `podman` или `docker`.

```bash
git clone https://github.com/Arean-Max/Dictator-Desktop.git
cd Dictator-Desktop

cargo test --workspace
cargo build --release --workspace
```

Запуск интерфейса, фонового демона или консольной диагностики:

```bash
./target/release/dictator-desktop           # Графическое окно + трей + демон
./target/release/dictator-desktop --daemon  # Фоновый прокси + IPC без окна
./target/release/dictator doctor            # Проверка песочницы, ОЗУ и окружения
./target/release/dictator hf search qwen3   # Поиск GGUF-моделей из терминала
```

Локальная сборка установщиков и архивов:

```bash
bash packaging/linux/build-linux.sh                # Собирает .tar.gz и .deb в dist/
pwsh -File packaging/windows/build-windows.ps1     # Собирает .zip и NSIS -setup.exe в dist/
```

---

### Авторы

- [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) - Идея и оригинальный macOS-проект
- [Arean-Max](https://github.com/Arean-Max) - Кроссплатформенная реализация на Rust, интерфейс и поддержка

---

### Лицензия

[MIT](LICENSE) - свободно используйте, модифицируйте и делитесь.

<div align="center">

<h1>Dictator Desktop</h1>

<p>Легковесный Rust-форк Telegram Dictator для Linux и Windows без телеметрии</p>

![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust)
![License](https://img.shields.io/badge/License-MIT-blue?style=flat-square)
![Platforms](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-1f1f1f?style=flat-square)

[English](README.md) | **Русский**

</div>

---

## Зачем я это сделал

Оригинальный [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator) работает только на macOS 14+ и завязан на SwiftUI, Apple Virtualization, AVFoundation и Keychain. Перенос в виде Electron или набора скриптов сильно грузил бы память.

Dictator Desktop переписывает ядро, локальный LLM-прокси, шифрованное хранилище секретов, песочницу, Telegram-мост и интерфейс `SettingsMono` на Rust для нативной работы на Linux и Windows без WebView, Java/Python-демонов памяти и скрытых сетевых запросов.

## Что внутри

- **Минимальное потребление ОЗУ**: чистый GPU-рендер на `eframe` (`glow`), встроенная SQLite-база памяти (`rusqlite`), ленивый захват микрофона только во время записи и автовыгрузка простаивающих процессов `llama-server`.
- **Ноль телеметрии**: полностью удалены аналитика и удаленная отправка отчетов о сбоях. Логи пишутся только локально в 256-строчный журнал с авто-редакцией секретов и SQLite.
- **Локальные нейросети и Hugging Face**: переключение за 2 клика между Ollama, LM Studio, `llama.cpp`, локальными GGUF-файлами и внешними провайдерами, плюс встроенный поиск по Hugging Face Hub, оценка ОЗУ и загрузка с проверкой SHA-256.
- **Безопасное подключение Telegram**: работает только через токен отдельного бота от `@BotFather` по официальному Bot API с одноразовым 8-символьным `/pair`-кодом, ограничением попыток и матрицей разрешений (`Allow`, `Ask`, `Never`). Личная MTProto-сессия не используется.
- **Изоляция и шифрование секретов**: команды выполняются через Bubblewrap (`bwrap`), Podman или Docker с отключенным по умолчанию интернетом. API-ключи шифруются алгоритмом Argon2 + XChaCha20-Poly1305, подставляются локальным прокси и автоматически вырезаются из ответов и логов.
- **Офлайн-диктовка**: захват звука через `libpulse-simple` (Linux) или `winmm` (Windows) с визуализацией `DotScope` и локальной расшифровкой через `whisper-cli`.

## Быстрый старт

### Установка из релизов (Linux и Windows)

- **Windows**: Скачайте `dictator-desktop-v*-windows-x64-setup.exe` (установщик с меню «Пуск», ярлыком, PATH и деинсталлятором) или портативный `windows-x86_64.zip` со страницы [GitHub Releases](https://github.com/Arean-Max/Dictator-Desktop/releases). Контрольные суммы проверяются по `SHA256SUMS.txt`.
- **Debian / Ubuntu**: Скачайте `dictator-desktop_*_amd64.deb` и установите командой `sudo apt install ./dictator-desktop_*_amd64.deb`.
- **Fedora / Arch / Другие Linux**: Скачайте `dictator-desktop-v*-linux-x86_64.tar.gz`, распакуйте и запустите `./install.sh` (устанавливает бинарники, иконку и `.desktop`-ярлык в `~/.local`).

### Требования (при сборке из исходников)

- Rust (`1.85+`, edition `2024`)
- По желанию для дополнительных модулей:
  - Локальные модели: `ollama`, LM Studio или `llama-server`
  - Песочница на Linux: `bwrap` (`bubblewrap`), `podman` или `docker`
  - Офлайн-диктовка: `whisper-cli`

### Сборка и запуск

```bash
git clone https://github.com/Arean-Max/Dictator-Desktop.git
cd Dictator-Desktop

cargo test --workspace
cargo build --release --workspace
```

Запуск графического окна:

```bash
./target/release/dictator-desktop
```

Запуск в фоновом режиме (прокси + IPC без окна):

```bash
./target/release/dictator-desktop --daemon
```

Проверка окружения и поиск моделей через CLI:

```bash
./target/release/dictator doctor
./target/release/dictator hf search qwen3
```

## Безопасность и вопросы

**Не заблокируют ли основной аккаунт Telegram?**
Нет. Приложение не подключается к MTProto и не трогает пользовательскую сессию. Используется только бот от `@BotFather`, который принимает личные сообщения владельца после `/pair` и игнорирует чаты, ботов, пересылки и правки.

**Как хранятся токены и ключи API?**
Все секреты шифруются в `vault.enc` (`0600` на Unix) с помощью Argon2 + XChaCha20-Poly1305 и не передаются внутрь изолированных процессов.

**Включен ли интернет внутри песочницы?**
Нет. По умолчанию сеть полностью отключена (`--unshare-net` в Bubblewrap, `--network none` в контейнерах). При необходимости ее можно включить на страницах **Computer** или **Privacy & Security**.

## Лицензия

MIT - подробнее в [LICENSE](LICENSE).

use dictator_core::UiLanguage;

use crate::icons::IconKind;
use crate::l10n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Home,
    Dictation,
    Model,
    Computer,
    Plugins,
    Memory,
    Telegram,
    System,
    Secrets,
    Privacy,
    Updates,
    Activity,
    Chat,
}

impl Section {
    pub fn title(self, lang: UiLanguage) -> &'static str {
        match self {
            Self::Home => tr(lang, "Главная", "Home"),
            Self::Dictation => tr(lang, "Диктовка", "Dictation"),
            Self::Model => tr(lang, "Модель", "Model"),
            Self::Computer => tr(lang, "Компьютер", "Computer"),
            Self::Plugins => tr(lang, "Плагины", "Plugins"),
            Self::Memory => tr(lang, "Память", "Memory"),
            Self::Telegram => "Telegram",
            Self::System => system_title(),
            Self::Secrets => tr(lang, "Секреты", "Secrets"),
            Self::Privacy => tr(lang, "Приватность", "Privacy"),
            Self::Updates => tr(lang, "Обновления", "Updates"),
            Self::Activity => tr(lang, "Активность", "Activity"),
            Self::Chat => tr(lang, "Ассистент", "Assistant"),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Home => IconKind::Home,
            Self::Dictation => IconKind::Dictation,
            Self::Chat => IconKind::Chat,
            Self::Model => IconKind::Model,
            Self::Computer => IconKind::Computer,
            Self::Plugins => IconKind::Plugins,
            Self::Memory => IconKind::Memory,
            Self::Telegram => IconKind::Telegram,
            Self::System => IconKind::System,
            Self::Secrets => IconKind::Secrets,
            Self::Privacy => IconKind::Privacy,
            Self::Updates => IconKind::Updates,
            Self::Activity => IconKind::Activity,
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "home" | "overview" => Some(Self::Home),
            "dictation" => Some(Self::Dictation),
            "model" => Some(Self::Model),
            "computer" => Some(Self::Computer),
            "plugins" => Some(Self::Plugins),
            "memory" => Some(Self::Memory),
            "telegram" => Some(Self::Telegram),
            "system" | "mac" | "linux" | "windows" => Some(Self::System),
            "secrets" => Some(Self::Secrets),
            "privacy" => Some(Self::Privacy),
            "updates" => Some(Self::Updates),
            "activity" => Some(Self::Activity),
            "chat" | "assistant" => Some(Self::Chat),
            _ => None,
        }
    }

    pub fn groups() -> &'static [(Option<(&'static str, &'static str)>, &'static [Section])] {
        &[
            (None, &[Section::Home, Section::Dictation]),
            (Some(("Агент", "Agent")), &[Section::Model, Section::Computer, Section::Plugins, Section::Memory]),
            (Some(("Разрешения", "Permissions")), &[Section::Telegram, Section::System, Section::Secrets]),
            (Some(("Другое", "Other")), &[Section::Updates, Section::Privacy]),
        ]
    }
}

fn system_title() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "System"
    }
}

pub fn search_sections(query: &str, lang: UiLanguage) -> Vec<(Section, &'static str)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let items = [
        (Section::Home, "Home Главная setup status tray theme тема язык"),
        (Section::Dictation, "Dictation Диктовка voice shortcut whisper голос клавиша"),
        (Section::Model, "Model Модель huggingface gguf ollama lmstudio llamacpp нейросеть"),
        (Section::Computer, "Computer Компьютер sandbox bwrap podman docker ram cpu terminal цп память терминал"),
        (Section::Plugins, "Plugins Плагины mcp tools расширения приложения сервисы"),
        (Section::Memory, "Memory Память sqlite facts remember forget факты"),
        (Section::Telegram, "Telegram Телеграм botfather pair permissions blocked chats бот"),
        (Section::System, "System linux windows host scripts система автозапуск"),
        (Section::Secrets, "Secrets Секреты vault encrypted api key token хранилище ключ"),
        (Section::Updates, "Updates Обновления version check release версия"),
        (Section::Privacy, "Privacy Приватность telemetry zero lockdown security телеметрия"),
        (Section::Activity, "Activity Активность journal log audit журнал"),
        (Section::Chat, "Assistant Ассистент chat Чат local ai prompt"),
    ];
    items
        .into_iter()
        .filter(|(sec, kw)| {
            sec.title(lang).to_lowercase().contains(&q) || kw.to_lowercase().contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_model_and_telegram_sections() {
        let hf = search_sections("huggingface", UiLanguage::Ru);
        assert_eq!(hf.first().map(|x| x.0), Some(Section::Model));

        let bot = search_sections("botfather", UiLanguage::En);
        assert_eq!(bot.first().map(|x| x.0), Some(Section::Telegram));

        let ru = search_sections("диктовка", UiLanguage::Ru);
        assert_eq!(ru.first().map(|x| x.0), Some(Section::Dictation));

        assert!(search_sections("   ", UiLanguage::Ru).is_empty());
        assert!(search_sections("nonexistent_xyz", UiLanguage::Ru).is_empty());
    }
}

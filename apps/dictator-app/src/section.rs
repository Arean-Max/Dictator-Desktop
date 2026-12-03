use crate::icons::IconKind;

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
    Activity,
    Chat,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Dictation => "Dictation",
            Self::Model => "Model",
            Self::Computer => "Computer",
            Self::Plugins => "Plugins",
            Self::Memory => "Memory",
            Self::Telegram => "Telegram",
            Self::System => system_title(),
            Self::Secrets => "Secrets",
            Self::Privacy => "Privacy",
            Self::Activity => "Activity",
            Self::Chat => "Assistant",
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
            Self::Activity => IconKind::Activity,
        }
    }

    pub fn groups() -> &'static [(Option<&'static str>, &'static [Section])] {
        &[
            (None, &[Section::Home, Section::Dictation]),
            (Some("Agent"), &[Section::Model, Section::Computer, Section::Plugins, Section::Memory]),
            (Some("Permissions"), &[Section::Telegram, Section::System, Section::Secrets]),
            (Some("Other"), &[Section::Privacy, Section::Activity, Section::Chat]),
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

pub fn search_sections(query: &str) -> Vec<(Section, &'static str)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let items = [
        (Section::Home, "Home setup status tray launch theme appearance"),
        (Section::Dictation, "Dictation voice shortcut whisper microphone"),
        (Section::Chat, "Assistant chat local ai prompt"),
        (Section::Model, "Model huggingface gguf ollama lmstudio llamacpp tokens"),
        (Section::Computer, "Computer sandbox bwrap podman docker ram memory"),
        (Section::Plugins, "Plugins mcp tools extensions"),
        (Section::Memory, "Memory sqlite facts remember forget"),
        (Section::Telegram, "Telegram botfather pair permissions blocked chats"),
        (Section::System, "System linux windows host scripts permissions"),
        (Section::Secrets, "Secrets vault encrypted api key token"),
        (Section::Privacy, "Privacy telemetry zero lockdown security"),
        (Section::Activity, "Activity journal log audit"),
    ];
    items
        .into_iter()
        .filter(|(sec, kw)| sec.title().to_ascii_lowercase().contains(&q) || kw.contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_model_and_telegram_sections() {
        let hf = search_sections("huggingface");
        assert_eq!(hf.first().map(|x| x.0), Some(Section::Model));

        let bot = search_sections("botfather");
        assert_eq!(bot.first().map(|x| x.0), Some(Section::Telegram));

        assert!(search_sections("   ").is_empty());
        assert!(search_sections("nonexistent_xyz").is_empty());
    }
}

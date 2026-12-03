use eframe::egui::Color32;

use crate::theme::{accent_amber, accent_blue, accent_mint, accent_rose, accent_violet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Home,
    Dictation,
    Chat,
    Model,
    Computer,
    Plugins,
    Memory,
    Telegram,
    System,
    Secrets,
    Privacy,
    Activity,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Dictation => "Dictation",
            Self::Chat => "Assistant",
            Self::Model => "Model",
            Self::Computer => "Computer",
            Self::Plugins => "Plugins",
            Self::Memory => "Memory",
            Self::Telegram => "Telegram",
            Self::System => "System",
            Self::Secrets => "Secrets",
            Self::Privacy => "Privacy",
            Self::Activity => "Activity",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Self::Home => "H",
            Self::Dictation => "~",
            Self::Chat => ">",
            Self::Model => "M",
            Self::Computer => "[]",
            Self::Plugins => "+",
            Self::Memory => "*",
            Self::Telegram => "T",
            Self::System => "S",
            Self::Secrets => "K",
            Self::Privacy => "!",
            Self::Activity => "=",
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::Home | Self::Chat | Self::Telegram => accent_blue(),
            Self::Dictation => Color32::from_rgb(250, 115, 64),
            Self::Model => accent_mint(),
            Self::Computer => Color32::from_rgb(51, 173, 199),
            Self::Plugins => accent_violet(),
            Self::Memory => Color32::from_rgb(237, 102, 158),
            Self::System => Color32::from_rgb(142, 142, 147),
            Self::Secrets => accent_amber(),
            Self::Privacy => accent_mint(),
            Self::Activity => accent_rose(),
        }
    }

    pub fn groups() -> &'static [(Option<&'static str>, &'static [Section])] {
        &[
            (None, &[Section::Home, Section::Dictation, Section::Chat]),
            (Some("Agent"), &[Section::Model, Section::Computer, Section::Plugins, Section::Memory]),
            (Some("Permissions"), &[Section::Telegram, Section::System, Section::Secrets]),
            (Some("Other"), &[Section::Privacy, Section::Activity]),
        ]
    }
}

pub fn search_sections(query: &str) -> Vec<(Section, &'static str)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let items = [
        (Section::Home, "Home setup status tray launch theme"),
        (Section::Dictation, "Dictation voice shortcut whisper microphone"),
        (Section::Chat, "Assistant chat local ai prompt"),
        (Section::Model, "Model huggingface gguf ollama lmstudio llamacpp tokens"),
        (Section::Computer, "Computer sandbox bwrap podman docker ram memory"),
        (Section::Plugins, "Plugins mcp tools extensions"),
        (Section::Memory, "Memory sqlite facts remember forget"),
        (Section::Telegram, "Telegram botfather pair permissions blocked chats"),
        (Section::System, "System host scripts permissions"),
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

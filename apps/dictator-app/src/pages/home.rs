use dictator_core::{ThemeMode, UiLanguage};
use eframe::egui::{RichText, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_mint, MonoTheme};
use crate::widgets::{caption, card_frame, divider, mono_switch, page_header, pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Home.accent(),
        Section::Home.glyph(),
        "Dictator",
        "Private local-first workspace for models, voice dictation, and Telegram bot control",
    );

    caption(ui, theme, "Setup & Status");
    card_frame(theme).show(ui, |ui| {
        let model_status = if state.config.model.is_empty() {
            format!("{} (no model chosen)", state.current_provider().title)
        } else {
            format!("{} / {}", state.current_provider().title, state.config.model)
        };
        setting_row(ui, theme, Some((Section::Model.accent(), Section::Model.glyph())), "AI Model", Some(&model_status), |ui| {
            if pill_button(ui, theme, "Configure", false, true).clicked() {
                state.section = Section::Model;
            }
        });
        divider(ui, theme);

        let bot_status = if state.bot_running {
            format!("Running as @{}", state.bot_username.as_deref().unwrap_or("bot"))
        } else if state.telegram.owner.is_some() {
            "Paired owner saved (idle)".into()
        } else {
            "Disconnected (uses @BotFather token)".into()
        };
        setting_row(ui, theme, Some((Section::Telegram.accent(), Section::Telegram.glyph())), "Telegram Bridge", Some(&bot_status), |ui| {
            if pill_button(ui, theme, "Open", false, true).clicked() {
                state.section = Section::Telegram;
            }
        });
        divider(ui, theme);

        let ram_text = format!(
            "{} MB free of {} MB ({:?} sandbox)",
            state.host_stats.available_mb, state.host_stats.total_mb, state.backend
        );
        setting_row(ui, theme, Some((Section::Computer.accent(), Section::Computer.glyph())), "Host Resources", Some(&ram_text), |ui| {
            if pill_button(ui, theme, "Inspect", false, true).clicked() {
                state.section = Section::Computer;
            }
        });
    });

    caption(ui, theme, "Appearance & Desktop");
    card_frame(theme).show(ui, |ui| {
        let mut theme_idx = match state.config.theme {
            ThemeMode::System => 0,
            ThemeMode::Dark => 1,
            ThemeMode::Light => 2,
        };
        setting_row(ui, theme, None, "Theme", Some("Monochrome light, dark, or system"), |ui| {
            if segmented_tabs(ui, theme, &["System", "Dark", "Light"], &mut theme_idx) {
                state.config.theme = match theme_idx {
                    1 => ThemeMode::Dark,
                    2 => ThemeMode::Light,
                    _ => ThemeMode::System,
                };
            }
        });
        divider(ui, theme);

        let mut lang_idx = match state.config.language {
            UiLanguage::En => 0,
            UiLanguage::Ru => 1,
        };
        setting_row(ui, theme, None, "Language", Some("Default transcription and interface locale"), |ui| {
            if segmented_tabs(ui, theme, &["EN", "RU"], &mut lang_idx) {
                state.config.language = if lang_idx == 1 { UiLanguage::Ru } else { UiLanguage::En };
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Keep running in background tray", Some("Closing the window keeps bot and proxy alive"), |ui| {
            mono_switch(ui, theme, &mut state.config.tray_only_on_close, true);
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Start assistant chat", Some("Send a test message through the local policy proxy"), |ui| {
            if pill_button(ui, theme, "Open Chat", false, true).clicked() {
                state.section = Section::Chat;
            }
        });
    });

    caption(ui, theme, "Privacy Guarantee");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Zero Telemetry Active").size(13.0).strong().color(accent_mint()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, "Security Audit", false, true).clicked() {
                    state.section = Section::Privacy;
                }
            });
        });
        ui.label(
            RichText::new("No analytics SDKs, no remote crash uploads, and no background network connections.")
                .size(11.5)
                .color(theme.muted),
        );
    });
}

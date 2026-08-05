use dictator_vault::SecretVault;
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_mint, MonoTheme};
use crate::widgets::{caption, card_frame, divider, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Secrets.accent(),
        Section::Secrets.glyph(),
        "Secrets",
        "Encrypted credential vault injected by host proxy and redacted from logs",
    );

    if !vault_unlock_card(ui, theme, state) {
        return;
    }

    caption(ui, theme, "Vault Status");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Vault unlocked in memory").size(13.0).strong().color(accent_mint()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, "Lock Vault", true, true).clicked() {
                    state.lock_vault();
                }
            });
        });
    });

    caption(ui, theme, "Add Secret");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.vault_secret_name)
                    .hint_text("UPPER_SNAKE_NAME")
                    .desired_width(180.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut *state.vault_secret_value)
                    .password(true)
                    .hint_text("Secret value")
                    .desired_width(240.0),
            );
            let valid = SecretVault::is_valid_name(state.vault_secret_name.trim())
                && !state.vault_secret_value.is_empty();
            if pill_button(ui, theme, "Save", false, valid).clicked() {
                let res = {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    guard
                        .as_ref()
                        .map(|v| v.set(state.vault_secret_name.trim(), state.vault_secret_value.as_str()))
                };
                match res {
                    Some(Ok(())) => {
                        state.vault_secret_name.clear();
                        state.vault_secret_value = Zeroizing::new(String::new());
                        state.notice = Some("Secret encrypted in vault".into());
                    }
                    Some(Err(err)) => state.error = Some(err.to_string()),
                    None => {}
                }
            }
        });
        note(ui, theme, "Names must match [A-Z_][A-Z0-9_]*. Model sandboxes never receive raw values.");
    });

    caption(ui, theme, "Stored Keys");
    let names = {
        let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map_or_else(Vec::new, |v| v.names())
    };
    card_frame(theme).show(ui, |ui| {
        if names.is_empty() {
            note(ui, theme, "No secrets stored yet.");
            return;
        }
        for (idx, name) in names.iter().enumerate() {
            if idx > 0 {
                divider(ui, theme);
            }
            setting_row(ui, theme, None, name, Some("Encrypted (hidden from model output)"), |ui| {
                if pill_button(ui, theme, "Delete", true, true).clicked() {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(v) = guard.as_ref() {
                        let _ = v.remove(name);
                    }
                    state.notice = Some(format!("Deleted {name}"));
                }
            });
        }
    });
}

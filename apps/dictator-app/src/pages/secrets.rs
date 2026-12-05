use dictator_vault::SecretVault;
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, inset_divider, note, page_header, pill_button, primary_pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Secrets.icon(),
        tr(lang, "Секреты", "Secrets"),
        tr(lang, "Шифрованное хранилище ключей с подстановкой только на уровне локального прокси", "Encrypted credential vault injected by host proxy and redacted from logs"),
    );

    if !vault_unlock_card(ui, theme, state) {
        return;
    }

    caption(ui, theme, tr(lang, "Состояние хранилища", "Vault Status"));
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(lang, "Хранилище разблокировано", "Vault unlocked in memory")).size(13.0).strong().color(theme.ok));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, tr(lang, "Заблокировать", "Lock Vault"), true, true).clicked() {
                    state.lock_vault();
                }
            });
        });
    });

    caption(ui, theme, tr(lang, "Добавить секрет", "Add Secret"));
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
                    .hint_text(tr(lang, "Значение ключа", "Secret value"))
                    .desired_width(240.0),
            );
            let valid = SecretVault::is_valid_name(state.vault_secret_name.trim())
                && !state.vault_secret_value.is_empty();
            if primary_pill_button(ui, theme, tr(lang, "Сохранить", "Save"), valid).clicked() {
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
                        state.notice = Some(tr(lang, "Секрет зашифрован", "Secret encrypted in vault").into());
                    }
                    Some(Err(err)) => state.error = Some(err.to_string()),
                    None => {}
                }
            }
        });
        note(ui, theme, tr(lang, "Имя в формате [A-Z_][A-Z0-9_]*. Песочница никогда не видит реальных ключей.", "Names must match [A-Z_][A-Z0-9_]*. Sandboxes never see raw values."));
    });

    caption(ui, theme, tr(lang, "Сохранённые ключи", "Stored Keys"));
    let names = {
        let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map_or_else(Vec::new, |v| v.names())
    };
    card_frame(theme).show(ui, |ui| {
        if names.is_empty() {
            note(ui, theme, tr(lang, "Секреты пока не добавлены.", "No secrets stored yet."));
            return;
        }
        for (idx, name) in names.iter().enumerate() {
            if idx > 0 {
                inset_divider(ui, theme, 36.0);
            }
            setting_row(
                ui,
                theme,
                Some(IconKind::Secrets),
                name,
                Some(tr(lang, "Зашифровано (вырезается из логов и ответов ИИ)", "Encrypted (redacted from model output)")),
                |ui| {
                    if pill_button(ui, theme, tr(lang, "Удалить", "Delete"), true, true).clicked() {
                        let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                        if let Some(v) = guard.as_ref() {
                            let _ = v.remove(name);
                        }
                        state.notice = Some(format!("Deleted {name}"));
                    }
                },
            );
        }
    });
}

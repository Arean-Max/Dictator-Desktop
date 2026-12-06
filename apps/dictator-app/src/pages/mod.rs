pub mod activity;
pub mod chat;
pub mod computer;
pub mod dictation;
pub mod home;
pub mod memory;
pub mod model;
pub mod plugins;
pub mod privacy;
pub mod secrets;
pub mod system;
pub mod telegram;
pub mod updates;

use dictator_core::LayoutMetrics;
use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{bold_text, card, page_column, pill_button, primary_pill_button, reg_text};

pub fn draw_active_page(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(theme.bg).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                page_column(ui, LayoutMetrics::CONTENT_WIDTH, |ui| {
                    draw_banner(ui, theme, state);
                    if !state.search_query.trim().is_empty() {
                        crate::search::draw(ui, theme, state);
                        ui.add_space(28.0);
                        return;
                    }
                    match state.section {
                        Section::Home => home::draw(ui, theme, state),
                        Section::Dictation => dictation::draw(ui, theme, state),
                        Section::Chat => chat::draw(ui, theme, state),
                        Section::Model => model::draw(ui, theme, state),
                        Section::Computer => computer::draw(ui, theme, state),
                        Section::Plugins => plugins::draw(ui, theme, state),
                        Section::Memory => memory::draw(ui, theme, state),
                        Section::Telegram => telegram::draw(ui, theme, state),
                        Section::System => system::draw(ui, theme, state),
                        Section::Secrets => secrets::draw(ui, theme, state),
                        Section::Privacy => privacy::draw(ui, theme, state),
                        Section::Updates => updates::draw(ui, theme, state),
                        Section::Activity => activity::draw(ui, theme, state),
                    }
                    ui.add_space(28.0);
                });
            });
        });
}

fn draw_banner(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let (msg, tint, is_err) = if let Some(err) = &state.error {
        (err.clone(), theme.danger, true)
    } else if let Some(note) = &state.notice {
        (note.clone(), theme.ok, false)
    } else {
        return;
    };
    ui.add_space(10.0);
    Frame::NONE
        .fill(tint.linear_multiply(0.14))
        .stroke(Stroke::new(1.0, tint))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(msg).size(12.5).color(theme.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, theme, tr(lang, "Скрыть", "Dismiss"), false, true).clicked() {
                        if is_err {
                            state.error = None;
                        } else {
                            state.notice = None;
                        }
                    }
                });
            });
        });
}

pub fn vault_unlock_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) -> bool {
    let unlocked = state.vault.read().unwrap_or_else(|e| e.into_inner()).is_some();
    if unlocked {
        return true;
    }
    let lang = state.config.language;
    card(ui, theme, |ui| {
        let heading = if state.vault_has_file {
            tr(lang, "Разблокировать зашифрованное хранилище", "Unlock Encrypted Secret Vault")
        } else {
            tr(lang, "Задать мастер-пароль хранилища", "Create Encrypted Vault Passphrase")
        };
        ui.label(bold_text(heading, 13.5, theme.text));
        ui.label(reg_text(
            tr(
                lang,
                "Секреты шифруются алгоритмом Argon2 + XChaCha20-Poly1305 (0600).",
                "Secrets are encrypted on disk with Argon2 + XChaCha20-Poly1305 (0600).",
            ),
            11.5,
            theme.muted,
        ));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut *state.vault_pass_input)
                        .password(true)
                        .hint_text(tr(lang, "Минимум 8 символов", "Minimum 8 characters"))
                        .desired_width(240.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter || primary_pill_button(ui, theme, tr(lang, "Открыть", "Unlock"), true).clicked() {
                state.unlock_vault();
            }
        });
        if let Some(err) = &state.vault_error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).size(11.5).color(theme.danger));
        }
    });
    false
}

use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_rose, MonoTheme};
use crate::widgets::{card_frame, note, page_header, pill_button};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Chat.accent(),
        Section::Chat.glyph(),
        "Assistant",
        &format!(
            "Routed through 127.0.0.1:{} ({})",
            state.proxy_port,
            if state.config.model.is_empty() {
                state.current_provider().title
            } else {
                state.config.model.clone()
            }
        ),
    );

    if let Some(err) = &state.chat_error {
        card_frame(theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(err).size(12.0).color(accent_rose()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, theme, "Check Model", false, true).clicked() {
                        state.section = Section::Model;
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    if state.chat_messages.is_empty() {
        card_frame(theme).show(ui, |ui| {
            ui.label(RichText::new("Ready for private local inference").size(13.5).strong().color(theme.text));
            note(ui, theme, "All prompts pass through the localhost proxy with automatic secret scrubbing and quota limits.");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for prompt in [
                    "Summarize system status briefly",
                    "List 3 ways to harden local agent sandboxes",
                ] {
                    if pill_button(ui, theme, prompt, false, !state.chat_busy).clicked() {
                        state.chat_input = prompt.into();
                        state.send_chat_message();
                    }
                }
            });
        });
    } else {
        for msg in &state.chat_messages {
            let is_user = msg.role == "user";
            let fill = if is_user { theme.active_row } else { theme.card };
            Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let who = if is_user { "You" } else { "Assistant" };
                    ui.label(RichText::new(who).size(11.0).strong().color(theme.muted));
                    ui.label(RichText::new(&msg.content).size(13.0).color(theme.text));
                });
            ui.add_space(6.0);
        }
    }

    if state.chat_busy {
        note(ui, theme, "Generating response from model...");
    }

    ui.add_space(8.0);
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            let submit = ui
                .add(
                    egui::TextEdit::singleline(&mut state.chat_input)
                        .hint_text("Message assistant...")
                        .desired_width(ui.available_width() - 140.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (submit || pill_button(ui, theme, "Send", false, !state.chat_busy && !state.chat_input.trim().is_empty()).clicked())
                && !state.chat_busy
            {
                state.send_chat_message();
            }
            if !state.chat_messages.is_empty() && pill_button(ui, theme, "Clear", true, !state.chat_busy).clicked() {
                state.chat_messages.clear();
                state.chat_error = None;
            }
        });
    });
}

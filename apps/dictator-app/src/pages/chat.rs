use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{card, note, page_header, pill_button, primary_pill_button};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Chat.icon(),
        tr(lang, "Ассистент", "Assistant"),
        &format!(
            "127.0.0.1:{} ({})",
            state.proxy_port,
            if state.config.model.is_empty() {
                state.current_provider().title
            } else {
                state.config.model.clone()
            }
        ),
    );

    if let Some(err) = &state.chat_error {
        card(ui, theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(err).size(12.0).color(theme.danger));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, theme, tr(lang, "Проверить модель", "Check Model"), false, true).clicked() {
                        state.section = Section::Model;
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    if state.chat_messages.is_empty() {
        card(ui, theme, |ui| {
            ui.label(RichText::new(tr(lang, "Локальный чат через политику безопасности", "Private local inference ready")).size(13.5).strong().color(theme.text));
            note(ui, theme, tr(lang, "Все запросы проходят через локальный прокси со скраббингом секретов и дневным лимитом.", "Prompts pass through the localhost proxy with secret scrubbing and quota limits."));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for prompt in [
                    tr(lang, "Кратко проверь статус системы", "Summarize system status briefly"),
                    tr(lang, "3 совета по защите песочницы", "List 3 ways to harden local sandboxes"),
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
            let fill = if is_user { theme.tile_bg } else { theme.card };
            Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let who = if is_user { tr(lang, "Вы", "You") } else { tr(lang, "Ассистент", "Assistant") };
                    ui.label(RichText::new(who).size(11.0).strong().color(theme.muted));
                    ui.label(RichText::new(&msg.content).size(13.0).color(theme.text));
                });
            ui.add_space(6.0);
        }
    }

    let queue_len = state.chat_pending_queue.len();
    if let Some(confirm) = state.chat_pending_queue.front().cloned() {
        card(ui, theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(lang, "Требуется подтверждение действия", "Action confirmation required")).size(12.5).strong().color(theme.text));
                if queue_len > 1 {
                    ui.label(RichText::new(format!("1 / {queue_len}")).size(11.5).strong().color(theme.muted));
                }
            });
            if let Some(warn) = &confirm.update_host_warning {
                ui.label(RichText::new(warn).size(11.5).color(theme.danger));
            }
            ui.label(RichText::new(&confirm.summary).size(12.0).color(theme.muted));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary_pill_button(ui, theme, tr(lang, "Разрешить", "Allow"), !state.chat_busy).clicked() {
                    state.approve_chat_tool(true);
                }
                if pill_button(ui, theme, tr(lang, "Отклонить", "Deny"), true, !state.chat_busy).clicked() {
                    state.approve_chat_tool(false);
                }
                if pill_button(ui, theme, tr(lang, "Никогда для инструмента", "Never"), true, !state.chat_busy).clicked() {
                    state.deny_chat_tool_never();
                }
            });
        });
        ui.add_space(6.0);
    }

    if state.chat_busy {
        note(ui, theme, tr(lang, "Агент выполняет задачу...", "Agent thinking and running tools..."));
    }

    ui.add_space(8.0);
    card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            let submit = ui
                .add(
                    egui::TextEdit::singleline(&mut state.chat_input)
                        .hint_text(tr(lang, "Сообщение ассистенту...", "Message assistant..."))
                        .desired_width(ui.available_width() - 140.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (submit || primary_pill_button(ui, theme, tr(lang, "Отправить", "Send"), !state.chat_busy && !state.chat_input.trim().is_empty()).clicked())
                && !state.chat_busy
            {
                state.send_chat_message();
            }
            if !state.chat_messages.is_empty() && pill_button(ui, theme, tr(lang, "Очистить", "Clear"), true, !state.chat_busy).clicked() {
                state.chat_messages.clear();
                state.chat_error = None;
            }
        });
    });
}

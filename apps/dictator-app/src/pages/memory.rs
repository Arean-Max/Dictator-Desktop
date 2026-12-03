use dictator_sandbox::MemoryKind;
use eframe::egui::{self, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Memory.accent(),
        Section::Memory.glyph(),
        "Memory",
        "Embedded SQLite long-term facts without Java or Python background daemons",
    );

    caption(ui, theme, "Remember New Fact");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for kind in [
                MemoryKind::Profile,
                MemoryKind::Preference,
                MemoryKind::Person,
                MemoryKind::Project,
                MemoryKind::Routine,
                MemoryKind::Fact,
            ] {
                let tag = if state.memory_kind == kind {
                    format!("[{}]", kind.as_str())
                } else {
                    kind.as_str().into()
                };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.memory_kind = kind;
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut state.memory_input)
                        .hint_text("e.g. Prefer short concise terminal explanations")
                        .desired_width(380.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || pill_button(ui, theme, "Save", false, !state.memory_input.trim().is_empty()).clicked())
                && !state.memory_input.trim().is_empty()
            {
                let content = state.memory_input.trim().to_string();
                let kind = state.memory_kind;
                if let Some(store) = &state.memory_store {
                    let _ = store.add_memory(kind, &content, "manual");
                }
                state.memory_input.clear();
                state.reload_memories();
            }
        });
    });

    caption(ui, theme, "Stored Memories");
    card_frame(theme).show(ui, |ui| {
        if state.memories.is_empty() {
            note(ui, theme, "No memories stored yet.");
            return;
        }
        let mut to_forget = None;
        for (idx, item) in state.memories.iter().enumerate() {
            if idx > 0 {
                divider(ui, theme);
            }
            let sub = format!("{}  |  source: {}", item.kind.as_str(), item.source);
            setting_row(ui, theme, None, &item.content, Some(&sub), |ui| {
                if pill_button(ui, theme, "Forget", true, true).clicked() {
                    to_forget = Some(item.id);
                }
            });
        }
        if let Some(id) = to_forget {
            if let Some(store) = &state.memory_store {
                let _ = store.forget_memory(id);
            }
            state.reload_memories();
        }
        divider(ui, theme);
        ui.horizontal(|ui| {
            if pill_button(ui, theme, "Clear All Memories", true, true).clicked() {
                if let Some(store) = &state.memory_store {
                    let _ = store.clear_memories();
                }
                state.reload_memories();
            }
        });
    });
}

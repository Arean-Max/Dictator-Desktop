use dictator_sandbox::MemoryKind;
use eframe::egui::{self, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card_frame, choice_tabs, inset_divider, note, page_header, pill_button,
    primary_pill_button, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Memory.icon(),
        tr(lang, "Память", "Memory"),
        tr(lang, "Встроенная база SQLite для фактов без Java и Python-демонов", "Embedded SQLite memory with zero JVM or Python background services"),
    );

    caption(ui, theme, tr(lang, "Запомнить факт", "Remember New Fact"));
    card_frame(theme).show(ui, |ui| {
        let kinds = [
            MemoryKind::Profile,
            MemoryKind::Preference,
            MemoryKind::Person,
            MemoryKind::Project,
            MemoryKind::Routine,
            MemoryKind::Fact,
        ];
        let mut kind_idx = kinds.iter().position(|k| *k == state.memory_kind).unwrap_or(5);
        let kind_labels = ["Profile", "Pref", "Person", "Project", "Routine", "Fact"];
        if choice_tabs(ui, theme, &kind_labels, &mut kind_idx) {
            state.memory_kind = kinds[kind_idx];
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut state.memory_input)
                        .hint_text(tr(lang, "Напр.: Отвечать кратко и без воды", "e.g. Prefer concise terminal replies"))
                        .desired_width(380.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || primary_pill_button(ui, theme, tr(lang, "Сохранить", "Save"), !state.memory_input.trim().is_empty()).clicked())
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

    caption(ui, theme, tr(lang, "Сохранённые записи", "Stored Memories"));
    card_frame(theme).show(ui, |ui| {
        if state.memories.is_empty() {
            note(ui, theme, tr(lang, "Пока ничего не сохранено.", "No memories stored yet."));
            return;
        }
        let mut to_forget = None;
        for (idx, item) in state.memories.iter().enumerate() {
            if idx > 0 {
                inset_divider(ui, theme, 36.0);
            }
            let sub = format!("{} · {}", item.kind.as_str(), item.source);
            setting_row(ui, theme, Some(IconKind::Memory), &item.content, Some(&sub), |ui| {
                if pill_button(ui, theme, tr(lang, "Забыть", "Forget"), true, true).clicked() {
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
        inset_divider(ui, theme, 0.0);
        ui.horizontal(|ui| {
            if pill_button(ui, theme, tr(lang, "Очистить всё", "Forget Everything"), true, true).clicked() {
                if let Some(store) = &state.memory_store {
                    let _ = store.clear_memories();
                }
                state.reload_memories();
            }
        });
    });
}

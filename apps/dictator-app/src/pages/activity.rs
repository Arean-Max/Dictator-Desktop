use eframe::egui::{self, RichText, Ui};

use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, note, page_header, pill_button, segmented_tabs};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Activity.icon(),
        tr(lang, "Активность", "Activity"),
        tr(lang, "Локальный аудит-журнал и история команд", "Redacted local audit log and execution history"),
    );
    draw_embedded(ui, theme, state);
}

pub fn draw_embedded(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let tabs = match lang {
            dictator_core::UiLanguage::Ru => ["База аудита", "Журнал событий"],
            dictator_core::UiLanguage::En => ["Audit Database", "Live Journal"],
        };
        segmented_tabs(ui, theme, &tabs, &mut state.activity_tab);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_button(ui, theme, tr(lang, "Очистить", "Clear"), true, true).clicked() {
                if state.activity_tab == 0 {
                    if let Some(store) = &state.memory_store {
                        let _ = store.clear_activity();
                    }
                    state.reload_activities();
                } else {
                    state.journal.clear();
                }
            }
        });
    });

    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(&mut state.activity_filter)
            .hint_text(tr(lang, "Фильтр событий...", "Filter activity entries..."))
            .desired_width(300.0),
    );

    caption(ui, theme, tr(lang, "События", "Events"));
    let q = state.activity_filter.trim().to_ascii_lowercase();
    card_frame(theme).show(ui, |ui| {
        if state.activity_tab == 0 {
            let filtered: Vec<_> = state
                .activities
                .iter()
                .filter(|a| {
                    q.is_empty()
                        || a.action.to_ascii_lowercase().contains(&q)
                        || a.detail.to_ascii_lowercase().contains(&q)
                })
                .collect();
            if filtered.is_empty() {
                note(ui, theme, tr(lang, "Записи активности отсутствуют.", "No recorded activity matches your filter."));
                return;
            }
            for (idx, entry) in filtered.iter().enumerate() {
                if idx > 0 {
                    divider(ui, theme);
                }
                let ok_color = if entry.outcome == "ok" { theme.ok } else { theme.danger };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&entry.action).size(12.0).strong().color(theme.text));
                    ui.label(RichText::new(&entry.outcome).size(11.5).color(ok_color));
                    ui.label(RichText::new(&entry.detail).size(12.0).color(theme.muted));
                });
            }
        } else {
            let lines = state.journal.snapshot();
            let filtered: Vec<_> = lines
                .iter()
                .filter(|l| q.is_empty() || l.to_ascii_lowercase().contains(&q))
                .collect();
            if filtered.is_empty() {
                note(ui, theme, tr(lang, "Журнал событий пуст.", "Live redacted journal is empty."));
                return;
            }
            for line in filtered.iter().rev() {
                ui.label(RichText::new(*line).monospace().size(11.5).color(theme.text));
            }
        }
    });
}

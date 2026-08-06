use eframe::egui::{self, RichText, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_mint, accent_rose, MonoTheme};
use crate::widgets::{caption, card_frame, divider, note, page_header, pill_button, segmented_tabs};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Activity.accent(),
        Section::Activity.glyph(),
        "Activity",
        "Redacted local audit log and execution history",
    );

    ui.horizontal(|ui| {
        segmented_tabs(ui, theme, &["Audit Database", "Live Journal"], &mut state.activity_tab);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_button(ui, theme, "Clear", true, true).clicked() {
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
            .hint_text("Filter activity entries...")
            .desired_width(300.0),
    );

    caption(ui, theme, "Events");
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
                note(ui, theme, "No recorded activity matches your filter.");
                return;
            }
            for (idx, entry) in filtered.iter().enumerate() {
                if idx > 0 {
                    divider(ui, theme);
                }
                let ok_color = if entry.outcome == "ok" { accent_mint() } else { accent_rose() };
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
                note(ui, theme, "Live redacted journal is empty.");
                return;
            }
            for line in filtered.iter().rev() {
                ui.label(RichText::new(*line).monospace().size(11.5).color(theme.text));
            }
        }
    });
}

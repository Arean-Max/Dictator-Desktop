use dictator_core::LayoutMetrics;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, RichText, Sense, Stroke, Ui,
    Vec2,
};

use crate::section::{search_sections, Section};
use crate::state::AppState;
use crate::theme::{accent_mint, accent_rose, MonoTheme};
use crate::widgets::{divider, icon_tile};

pub fn draw_sidebar(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let w = LayoutMetrics::SIDEBAR_WIDTH;
    egui::Panel::left("dictator_sidebar")
        .default_size(w)
        .min_size(w)
        .max_size(w)
        .resizable(false)
        .frame(
            Frame::NONE
                .fill(theme.sidebar_bg)
                .inner_margin(Margin::symmetric(10, 10)),
        )
        .show(ui, |ui| {
            draw_search_bar(ui, theme, state);
            ui.add_space(6.0);
            let list_height = (ui.available_height() - LayoutMetrics::SIDEBAR_STATUS_HEIGHT - 14.0).max(120.0);
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .show(ui, |ui| {
                    if !state.search_query.trim().is_empty() {
                        draw_search_results(ui, theme, state);
                    } else {
                        draw_grouped_sections(ui, theme, state);
                    }
                });
            ui.add_space(6.0);
            divider(ui, theme);
            ui.add_space(6.0);
            draw_status_trigger(ui, theme, state);
        });
}

fn draw_search_bar(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(15))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(20.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.search_query)
                        .hint_text("Search")
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width() - 22.0),
                );
                if !state.search_query.is_empty()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("x").size(12.0).color(theme.muted))
                                .frame(false),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                {
                    state.search_query.clear();
                }
            });
        });
}

fn draw_search_results(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let matches = search_sections(&state.search_query);
    if matches.is_empty() {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("No matching settings").size(12.0).color(theme.muted));
        });
        return;
    }
    for (sec, _) in matches {
        if sidebar_row(ui, theme, sec, state.section == sec, section_badge(state, sec)) {
            state.section = sec;
            state.search_query.clear();
        }
    }
}

fn draw_grouped_sections(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    for (label, sections) in Section::groups() {
        if let Some(title) = label {
            ui.add_space(10.0);
            ui.label(RichText::new(*title).size(11.0).strong().color(theme.muted));
            ui.add_space(4.0);
        }
        for &sec in *sections {
            if sidebar_row(ui, theme, sec, state.section == sec, section_badge(state, sec)) {
                state.section = sec;
            }
        }
    }
}

fn section_badge(state: &AppState, sec: Section) -> Option<(&'static str, Color32)> {
    match sec {
        Section::Dictation if state.capture.is_some() => Some(("REC", accent_rose())),
        Section::Telegram if state.bot_running => Some(("ON", accent_mint())),
        Section::Privacy if state.config.lockdown => Some(("LOCK", accent_rose())),
        _ => None,
    }
}

fn sidebar_row(
    ui: &mut Ui,
    theme: MonoTheme,
    sec: Section,
    active: bool,
    badge: Option<(&'static str, Color32)>,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 34.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if active {
        theme.active_row
    } else if resp.hovered() {
        theme.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);

    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    icon_tile(&mut row_ui, theme, sec.accent(), sec.glyph());
    row_ui.add_space(8.0);
    row_ui.label(
        RichText::new(sec.title())
            .size(13.0)
            .color(theme.text),
    );
    if let Some((tag, color)) = badge {
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(tag).size(10.5).strong().color(color));
        });
    }
    resp.clicked()
}

fn draw_status_trigger(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let size = Vec2::new(ui.available_width(), LayoutMetrics::SIDEBAR_STATUS_HEIGHT);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if state.status_panel_open {
        theme.active_row
    } else if resp.hovered() {
        theme.hover
    } else {
        theme.card
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, theme.border), egui::StrokeKind::Inside);

    let dot_color = if state.capture.is_some() {
        accent_rose()
    } else if state.proxy_port > 0 {
        accent_mint()
    } else {
        theme.muted
    };
    let dot_pos = egui::pos2(rect.left() + 14.0, rect.center().y);
    ui.painter().circle_filled(dot_pos, 4.5, dot_color);

    let model_text = if state.config.model.is_empty() {
        state.current_provider().title
    } else {
        state.config.model.clone()
    };
    let sub = format!("RAM {} MB  |  {:?}", state.host_stats.available_mb, state.backend);

    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.top() + 17.0),
        Align2::LEFT_CENTER,
        truncate_label(&model_text, 20),
        egui::FontId::proportional(12.5),
        theme.text,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.bottom() - 15.0),
        Align2::LEFT_CENTER,
        truncate_label(&sub, 24),
        egui::FontId::proportional(10.5),
        theme.muted,
    );

    if resp.clicked() {
        state.status_panel_open = !state.status_panel_open;
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{prefix}...")
}

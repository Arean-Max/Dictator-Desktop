use dictator_core::LayoutMetrics;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, RichText, Sense, Stroke,
    Ui, Vec2,
};

use crate::icons::{draw_icon, IconKind};
use crate::l10n::tr;
use crate::section::{search_sections, Section};
use crate::state::AppState;
use crate::theme::MonoTheme;

use crate::widgets::bold_text;

pub fn draw_sidebar(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let w = LayoutMetrics::SIDEBAR_WIDTH;
    let resp = egui::Panel::left("dictator_sidebar")
        .default_size(w)
        .min_size(w)
        .max_size(w)
        .resizable(false)
        .frame(
            Frame::NONE
                .fill(theme.sidebar_bg)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(10, 12)),
        )
        .show(ui, |ui| {
            draw_search_bar(ui, theme, state);
            ui.add_space(10.0);
            let list_height = (ui.available_height() - LayoutMetrics::SIDEBAR_STATUS_HEIGHT - 12.0).max(120.0);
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
            draw_status_trigger(ui, theme, state);
        });
    let panel_rect = resp.response.rect;
    ui.painter().line_segment(
        [
            egui::pos2(panel_rect.right() - 0.5, panel_rect.top()),
            egui::pos2(panel_rect.right() - 0.5, panel_rect.bottom()),
        ],
        Stroke::new(1.0, theme.border),
    );
}

fn draw_search_bar(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    Frame::NONE
        .fill(theme.tile_bg)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
            let mut row_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let show_clear = !state.search_query.is_empty();
            let edit_w = if show_clear {
                (rect.width() - 22.0).max(40.0)
            } else {
                rect.width()
            };
            let edit_resp = row_ui.add(
                egui::TextEdit::singleline(&mut state.search_query)
                    .frame(Frame::NONE)
                    .desired_width(edit_w),
            );
            if !edit_resp.has_focus() && state.search_query.is_empty() {
                let placeholder = tr(lang, "Поиск", "Search");
                let text_galley = ui.painter().layout_no_wrap(
                    placeholder.to_string(),
                    egui::FontId::proportional(12.5),
                    theme.muted,
                );
                let total_w = 14.0 + 5.0 + text_galley.size().x;
                let start_x = rect.center().x - total_w * 0.5;
                let icon_rect = Rect::from_min_size(
                    egui::pos2(start_x, rect.center().y - 6.5),
                    Vec2::splat(13.0),
                );
                draw_icon(ui.painter(), icon_rect, IconKind::Search, theme.muted);
                ui.painter().galley(
                    egui::pos2(start_x + 19.0, rect.center().y - text_galley.size().y * 0.5),
                    text_galley,
                    theme.muted,
                );
            }
            if show_clear
                && row_ui
                    .add(
                        egui::Button::new(RichText::new("x").size(12.0).color(theme.muted))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            {
                state.search_query.clear();
            }
        });
}

fn draw_search_results(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let matches = search_sections(&state.search_query, lang);
    if matches.is_empty() {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(tr(lang, "Ничего не найдено", "No matching settings"))
                    .size(12.0)
                    .color(theme.muted),
            );
        });
        return;
    }
    for (sec, _) in matches {
        if sidebar_row(ui, theme, state, sec, state.section == sec, section_badge(state, theme, sec)) {
            state.section = sec;
            state.search_query.clear();
        }
    }
}

fn draw_grouped_sections(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    for (label, sections) in Section::groups() {
        if let Some((ru, en)) = label {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(bold_text(tr(lang, ru, en), 11.5, theme.muted));
            });
            ui.add_space(4.0);
        }
        for &sec in *sections {
            if sidebar_row(ui, theme, state, sec, state.section == sec, section_badge(state, theme, sec)) {
                state.section = sec;
            }
        }
    }
}

fn section_badge(state: &AppState, theme: MonoTheme, sec: Section) -> Option<(&'static str, Color32)> {
    match sec {
        Section::Dictation if state.capture.is_some() => Some(("REC", theme.danger)),
        Section::Telegram if state.bot_running => Some(("ON", theme.ok)),
        Section::Privacy if state.config.lockdown => Some(("LOCK", theme.danger)),
        _ => None,
    }
}

fn sidebar_row(
    ui: &mut Ui,
    theme: MonoTheme,
    state: &AppState,
    sec: Section,
    active: bool,
    badge: Option<(&'static str, Color32)>,
) -> bool {
    let lang = state.config.language;
    let desired = Vec2::new(ui.available_width(), 32.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if active {
        theme.active_bg
    } else if resp.hovered() {
        theme.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);

    let fg = if active { theme.active_fg } else { theme.text };
    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 3.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let (icon_rect, _) = row_ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    if active {
        let inner = Rect::from_center_size(icon_rect.center(), Vec2::splat(15.0));
        draw_icon(row_ui.painter(), inner, sec.icon(), theme.active_fg);
    } else {
        row_ui.painter().rect_filled(icon_rect, CornerRadius::same(6), theme.active_bg);
        let inner = Rect::from_center_size(icon_rect.center(), Vec2::splat(13.0));
        draw_icon(row_ui.painter(), inner, sec.icon(), theme.active_fg);
    }
    row_ui.add_space(9.0);
    if active {
        row_ui.label(bold_text(sec.title(lang), 13.0, fg));
    } else {
        row_ui.label(RichText::new(sec.title(lang)).size(13.0).color(fg));
    }
    if let Some((tag, color)) = badge {
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let badge_fg = if active { fg } else { color };
            ui.label(bold_text(tag, 10.5, badge_fg));
        });
    }
    resp.clicked()
}

fn draw_status_trigger(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let size = Vec2::new(ui.available_width(), LayoutMetrics::SIDEBAR_STATUS_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

    let btn_center = egui::pos2(rect.right() - 20.0, rect.center().y);
    let btn_rect = Rect::from_center_size(btn_center, Vec2::splat(26.0));
    let btn_resp = ui.interact(btn_rect, egui::Id::unique("sidebar_toggle_agent"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    let card_resp = ui.interact(rect, egui::Id::unique("sidebar_open_panel"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    let fill = if state.status_panel_open || card_resp.hovered() {
        theme.hover
    } else {
        theme.card
    };
    ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, theme.border), egui::StrokeKind::Inside);

    let dot_color = if state.capture.is_some() {
        theme.danger
    } else if state.agent_running {
        theme.text
    } else {
        theme.muted
    };
    ui.painter().circle_filled(egui::pos2(rect.left() + 14.0, rect.center().y), 3.6, dot_color);

    let title = if state.agent_running {
        tr(lang, "Работает", "Running")
    } else {
        tr(lang, "Остановлен", "Stopped")
    };
    let sub = if state.bot_running {
        tr(lang, "Telegram подключён", "Telegram connected").to_string()
    } else if !state.config.model.is_empty() {
        state.config.model.clone()
    } else {
        state.current_provider().title
    };

    ui.painter().text(
        egui::pos2(rect.left() + 24.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::new(12.5, egui::FontFamily::Name("bold".into())),
        theme.text,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 24.0, rect.bottom() - 16.0),
        Align2::LEFT_CENTER,
        truncate_label(&sub, 19),
        egui::FontId::proportional(11.0),
        theme.muted,
    );

    let btn_bg = if btn_resp.hovered() { theme.active_bg } else { theme.tile_bg };
    let glyph_fg = if btn_resp.hovered() { theme.active_fg } else { theme.text };
    ui.painter().circle_filled(btn_center, 12.0, btn_bg);
    if state.agent_running {
        let sq = Rect::from_center_size(btn_center, Vec2::splat(7.5));
        ui.painter().rect_filled(sq, CornerRadius::same(1), glyph_fg);
    } else {
        let pts = vec![
            egui::pos2(btn_center.x - 3.0, btn_center.y - 4.5),
            egui::pos2(btn_center.x + 4.5, btn_center.y),
            egui::pos2(btn_center.x - 3.0, btn_center.y + 4.5),
        ];
        ui.painter().add(egui::Shape::convex_polygon(pts, glyph_fg, Stroke::NONE));
    }

    if btn_resp.clicked() {
        state.toggle_agent_running();
    } else if card_resp.clicked() {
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

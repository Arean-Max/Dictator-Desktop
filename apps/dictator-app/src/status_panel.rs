use dictator_core::{LayoutMetrics, ThemeMode};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, Frame, Margin, Rect, Sense,
    Stroke, Ui, Vec2,
};

use crate::dot_scope_view::paint_dot_scope;
use crate::icons::{draw_icon, IconKind};
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, ModalState};
use crate::theme::MonoTheme;
use crate::widgets::{bold_text, divider, reg_text};

pub fn draw_status_panel(ctx: &egui::Context, theme: MonoTheme, state: &mut AppState) {
    if !state.status_panel_open {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.status_panel_open = false;
        return;
    }

    let screen = ctx.content_rect();
    let pos = egui::pos2(
        screen.left() + 14.0,
        (screen.bottom() - 512.0).max(screen.top() + 14.0),
    );
    let surface = if theme.dark {
        Color32::from_rgb(28, 28, 30)
    } else {
        Color32::WHITE
    };

    let area_resp = egui::Area::new(egui::Id::unique("dictator_status_panel"))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(surface)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 2,
                    color: Color32::from_black_alpha(if theme.dark { 110 } else { 32 }),
                })
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(292.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    draw_panel_header(ui, theme, state);
                    ui.add_space(6.0);
                    draw_tile_grid(ui, theme, state);
                    ui.add_space(6.0);
                    divider(ui, theme);
                    ui.add_space(4.0);
                    draw_action_rows(ctx, ui, theme, state);
                });
        });
    ctx.move_to_top(area_resp.response.layer_id);
}

fn draw_panel_header(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.horizontal(|ui| {
        crate::icons::paint_neural_orb(ui, theme, state.anim_start.elapsed().as_secs_f32(), state.agent_running);
        ui.vertical(|ui| {
            ui.add_space(14.0);
            ui.label(bold_text("Dictator", 16.0, theme.text));
            let proxy_note = if state.agent_running && state.proxy_port > 0 {
                format!("{} · 127.0.0.1:{}", tr(lang, "Работает", "Running"), state.proxy_port)
            } else {
                tr(lang, "Остановлен", "Stopped").into()
            };
            ui.label(reg_text(&proxy_note, 11.5, theme.muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if ui
                .add(
                    egui::Button::new(reg_text("x", 13.0, theme.muted))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                state.status_panel_open = false;
            }
        });
    });

    if state.capture.is_some() {
        let now = std::time::Instant::now();
        let dt = now.duration_since(state.last_frame).as_secs_f32().clamp(0.004, 0.05);
        let loudness = state.capture.as_ref().map_or(0.0, |c| c.loudness());
        ui.add_space(6.0);
        paint_dot_scope(ui, theme, &mut state.dot_scope, dt, loudness);
    }
}

fn draw_tile_grid(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let model_val = if state.config.model.is_empty() {
        state.current_provider().title
    } else {
        state.config.model.clone()
    };
    let dict_val = if state.capture.is_some() {
        tr(lang, "Запись", "Recording")
    } else {
        tr(lang, "Готово", "Ready")
    };
    let bot_val = match &state.bot_username {
        Some(name) if state.bot_running => format!("@{name}"),
        _ => tr(lang, "Отключён", "Disconnected").into(),
    };
    let ram_val = format!("{} / {} MB", state.host_stats.available_mb, state.host_stats.total_mb);

    ui.columns(2, |cols| {
        if status_tile(&mut cols[0], theme, tr(lang, "Модель", "Model"), &model_val, theme.ok) {
            state.section = Section::Model;
            state.status_panel_open = false;
        }
        let dict_tint = if state.capture.is_some() { theme.danger } else { theme.muted };
        if status_tile(&mut cols[1], theme, tr(lang, "Диктовка", "Dictation"), dict_val, dict_tint) {
            state.toggle_dictation();
        }
    });
    ui.add_space(6.0);
    ui.columns(2, |cols| {
        let bot_tint = if state.bot_running { theme.ok } else { theme.muted };
        if status_tile(&mut cols[0], theme, "Telegram", &bot_val, bot_tint) {
            state.section = Section::Telegram;
            state.status_panel_open = false;
        }
        if status_tile(&mut cols[1], theme, tr(lang, "Свободно ОЗУ", "Free RAM"), &ram_val, theme.text) {
            state.section = Section::Computer;
            state.status_panel_open = false;
        }
    });
}

fn status_tile(ui: &mut Ui, theme: MonoTheme, label: &str, value: &str, dot: Color32) -> bool {
    let size = Vec2::new(ui.available_width(), LayoutMetrics::STATUS_TILE_HEIGHT);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if resp.hovered() { theme.hover } else { theme.card };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, theme.border), egui::StrokeKind::Inside);
    ui.painter().circle_filled(egui::pos2(rect.left() + 12.0, rect.top() + 15.0), 3.5, dot);
    ui.painter().text(
        egui::pos2(rect.left() + 21.0, rect.top() + 15.0),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.0),
        theme.muted,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, rect.bottom() - 16.0),
        Align2::LEFT_CENTER,
        truncate_val(value, 18),
        egui::FontId::new(12.5, FontFamily::Name("bold".into())),
        theme.text,
    );
    resp.clicked()
}

fn draw_action_rows(ctx: &egui::Context, ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let toggle_lbl = if state.agent_running {
        tr(lang, "Остановить агента", "Stop Agent")
    } else {
        tr(lang, "Запустить агента", "Start Agent")
    };
    if panel_row(ui, theme, IconKind::Power, toggle_lbl, false) {
        state.toggle_agent_running();
    }
    if panel_row(ui, theme, IconKind::Chat, tr(lang, "Открыть ассистента", "Open Assistant"), false) {
        state.section = Section::Chat;
        state.status_panel_open = false;
    }
    if panel_row(ui, theme, IconKind::HuggingFace, tr(lang, "Модели Hugging Face", "Hugging Face Hub"), false) {
        state.model_show_add = true;
        state.section = Section::Model;
        state.status_panel_open = false;
    }
    if panel_row(ui, theme, IconKind::Updates, tr(lang, "Проверить обновления", "Check for Updates"), false) {
        state.section = Section::Updates;
        state.status_panel_open = false;
        state.check_github_updates();
    }
    if panel_row(ui, theme, IconKind::Privacy, tr(lang, "Приватность и Lockdown", "Privacy & Lockdown"), false) {
        state.section = Section::Privacy;
        state.status_panel_open = false;
    }
    if panel_row(ui, theme, IconKind::Home, tr(lang, "О программе Dictator", "About Dictator"), false) {
        state.active_modal = Some(ModalState::About);
        state.status_panel_open = false;
    }
    let theme_label = match (lang, state.config.theme) {
        (dictator_core::UiLanguage::Ru, ThemeMode::Light) => "Тема: Светлая",
        (dictator_core::UiLanguage::Ru, ThemeMode::Dark) => "Тема: Тёмная",
        (dictator_core::UiLanguage::Ru, ThemeMode::System) => "Тема: Авто",
        (dictator_core::UiLanguage::En, ThemeMode::Light) => "Theme: Light",
        (dictator_core::UiLanguage::En, ThemeMode::Dark) => "Theme: Dark",
        (dictator_core::UiLanguage::En, ThemeMode::System) => "Theme: System",
    };
    if panel_row(ui, theme, IconKind::Theme, theme_label, false) {
        state.config.theme = match state.config.theme {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
            ThemeMode::System => ThemeMode::Light,
        };
    }
    if panel_row(ui, theme, IconKind::Power, tr(lang, "Выйти из Dictator", "Quit Dictator"), true) {
        state.hide_to_tray = true;
        state.stop_telegram_bot();
        state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn panel_row(ui: &mut Ui, theme: MonoTheme, icon: IconKind, title: &str, destructive: bool) -> bool {
    let row_h = LayoutMetrics::STATUS_ROW_HEIGHT.min(32.0);
    let size = Vec2::new(ui.available_width(), row_h);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), theme.hover);
    }
    let color = if destructive { theme.danger } else { theme.text };
    let icon_rect = Rect::from_center_size(egui::pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(14.0));
    draw_icon(ui.painter(), icon_rect, icon, color);
    ui.painter().text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        color,
    );
    resp.clicked()
}

fn truncate_val(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max.saturating_sub(3)).collect();
    format!("{head}...")
}

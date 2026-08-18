use dictator_core::{ThemeMode, UiLanguage};
use eframe::egui::{self, CornerRadius, CursorIcon, Frame, Margin, RichText, Stroke, Ui, Vec2};

use crate::icons::{paint_neural_orb, IconKind};
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, nav_row, note, pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    ui.add_space(16.0);
    draw_hero_card(ui, theme, state);

    let net = if state.config.internet_access {
        "with internet access"
    } else {
        "without internet"
    };
    note(
        ui,
        theme,
        &format!(
            "The agent runs in its own {:?} sandbox {net}. Secrets stay encrypted locally.",
            state.backend
        ),
    );

    caption(ui, theme, "Status");
    card_frame(theme).show(ui, |ui| {
        let tg_val = if state.bot_running {
            "Connected".to_string()
        } else if state.telegram.owner.is_some() {
            "Paired".to_string()
        } else {
            "Disconnected".to_string()
        };
        if nav_row(ui, theme, IconKind::Telegram, "Telegram", &tg_val) {
            state.section = Section::Telegram;
        }
        divider(ui, theme);

        let model_val = if state.config.model.is_empty() {
            state.current_provider().title
        } else {
            state.config.model.clone()
        };
        if nav_row(ui, theme, IconKind::Model, "AI Model", &model_val) {
            state.section = Section::Model;
        }
        divider(ui, theme);

        let req_val = format!("{} / {}", state.usage.used_today(), state.config.daily_limit);
        if nav_row(ui, theme, IconKind::Activity, "Requests today", &req_val) {
            state.section = Section::Model;
        }
        divider(ui, theme);

        let enabled_plugins = state.plugins.iter().filter(|p| p.enabled).count();
        if nav_row(ui, theme, IconKind::Plugins, "Plugins", &format!("{enabled_plugins} enabled")) {
            state.section = Section::Plugins;
        }
        divider(ui, theme);

        let mem_val = if state.memories.is_empty() {
            "None yet".to_string()
        } else {
            format!("{} saved", state.memories.len())
        };
        if nav_row(ui, theme, IconKind::Memory, "Memory", &mem_val) {
            state.section = Section::Memory;
        }
        divider(ui, theme);

        let sec_val = if state.vault.read().unwrap_or_else(|e| e.into_inner()).is_some() {
            "Unlocked"
        } else {
            "Locked"
        };
        if nav_row(ui, theme, IconKind::Secrets, "Secrets", sec_val) {
            state.section = Section::Secrets;
        }
    });

    caption(ui, theme, "Settings");
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Power),
            "Open at Login",
            Some("Starts at login and runs in the background"),
            |ui| {
                mono_switch(ui, theme, &mut state.config.launch_at_login, true);
            },
        );
        divider(ui, theme);

        setting_row(
            ui,
            theme,
            Some(IconKind::Tray),
            "Keep running in background",
            Some("Closing the window keeps bot and proxy alive"),
            |ui| {
                mono_switch(ui, theme, &mut state.config.tray_only_on_close, true);
            },
        );
        divider(ui, theme);

        let mut theme_idx = match state.config.theme {
            ThemeMode::System => 0,
            ThemeMode::Dark => 1,
            ThemeMode::Light => 2,
        };
        let mut lang_idx = match state.config.language {
            UiLanguage::En => 0,
            UiLanguage::Ru => 1,
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Theme),
            "Appearance & Language",
            Some("Monochrome theme mode and interface locale"),
            |ui| {
                if segmented_tabs(ui, theme, &["EN", "RU"], &mut lang_idx) {
                    state.config.language = if lang_idx == 1 { UiLanguage::Ru } else { UiLanguage::En };
                }
                ui.add_space(6.0);
                if segmented_tabs(ui, theme, &["System", "Dark", "Light"], &mut theme_idx) {
                    state.config.theme = match theme_idx {
                        1 => ThemeMode::Dark,
                        2 => ThemeMode::Light,
                        _ => ThemeMode::System,
                    };
                }
            },
        );
    });
}

fn draw_hero_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let elapsed = state.anim_start.elapsed().as_secs_f32();
    Frame::NONE
        .fill(theme.hero_card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::symmetric(16, 16))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                paint_neural_orb(ui, theme, elapsed, state.agent_running);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Dictator").size(24.0).strong().color(theme.text));
                    ui.add_space(6.0);
                    let status_text = if state.agent_running {
                        "Running"
                    } else {
                        "Stopped"
                    };
                    let dot_color = if state.agent_running { theme.ok } else { theme.muted };
                    Frame::NONE
                        .fill(theme.tile_bg)
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 3.6, dot_color);
                                ui.label(RichText::new(status_text).size(12.0).color(theme.text));
                            });
                        });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let more = ui
                        .add(
                            egui::Button::new(RichText::new("...").size(13.0).strong().color(theme.text))
                                .fill(theme.tile_bg)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(14))
                                .min_size(Vec2::splat(28.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if more.clicked() {
                        state.hero_menu_open = !state.hero_menu_open;
                    }
                    ui.add_space(6.0);
                    let btn_label = if state.agent_running { "Stop" } else { "Start" };
                    if pill_button(ui, theme, btn_label, false, true).clicked() {
                        state.toggle_agent_running();
                    }
                });
            });
        });

    if state.hero_menu_open {
        ui.add_space(6.0);
        card_frame(theme).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if pill_button(ui, theme, "Open Assistant", false, true).clicked() {
                    state.section = Section::Chat;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, "Probe AI Provider", false, true).clicked() {
                    let pid = state.config.provider.clone();
                    state.probe_provider(&pid);
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, "Unload Local Model", false, true).clicked() {
                    state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                    state.notice = Some("Unloaded idle model".into());
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, "Zero Telemetry Audit", false, true).clicked() {
                    state.section = Section::Privacy;
                    state.hero_menu_open = false;
                }
            });
        });
    }
}

use dictator_core::{ThemeMode, UiLanguage};
use eframe::egui::{self, CornerRadius, CursorIcon, Frame, Margin, Stroke, Ui, Vec2};

use crate::icons::{paint_neural_orb, IconKind};
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, choice_tabs, inset_divider, mono_switch, nav_row, note,
    pill_button, reg_text, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.add_space(16.0);
    draw_hero_card(ui, theme, state);

    let net = if state.config.internet_access {
        tr(lang, "с доступом в сеть", "with internet access")
    } else {
        tr(lang, "без доступа в сеть", "without internet")
    };
    note(
        ui,
        theme,
        &format!(
            "{} {:?} ({net}). {}",
            tr(lang, "Агент работает в изолированной песочнице", "The agent runs in its own sandbox:"),
            state.backend,
            tr(lang, "Ключи шифруются локально в SecretVault.", "Secrets stay encrypted locally.")
        ),
    );

    caption(ui, theme, tr(lang, "Статус", "Status"));
    card(ui, theme, |ui| {
        let tg_val = if state.bot_running {
            tr(lang, "Подключён", "Connected").to_string()
        } else if state.telegram.owner.is_some() {
            tr(lang, "Привязан", "Paired").to_string()
        } else {
            tr(lang, "Отключён", "Disconnected").to_string()
        };
        if nav_row(ui, theme, IconKind::Telegram, "Telegram", &tg_val) {
            state.section = Section::Telegram;
        }
        inset_divider(ui, theme, 36.0);

        let model_val = if state.config.model.is_empty() {
            state.current_provider().title
        } else {
            state.config.model.clone()
        };
        if nav_row(ui, theme, IconKind::KeyChip, tr(lang, "Модель ИИ", "AI Account"), &model_val) {
            state.section = Section::Model;
        }
        inset_divider(ui, theme, 36.0);

        let req_val = state.usage.used_today().to_string();
        if nav_row(ui, theme, IconKind::Gauge, tr(lang, "Запросов сегодня", "Requests today"), &req_val) {
            state.section = Section::Model;
        }
        inset_divider(ui, theme, 36.0);

        let enabled_plugins = state.plugins.iter().filter(|p| p.enabled).count();
        let plug_val = match lang {
            UiLanguage::Ru => format!("Установлено {enabled_plugins}"),
            UiLanguage::En => format!("{enabled_plugins} installed"),
        };
        if nav_row(ui, theme, IconKind::Plugins, tr(lang, "Плагины", "Plugins"), &plug_val) {
            state.section = Section::Plugins;
        }
    });

    caption(ui, theme, tr(lang, "Настройки", "Settings"));
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Power),
            tr(lang, "Запускать при входе", "Open at Login"),
            Some(tr(lang, "Запускается при входе и работает в фоне", "Starts at login and runs in the background")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.launch_at_login, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Sun),
            tr(lang, "Работать в фоне при закрытии", "Keep running in background"),
            Some(tr(lang, "Закрытие окна не останавливает прокси и бота", "Closing the window keeps bot and proxy alive")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.tray_only_on_close, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        let mut theme_idx = match state.config.theme {
            ThemeMode::Light => 0,
            ThemeMode::Dark => 1,
            ThemeMode::System => 2,
        };
        let mut lang_idx = match state.config.language {
            UiLanguage::Ru => 0,
            UiLanguage::En => 1,
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Theme),
            tr(lang, "Тема и язык", "Appearance & Language"),
            Some(tr(lang, "Монохромное оформление и язык интерфейса", "Monochrome theme and interface locale")),
            |ui| {
                let labels = match lang {
                    UiLanguage::Ru => ["Светлая", "Тёмная", "Авто"],
                    UiLanguage::En => ["Light", "Dark", "Auto"],
                };
                if choice_tabs(ui, theme, &labels, &mut theme_idx) {
                    state.config.theme = match theme_idx {
                        0 => ThemeMode::Light,
                        1 => ThemeMode::Dark,
                        _ => ThemeMode::System,
                    };
                }
                ui.add_space(6.0);
                if choice_tabs(ui, theme, &["RU", "EN"], &mut lang_idx) {
                    state.config.language = if lang_idx == 1 { UiLanguage::En } else { UiLanguage::Ru };
                }
            },
        );
    });
}

fn draw_hero_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let elapsed = state.anim_start.elapsed().as_secs_f32();
    Frame::NONE
        .fill(theme.hero_card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(88.0);
                paint_neural_orb(ui, theme, elapsed, state.agent_running);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    ui.label(bold_text("Dictator", 24.0, theme.text));
                    ui.add_space(6.0);
                    let status_text = if state.agent_running {
                        tr(lang, "Работает", "Running")
                    } else {
                        tr(lang, "Остановлен", "Stopped")
                    };
                    let dot_color = if state.agent_running { theme.text } else { theme.muted };
                    Frame::NONE
                        .fill(theme.tile_bg)
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 3.6, dot_color);
                                ui.label(bold_text(status_text, 12.0, theme.text));
                            });
                        });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let more = ui
                        .add(
                            egui::Button::new(bold_text("...", 13.0, theme.text))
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
                    let btn_label = if state.agent_running {
                        tr(lang, "Остановить", "Stop")
                    } else {
                        tr(lang, "Запустить", "Start")
                    };
                    if pill_button(ui, theme, btn_label, false, true).clicked() {
                        state.toggle_agent_running();
                    }
                });
            });
        });

    if state.hero_menu_open {
        ui.add_space(6.0);
        card(ui, theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                if pill_button(ui, theme, tr(lang, "Чат с ассистентом", "Open Assistant"), false, true).clicked() {
                    state.section = Section::Chat;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Приватность и Lockdown", "Privacy & Lockdown"), false, true).clicked() {
                    state.section = Section::Privacy;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Проверить ИИ", "Probe AI Provider"), false, true).clicked() {
                    let pid = state.config.provider.clone();
                    state.probe_provider(&pid);
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Выгрузить модель", "Unload Model"), false, true).clicked() {
                    state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                    state.notice = Some(tr(lang, "Локальная модель выгружена", "Unloaded idle model").into());
                    state.hero_menu_open = false;
                }
            });
            ui.label(reg_text(tr(lang, "Версия форка: 0.1.0 (zero-telemetry, MIT)", "Fork version: 0.1.0 (zero-telemetry, MIT)"), 11.0, theme.muted));
        });
    }
}

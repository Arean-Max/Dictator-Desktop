use dictator_core::{ThemeMode, UiLanguage};
use eframe::egui::{self, CornerRadius, CursorIcon, Frame, Margin, Stroke, Ui, Vec2};

use crate::icons::{paint_neural_orb_interactive, IconKind};
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, ModalState};
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, card, caption, choice_tabs, inset_divider, mono_switch, nav_row, note,
    pill_button, primary_pill_button, setting_row,
};

const TIPS_RU: [&str; 4] = [
    "Сделай выжимку непрочитанных сообщений и выдели главное.",
    "Напомни завтра в 9 позвонить Анне и проверь заметки.",
    "Найди нужный PDF в рабочей папке ~/work и перешли в Telegram.",
    "Зажми горячую клавишу на вкладке Диктовка, чтобы говорить голосом.",
];

const TIPS_EN: [&str; 4] = [
    "Summarize my unread chats and highlight action items.",
    "Remind me tomorrow at 9 to call Anna and review project notes.",
    "Find the latest PDF report in ~/work and summarize it.",
    "Hold your dictation hotkey anywhere once configured to speak text.",
];

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.add_space(16.0);
    draw_hero_card(ui, theme, state);

    let tip_text = match state.home_tip_idx {
        Some(idx) => {
            let list = if lang == UiLanguage::Ru { TIPS_RU } else { TIPS_EN };
            format!("\"{}\"", list[idx % list.len()])
        }
        None => tr(
            lang,
            "Потяните сферу или нажмите на неё, чтобы увидеть подсказку.",
            "Drag or click the neural orb for an example prompt.",
        )
        .to_string(),
    };
    note(ui, theme, &tip_text);

    let paired = state.telegram.owner.is_some();
    let has_model = !state.config.model.is_empty()
        || !state.current_provider().is_local
        || state.provider_probes.get(&state.config.provider).is_some_and(|p| !p.1.is_empty());
    if state.show_setup_checklist || (!paired && !has_model) {
        draw_setup_journey(ui, theme, state, paired, has_model);
    }

    let net = if state.config.internet_access {
        tr(lang, "с доступом в сеть", "with internet access")
    } else {
        tr(lang, "без доступа в сеть", "without internet")
    };
    let runtime_desc = if state.config.is_remote_backend() {
        format!(
            "{} SSH:{} ({})",
            tr(lang, "Удалённый агент работает через", "Agent runs over Remote"),
            state.config.remote_agent_port,
            tr(lang, "ключ модели и политика остаются на этом ПК", "model keys and policy stay local")
        )
    } else {
        format!(
            "{} {:?} ({net}).",
            tr(lang, "Агент работает в изолированной песочнице", "The agent runs in its own sandbox:"),
            state.backend
        )
    };
    note(
        ui,
        theme,
        &format!(
            "{runtime_desc} {}",
            tr(lang, "Ключи шифруются локально в SecretVault.", "Secrets stay encrypted locally.")
        ),
    );
    if state.config.lockdown {
        let lines = dictator_core::lockdown_disabled_summary(state.config.is_remote_backend(), lang);
        note(ui, theme, &format!("Lockdown: {}", lines.join("; ")));
    }

    caption(ui, theme, tr(lang, "Статус", "Status"));
    card(ui, theme, |ui| {
        let tg_val = if state.bot_running {
            tr(lang, "Подключён", "Connected").to_string()
        } else if paired {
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

        let req_val = if state.config.daily_limit > 0 {
            format!("{} / {}", state.usage.used_today(), state.config.daily_limit)
        } else {
            state.usage.used_today().to_string()
        };
        if nav_row(ui, theme, IconKind::Gauge, tr(lang, "Запросов сегодня", "Requests today"), &req_val) {
            state.section = Section::Model;
        }
        inset_divider(ui, theme, 36.0);

        let enabled_plugins = state.plugins.iter().filter(|p| p.enabled).count()
            + state.mcp_servers.iter().filter(|m| m.enabled).count();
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
            tr(lang, "Не давать ПК засыпать", "Keep computer awake"),
            Some(tr(lang, "Блокирует переход в сон при активном агенте", "Prevents idle sleep while display may turn off")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.keep_awake, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Tray),
            tr(lang, "Работать в фоне при закрытии", "Keep in background tray"),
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

fn draw_setup_journey(
    ui: &mut Ui,
    theme: MonoTheme,
    state: &mut AppState,
    paired: bool,
    has_model: bool,
) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Настройте вашего агента", "Set up your agent"));
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Telegram),
            tr(lang, "1. Подключить Telegram", "1. Connect Telegram"),
            Some(if state.bot_running {
                tr(lang, "Бот подключён и ожидает привязки владельца", "Bot active and waiting for /pair")
            } else if paired {
                tr(lang, "Владелец привязан", "Owner paired")
            } else {
                tr(lang, "Изолированный мост @BotFather без доступа к сессии", "Isolated @BotFather token without session risk")
            }),
            |ui| {
                if paired {
                    ui.label(bold_text(tr(lang, "Готово", "Done"), 12.0, theme.ok));
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.section = Section::Telegram;
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Model),
            tr(lang, "2. Выбрать ИИ для работы", "2. Choose the AI it thinks with"),
            Some(if has_model {
                tr(lang, "Модель выбрана и готова к ответам", "Model selected and ready")
            } else {
                tr(lang, "Скачайте GGUF из Hugging Face или подключите Ollama / API", "Pull Hugging Face GGUF or connect Ollama / API")
            }),
            |ui| {
                if has_model {
                    ui.label(bold_text(tr(lang, "Готово", "Done"), 12.0, theme.ok));
                } else if primary_pill_button(ui, theme, tr(lang, "Выбрать", "Choose"), true).clicked() {
                    state.section = Section::Model;
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Computer),
            tr(lang, "3. Подготовка среды песочницы", "3. Agent sandbox workspace"),
            Some(tr(lang, "Локальная изоляция и память SQLite готовы", "Sandbox driver and SQLite memory ready")),
            |ui| {
                ui.label(bold_text(tr(lang, "Готово", "Ready"), 12.0, theme.ok));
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
        .corner_radius(CornerRadius::same(15))
        .inner_margin(Margin::symmetric(16, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(78.0);
                let orb_resp = paint_neural_orb_interactive(
                    ui,
                    theme,
                    elapsed,
                    state.agent_running,
                    &mut state.orb_spin,
                );
                if orb_resp.clicked() || orb_resp.drag_stopped() {
                    let next = state.home_tip_idx.map_or(0, |i| (i + 1) % TIPS_RU.len());
                    state.home_tip_idx = Some(next);
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(bold_text("Dictator", 22.0, theme.text));
                    ui.add_space(5.0);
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
                if pill_button(ui, theme, tr(lang, "Ассистент", "Open Assistant"), false, true).clicked() {
                    state.section = Section::Chat;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Приватность", "Privacy"), false, true).clicked() {
                    state.section = Section::Privacy;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Чеклист настройки", "Setup Guide"), false, true).clicked() {
                    state.show_setup_checklist = !state.show_setup_checklist;
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Проверить ИИ", "Probe AI"), false, true).clicked() {
                    let pid = state.config.provider.clone();
                    state.probe_provider(&pid);
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Выгрузить ОЗУ", "Unload RAM"), false, true).clicked() {
                    state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                    state.notice = Some(tr(lang, "Локальная модель выгружена", "Unloaded idle model").into());
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "О программе", "About Dictator"), false, true).clicked() {
                    state.active_modal = Some(ModalState::About);
                    state.hero_menu_open = false;
                }
                if pill_button(ui, theme, tr(lang, "Сбросить память", "Reset Memory"), true, true).clicked() {
                    state.active_modal = Some(ModalState::ConfirmResetMemory);
                    state.hero_menu_open = false;
                }
                if state.telegram.owner.is_some()
                    && pill_button(ui, theme, tr(lang, "Отключить Telegram", "Disconnect Telegram"), true, true).clicked()
                {
                    state.active_modal = Some(ModalState::ConfirmDisconnectTelegram);
                    state.hero_menu_open = false;
                }
            });
        });
    }
}

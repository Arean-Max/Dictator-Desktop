use dictator_guard::ssrf::is_local_ai_endpoint;
use eframe::egui::{self, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, CustomMcpServer};
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, primary_pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Plugins.icon(),
        tr(lang, "Плагины", "Plugins"),
        tr(lang, "Новые возможности агента. Подключайте локальные инструменты и MCP.", "Agent capabilities, local services, and MCP endpoints."),
    );

    let apps_n = state.plugins.iter().filter(|p| p.kind == "App").count();
    let srv_n = state.plugins.iter().filter(|p| p.kind == "Service").count();
    let add_n = state.plugins.iter().filter(|p| p.kind == "Add-on").count();
    let tabs = match lang {
        dictator_core::UiLanguage::Ru => [
            "Для вас".into(),
            format!("Приложения · {apps_n}"),
            format!("Сервисы · {srv_n}"),
            format!("Дополнения · {add_n}"),
        ],
        dictator_core::UiLanguage::En => [
            "For You".into(),
            format!("Apps · {apps_n}"),
            format!("Services · {srv_n}"),
            format!("Add-ons · {add_n}"),
        ],
    };
    let tab_refs: [&str; 4] = [&tabs[0], &tabs[1], &tabs[2], &tabs[3]];
    segmented_tabs(ui, theme, &tab_refs, &mut state.plugins_tab);

    let filter = match state.plugins_tab {
        1 => Some("App"),
        2 => Some("Service"),
        3 => Some("Add-on"),
        _ => None,
    };

    caption(ui, theme, tr(lang, "Встроенные модули", "Built-in Capabilities"));
    card_frame(theme).show(ui, |ui| {
        let mut count = 0usize;
        let mut plugin_dirty = false;
        for plugin in &mut state.plugins {
            if let Some(kind) = filter
                && plugin.kind != kind
            {
                continue;
            }
            if count > 0 {
                divider(ui, theme);
            }
            count += 1;
            let icon = match plugin.id {
                "terminal" => IconKind::Terminal,
                "hf-hub" => IconKind::Model,
                "whisper-local" => IconKind::Dictation,
                "telegram-bot" => IconKind::Telegram,
                "sqlite-memory" => IconKind::Memory,
                _ => IconKind::Plugins,
            };
            setting_row(ui, theme, Some(icon), plugin.title, Some(plugin.summary), |ui| {
                if mono_switch(ui, theme, &mut plugin.enabled, true).changed() {
                    plugin_dirty = true;
                }
            });
        }
        if plugin_dirty {
            state.save_plugin_flags();
        }
    });

    caption(ui, theme, tr(lang, "Подключения", "Connections"));
    card_frame(theme).show(ui, |ui| {
        let hf_ready = state.local_models.iter().any(|m| !m.is_speech);
        let tg_ready = state.bot_running || state.telegram.owner.is_some();
        setting_row(
            ui,
            theme,
            Some(IconKind::Model),
            "Hugging Face Hub",
            Some(tr(lang, "Каталог и скачивание квантованных моделей GGUF", "Browse and verify GGUF weights locally")),
            |ui| {
                if hf_ready {
                    if pill_button(ui, theme, tr(lang, "✓ Подключено", "✓ Ready"), false, true).clicked() {
                        state.section = Section::Model;
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.model_show_add = true;
                    state.section = Section::Model;
                }
            },
        );
        divider(ui, theme);

        setting_row(
            ui,
            theme,
            Some(IconKind::Telegram),
            "Telegram Bot API",
            Some(tr(lang, "Изолированный токен @BotFather без риска для аккаунта", "Session-safe @BotFather remote control")),
            |ui| {
                if tg_ready {
                    if pill_button(ui, theme, tr(lang, "✓ Подключено", "✓ Connected"), false, true).clicked() {
                        state.section = Section::Telegram;
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.section = Section::Telegram;
                }
            },
        );
    });

    caption(ui, theme, tr(lang, "Локальные MCP-серверы", "Custom Local MCP Endpoints"));
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_name_input)
                    .hint_text(tr(lang, "Имя (напр. git)", "Name (e.g. git)"))
                    .desired_width(130.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_url_input)
                    .hint_text("http://127.0.0.1:9000/mcp")
                    .desired_width(250.0),
            );
            if primary_pill_button(
                ui,
                theme,
                tr(lang, "Добавить", "Add"),
                !state.mcp_name_input.trim().is_empty() && !state.mcp_url_input.trim().is_empty(),
            )
            .clicked()
            {
                let url = state.mcp_url_input.trim().to_string();
                if is_local_ai_endpoint(&url) {
                    state.mcp_servers.push(CustomMcpServer {
                        name: state.mcp_name_input.trim().to_string(),
                        url,
                        enabled: true,
                    });
                    state.mcp_name_input.clear();
                    state.mcp_url_input.clear();
                    state.save_mcp_servers();
                } else {
                    state.error = Some(tr(lang, "MCP URL должен указывать на локальный хост", "MCP URL must point to a local host").into());
                }
            }
        });
        divider(ui, theme);

        if state.mcp_servers.is_empty() {
            note(ui, theme, tr(lang, "Сторонние MCP-серверы не добавлены. Stdio MCP доступен через `dictator mcp`.", "No custom MCP servers added. Built-in stdio MCP runs via `dictator mcp`."));
        } else {
            let mut remove_idx = None;
            let mut dirty = false;
            for (idx, srv) in state.mcp_servers.iter_mut().enumerate() {
                if idx > 0 {
                    divider(ui, theme);
                }
                setting_row(ui, theme, None, &srv.name, Some(&srv.url), |ui| {
                    if pill_button(ui, theme, tr(lang, "Удалить", "Remove"), true, true).clicked() {
                        remove_idx = Some(idx);
                    }
                    if mono_switch(ui, theme, &mut srv.enabled, true).changed() {
                        dirty = true;
                    }
                });
            }
            if let Some(idx) = remove_idx {
                state.mcp_servers.remove(idx);
                dirty = true;
            }
            if dirty {
                state.save_mcp_servers();
            }
        }
    });
}

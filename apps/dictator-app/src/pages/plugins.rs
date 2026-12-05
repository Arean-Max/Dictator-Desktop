use dictator_guard::ssrf::is_local_ai_endpoint;
use eframe::egui::{self, CornerRadius, Frame, Margin, Sense, Stroke, Ui, Vec2};

use crate::icons::{draw_icon, IconKind};
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, CustomMcpServer};
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, inset_divider, mono_switch, note, page_header, pill_button,
    primary_pill_button, reg_text, segmented_tabs, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Plugins.icon(),
        tr(lang, "Плагины", "Plugins"),
        tr(lang, "Новые возможности агента. Или попросите его что-то подключить в Telegram.", "Agent capabilities, local services, and MCP endpoints."),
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

    ui.add_space(10.0);
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                draw_icon(ui.painter(), icon_rect, IconKind::Search, theme.muted);
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.plugins_query)
                        .hint_text(tr(lang, "Поиск приложений, сервисов и дополнений", "Search apps, services, and add-ons"))
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width() - 8.0),
                );
            });
        });

    let filter = match state.plugins_tab {
        1 => Some("App"),
        2 => Some("Service"),
        3 => Some("Add-on"),
        _ => None,
    };
    let q = state.plugins_query.trim().to_lowercase();

    caption(ui, theme, tr(lang, "На этом компьютере", "On This Computer"));
    card(ui, theme, |ui| {
        let mut count = 0usize;
        let mut plugin_dirty = false;
        for plugin in &mut state.plugins {
            if let Some(kind) = filter
                && plugin.kind != kind
            {
                continue;
            }
            let (title, summary) = plugin_l10n(lang, plugin.id, plugin.title, plugin.summary);
            if !q.is_empty()
                && !title.to_lowercase().contains(&q)
                && !summary.to_lowercase().contains(&q)
                && !plugin.title.to_lowercase().contains(&q)
            {
                continue;
            }
            if count > 0 {
                inset_divider(ui, theme, 36.0);
            }
            count += 1;
            let icon = match plugin.id {
                "terminal" => IconKind::Terminal,
                "hf-hub" => IconKind::HuggingFace,
                "whisper-local" => IconKind::Dictation,
                "telegram-bot" => IconKind::Telegram,
                "sqlite-memory" => IconKind::Memory,
                _ => IconKind::Plugins,
            };
            setting_row(ui, theme, Some(icon), title, Some(summary), |ui| {
                if mono_switch(ui, theme, &mut plugin.enabled, true).changed() {
                    plugin_dirty = true;
                }
            });
        }
        if count == 0 {
            note(ui, theme, tr(lang, "Ничего не найдено.", "No matching plugins."));
        }
        if plugin_dirty {
            state.save_plugin_flags();
        }
    });

    caption(ui, theme, tr(lang, "Онлайн-приложения", "Connected Apps"));
    card(ui, theme, |ui| {
        let hf_ready = state.local_models.iter().any(|m| !m.is_speech);
        let tg_ready = state.bot_running || state.telegram.owner.is_some();
        setting_row(
            ui,
            theme,
            Some(IconKind::HuggingFace),
            "Hugging Face Hub",
            Some(tr(lang, "Каталог и скачивание квантованных моделей GGUF", "Browse and verify GGUF weights locally")),
            |ui| {
                if hf_ready {
                    if pill_button(ui, theme, tr(lang, "✓ Подключено", "✓ Connected"), false, true).clicked() {
                        state.section = Section::Model;
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.model_show_add = true;
                    state.section = Section::Model;
                }
            },
        );
        inset_divider(ui, theme, 36.0);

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

        for (slug, title, sub, icon) in [
            ("notion", "Notion", tr(lang, "Страницы и базы данных (через локальный MCP)", "Pages and databases via local MCP"), IconKind::Notion),
            ("linear", "Linear", tr(lang, "Задачи, проекты и циклы (через локальный MCP)", "Issues, projects, and cycles via local MCP"), IconKind::Linear),
            ("github", "GitHub", tr(lang, "Репозитории, PR и issues (через локальный MCP)", "Repositories, PRs, and issues via local MCP"), IconKind::GitHub),
        ] {
            if !q.is_empty() && !title.to_lowercase().contains(&q) && !sub.to_lowercase().contains(&q) {
                continue;
            }
            inset_divider(ui, theme, 36.0);
            let linked = state.mcp_servers.iter().any(|m| m.name.eq_ignore_ascii_case(slug) && m.enabled);
            setting_row(ui, theme, Some(icon), title, Some(sub), |ui| {
                if linked {
                    if pill_button(ui, theme, tr(lang, "✓ Подключено", "✓ Connected"), false, true).clicked() {
                        state.plugins_connect_id = None;
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.mcp_name_input = slug.to_string();
                    state.mcp_url_input = format!("http://127.0.0.1:9000/{slug}/mcp");
                    state.plugins_connect_id = Some(slug.to_string());
                }
            });
        }
    });

    caption(ui, theme, tr(lang, "Локальные MCP-серверы", "Custom Local MCP Endpoints"));
    card(ui, theme, |ui| {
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
                    state.plugins_connect_id = None;
                    state.save_mcp_servers();
                } else {
                    state.error = Some(tr(lang, "MCP URL должен указывать на локальный хост", "MCP URL must point to a local host").into());
                }
            }
        });
        inset_divider(ui, theme, 0.0);

        if state.mcp_servers.is_empty() {
            ui.label(reg_text(tr(lang, "Сторонние MCP-серверы не добавлены. Stdio MCP доступен через `dictator mcp`.", "No custom MCP servers added. Built-in stdio MCP runs via `dictator mcp`."), 11.5, theme.muted));
        } else {
            let mut remove_idx = None;
            let mut dirty = false;
            for (idx, srv) in state.mcp_servers.iter_mut().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 0.0);
                }
                setting_row(ui, theme, None, &srv.name, Some(&srv.url), |ui| {
                    if mono_switch(ui, theme, &mut srv.enabled, true).changed() {
                        dirty = true;
                    }
                    ui.add_space(6.0);
                    if pill_button(ui, theme, tr(lang, "Удалить", "Remove"), true, true).clicked() {
                        remove_idx = Some(idx);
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
        let _ = bold_text("", 12.0, theme.text);
    });
}

fn plugin_l10n<'a>(
    lang: dictator_core::UiLanguage,
    id: &str,
    en_title: &'a str,
    en_sum: &'a str,
) -> (&'a str, &'a str) {
    if lang == dictator_core::UiLanguage::En {
        return (en_title, en_sum);
    }
    match id {
        "terminal" => ("Запуск сборок и тестов", "Изолированные команды оболочки в песочнице"),
        "hf-hub" => ("Hugging Face GGUF", "Поиск и загрузка квантованных моделей с проверкой SHA-256"),
        "whisper-local" => ("Локальный Whisper", "Офлайн-распознавание речи без отправки в облако"),
        "telegram-bot" => ("Telegram Bot API", "Безопасный мост с привязкой владельца через @BotFather"),
        "sqlite-memory" => ("Встроенная память SQLite", "Мгновенная память без JVM и Python-демонов"),
        "mcp-bridge" => ("Локальный MCP-сокет", "Подключение локальных инструментов по JSON-RPC"),
        _ => (en_title, en_sum),
    }
}

use std::collections::BTreeMap;

use dictator_guard::ssrf::is_local_ai_endpoint;
use dictator_guard::{format_command_line, parse_quoted_command_line, validate_mcp_env};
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

    let show_apps = matches!(state.plugins_tab, 0 | 1);
    let show_mcp = matches!(state.plugins_tab, 0 | 3);

    if show_apps {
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

        for (slug, title, sub, icon, cmd_hint) in [
            ("notion", "Notion", tr(lang, "Страницы и базы данных (MCP)", "Pages and databases via MCP"), IconKind::Notion, "npx -y @notionhq/notion-mcp-server"),
            ("linear", "Linear", tr(lang, "Задачи, проекты и циклы (MCP)", "Issues, projects, and cycles via MCP"), IconKind::Linear, "npx -y @linear/mcp-server"),
            ("github", "GitHub", tr(lang, "Репозитории, PR и issues (MCP)", "Repositories, PRs, and issues via MCP"), IconKind::GitHub, "npx -y @modelcontextprotocol/server-github"),
            ("figma", "Figma", tr(lang, "Макеты и компоненты Figma (MCP)", "Figma design frames and components via MCP"), IconKind::Figma, "http://127.0.0.1:3845/mcp"),
            ("discord", "Discord", tr(lang, "Каналы и сообщения сервера", "Channels and server messages"), IconKind::Discord, "npx -y mcp-discord"),
            ("vercel", "Vercel", tr(lang, "Деплои и проекты хостинга", "Deployments and hosting logs"), IconKind::Vercel, "npx -y @vercel/mcp"),
            ("supabase", "Supabase", tr(lang, "База данных, SQL и миграции", "Postgres, SQL, and migrations"), IconKind::Supabase, "npx -y @supabase/mcp-server-supabase"),
            ("gmail", "Gmail", tr(lang, "Почта и черновики писем", "Inbox search and email drafts"), IconKind::Gmail, "npx -y @gongrzhe/server-gmail-autoauth-mcp"),
            ("cloudflare", "Cloudflare", tr(lang, "Workers, DNS и KV", "Workers, DNS, and KV storage"), IconKind::Cloudflare, "npx -y @cloudflare/mcp-server-cloudflare"),
            ("todoist", "Todoist", tr(lang, "Списки задач и напоминания", "Tasks, projects, and reminders"), IconKind::Todoist, "npx -y @abhiz123/todoist-mcp-server"),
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
                    if cmd_hint.starts_with("http") {
                        state.mcp_url_input = cmd_hint.to_string();
                        state.mcp_command_input.clear();
                    } else {
                        state.mcp_url_input.clear();
                        state.mcp_command_input = cmd_hint.to_string();
                    }
                    state.plugins_connect_id = Some(slug.to_string());
                }
            });
        }
        });
    }

    if show_mcp {
        caption(ui, theme, tr(lang, "MCP-серверы (stdio и локальный HTTP)", "MCP Servers (Stdio & Local HTTP)"));
        card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_name_input)
                    .hint_text(tr(lang, "Имя (напр. github)", "Name (e.g. github)"))
                    .desired_width(110.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_url_input)
                    .hint_text("http://127.0.0.1:9000/mcp")
                    .desired_width(165.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_command_input)
                    .hint_text("npx -y @modelcontextprotocol/server-...")
                    .desired_width(175.0),
            );
            let ready = !state.mcp_name_input.trim().is_empty()
                && (!state.mcp_url_input.trim().is_empty() || !state.mcp_command_input.trim().is_empty());
            if primary_pill_button(ui, theme, tr(lang, "Добавить", "Add"), ready).clicked() {
                let url = state.mcp_url_input.trim().to_string();
                let cmd_raw = state.mcp_command_input.trim().to_string();
                if !url.is_empty() && !is_local_ai_endpoint(&url) {
                    state.error = Some(tr(lang, "HTTP MCP URL должен указывать на локальный хост", "HTTP MCP URL must point to a local host").into());
                } else {
                    let parsed_cmd = if cmd_raw.is_empty() {
                        Ok((String::new(), Vec::new()))
                    } else {
                        parse_quoted_command_line(&cmd_raw)
                    };
                    let mut parsed_env = BTreeMap::new();
                    let mut env_err = None;
                    for pair in state.mcp_env_input.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        if let Some((k, v)) = pair.split_once('=') {
                            parsed_env.insert(k.trim().to_string(), v.trim().to_string());
                        } else {
                            env_err = Some(format!("Use NAME=value in Env: {pair}"));
                            break;
                        }
                    }
                    let secret_names: Vec<String> = state
                        .mcp_secrets_input
                        .split(',')
                        .map(|s| s.trim().to_ascii_uppercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let env_pairs: Vec<(String, String)> =
                        parsed_env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                    if let Some(err) = env_err {
                        state.error = Some(err);
                    } else if let Err(err) = validate_mcp_env(&env_pairs, &secret_names) {
                        state.error = Some(err);
                    } else if let Err(err) = parsed_cmd {
                        state.error = Some(err);
                    } else if let Ok((command, args)) = parsed_cmd {
                        state.mcp_servers.push(CustomMcpServer {
                            name: state.mcp_name_input.trim().to_string(),
                            url,
                            command,
                            args,
                            env: parsed_env,
                            secrets: secret_names,
                            enabled: true,
                        });
                        state.mcp_name_input.clear();
                        state.mcp_url_input.clear();
                        state.mcp_command_input.clear();
                        state.mcp_env_input.clear();
                        state.mcp_secrets_input.clear();
                        state.plugins_connect_id = None;
                        state.save_mcp_servers();
                    }
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_env_input)
                    .hint_text("Env: KEY=value, FOO=bar (optional)")
                    .desired_width(225.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_secrets_input)
                    .hint_text("Secrets: MY_TOKEN (optional)")
                    .desired_width(225.0),
            );
        });
        inset_divider(ui, theme, 0.0);

        if state.mcp_servers.is_empty() {
            ui.label(reg_text(tr(lang, "Сторонние MCP-серверы не добавлены. Stdio MCP доступен через `dictator mcp`.", "No custom MCP servers added. Built-in stdio MCP runs via `dictator mcp`."), 11.5, theme.muted));
        } else {
            let mut remove_idx = None;
            let mut probe_target = None;
            let mut dirty = false;
            for (idx, srv) in state.mcp_servers.iter_mut().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 0.0);
                }
                let srv_name = srv.name.clone();
                let srv_snapshot = srv.clone();
                let has_cmd = !srv.command.is_empty();
                let ep_label = if srv.command.is_empty() {
                    srv.url.clone()
                } else {
                    format_command_line(&srv.command, &srv.args)
                };
                let mut meta_parts = Vec::new();
                if !srv.env.is_empty() {
                    let keys: Vec<String> = srv.env.keys().cloned().collect();
                    meta_parts.push(format!("env: {}", keys.join(", ")));
                }
                if !srv.secrets.is_empty() {
                    meta_parts.push(format!("secrets: {}", srv.secrets.join(", ")));
                }
                if let Some(tools) = state.mcp_tools_cache.get(&srv_name) {
                    meta_parts.push(format!("{} tools", tools.len()));
                }
                let sub = if meta_parts.is_empty() {
                    ep_label
                } else {
                    format!("{ep_label} · {}", meta_parts.join(" · "))
                };
                setting_row(ui, theme, None, &srv_name, Some(&sub), |ui| {
                    if pill_button(ui, theme, tr(lang, "Тест", "Probe"), false, srv.enabled && has_cmd).clicked() {
                        probe_target = Some(srv_snapshot);
                    }
                    ui.add_space(4.0);
                    if mono_switch(ui, theme, &mut srv.enabled, true).changed() {
                        dirty = true;
                    }
                    ui.add_space(4.0);
                    if pill_button(ui, theme, tr(lang, "Удалить", "Remove"), true, true).clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(srv) = probe_target {
                state.probe_mcp_server(&srv);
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

use std::collections::{BTreeMap, BTreeSet};

use dictator_core::PhoneCallProviderId;
use dictator_guard::ssrf::{is_local_ai_endpoint, validate_public_url};
use dictator_guard::{
    format_action_rule, format_command_line, parse_action_rule, parse_quoted_command_line,
    validate_mcp_env, ActionRule,
};
use dictator_models::online_mcp_apps;
use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, Vec2};
use zeroize::Zeroizing;

use crate::icons::{draw_icon, IconKind};
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::{AppState, CustomMcpServer};
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, choice_tabs, inset_divider, mono_switch, note, page_header,
    pill_button, primary_pill_button, reg_text, segmented_tabs, setting_row,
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
                "phone-calls" => IconKind::Phone,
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
    let show_services = matches!(state.plugins_tab, 0 | 2);
    let show_mcp = matches!(state.plugins_tab, 0 | 3);

    if show_services {
        draw_phone_calls_card(ui, theme, state, &q);
        draw_tool_rules_card(ui, theme, state, &q);
    }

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

        for app in online_mcp_apps() {
            let sub = match lang {
                dictator_core::UiLanguage::Ru => app.summary_ru,
                dictator_core::UiLanguage::En => app.summary_en,
            };
            if !q.is_empty() && !app.name.to_lowercase().contains(&q) && !sub.to_lowercase().contains(&q) {
                continue;
            }
            inset_divider(ui, theme, 36.0);
            let icon = match app.id {
                "speko" => IconKind::Speko,
                "aimlapi" => IconKind::AimL,
                "notion" => IconKind::Notion,
                "linear" => IconKind::Linear,
                "github" => IconKind::GitHub,
                "figma" => IconKind::Figma,
                "discord" => IconKind::Discord,
                "vercel" => IconKind::Vercel,
                "supabase" => IconKind::Supabase,
                "gmail" => IconKind::Gmail,
                "cloudflare" => IconKind::Cloudflare,
                "todoist" => IconKind::Todoist,
                _ => IconKind::Plugins,
            };
            let linked = state.mcp_servers.iter().any(|m| m.name.eq_ignore_ascii_case(app.id) && m.enabled);
            setting_row(ui, theme, Some(icon), app.name, Some(sub), |ui| {
                if linked {
                    if pill_button(ui, theme, tr(lang, "✓ Подключено", "✓ Connected"), false, true).clicked() {
                        state.plugins_connect_id = None;
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Подключить", "Connect"), true).clicked() {
                    state.mcp_name_input = app.id.to_string();
                    if app.command_hint.starts_with("http") {
                        state.mcp_url_input = app.command_hint.to_string();
                        state.mcp_command_input.clear();
                    } else {
                        state.mcp_url_input.clear();
                        state.mcp_command_input = app.command_hint.to_string();
                    }
                    state.plugins_connect_id = Some(app.id.to_string());
                }
            });
        }
        });
    }

    if show_mcp {
        caption(ui, theme, tr(lang, "MCP-серверы (stdio, локальный HTTP и HTTPS)", "MCP Servers (Stdio, Local HTTP, and HTTPS)"));
        card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_name_input)
                    .hint_text(tr(lang, "Имя (напр. github)", "Name (e.g. github)"))
                    .desired_width(110.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_url_input)
                    .hint_text("https://dictator.speko.ai/mcp or http://127.0.0.1:9000/mcp")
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
                let url_valid = url.is_empty()
                    || is_local_ai_endpoint(&url)
                    || (url.starts_with("https://") && validate_public_url(&url).is_ok());
                if !url_valid {
                    state.error = Some(tr(lang, "MCP URL должен быть локальным http:// или публичным https://", "MCP URL must be a local http:// endpoint or valid https:// endpoint").into());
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
        "phone-calls" => ("Телефонные звонки", "Исходящие голосовые звонки через Bland AI или Speko"),
        "mcp-bridge" => ("Локальный MCP-сокет", "Подключение локальных инструментов по JSON-RPC"),
        _ => (en_title, en_sum),
    }
}

fn draw_phone_calls_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState, q: &str) {
    if !q.is_empty()
        && !"phone calls bland speko звонки телефон".contains(q)
    {
        return;
    }
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Телефонные звонки (Phone Calls)", "Phone Calls"));
    card(ui, theme, |ui| {
        let mut idx = match state.config.phone_provider {
            PhoneCallProviderId::Bland => 0,
            PhoneCallProviderId::Speko => 1,
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Phone),
            tr(lang, "Провайдер звонков", "Provider"),
            Some(state.config.phone_provider.key_page()),
            |ui| {
                if choice_tabs(ui, theme, &["Bland AI", "Speko"], &mut idx) {
                    let next = if idx == 1 {
                        PhoneCallProviderId::Speko
                    } else {
                        PhoneCallProviderId::Bland
                    };
                    state.switch_phone_provider(next);
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Номер звонящего (необяз.)", "Caller Number (optional)"),
            Some(state.config.phone_provider.numbers_page()),
            |ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut state.phone_from_input)
                            .hint_text("+15551234567")
                            .desired_width(170.0),
                    )
                    .changed()
                {
                    let key = state.config.phone_provider.as_str().to_string();
                    let val = state.phone_from_input.trim().to_string();
                    if val.is_empty() {
                        state.config.phone_from_by_provider.remove(&key);
                    } else {
                        state.config.phone_from_by_provider.insert(key, val);
                    }
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        if vault_unlock_card(ui, theme, state) {
            let key_name = state.config.phone_provider.secret_name();
            let has_key = state.read_vault_secret(key_name).is_some();
            let key_sub = state
                .phone_test_status
                .clone()
                .unwrap_or_else(|| {
                    if has_key {
                        tr(lang, "Ключ сохранён в SecretVault", "Stored in SecretVault").to_string()
                    } else {
                        tr(lang, "Ключ ещё не задан", "Not set").to_string()
                    }
                });
            setting_row(
                ui,
                theme,
                None,
                key_name,
                Some(&key_sub),
                |ui| {
                    if pill_button(
                        ui,
                        theme,
                        if state.phone_testing { "..." } else { tr(lang, "Проверить ключ", "Check Key") },
                        false,
                        has_key && !state.phone_testing,
                    )
                    .clicked()
                    {
                        state.validate_active_phone_key();
                    }
                },
            );
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.add(
                    egui::TextEdit::singleline(&mut *state.phone_key_input)
                        .password(true)
                        .hint_text(tr(lang, "Вставьте API-ключ провайдера", "Paste provider API key"))
                        .desired_width(220.0),
                );
                if primary_pill_button(
                    ui,
                    theme,
                    tr(lang, "Сохранить", "Save"),
                    !state.phone_key_input.trim().is_empty(),
                )
                .clicked()
                {
                    let res = {
                        let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                        guard.as_ref().map(|v| v.set(key_name, state.phone_key_input.trim()))
                    };
                    if let Some(Ok(())) = res {
                        state.phone_key_input = Zeroizing::new(String::new());
                        state.notice = Some(format!("Saved {key_name}"));
                    }
                }
            });
        }
    });
}

fn draw_tool_rules_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState, q: &str) {
    if !q.is_empty() && !"tools rules never allow ask инструменты права".contains(q) {
        return;
    }
    let lang = state.config.language;
    let mut keys: BTreeSet<String> = [
        "run_command",
        "write_file",
        "edit_file",
        "call_mcp_tool",
        "send_file",
        "phone_call",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for k in state.config.tool_rules.keys() {
        keys.insert(k.clone());
    }
    caption(ui, theme, tr(lang, "Права локальных инструментов", "Local Tool Permissions"));
    card(ui, theme, |ui| {
        let labels = match lang {
            dictator_core::UiLanguage::Ru => ["Всегда", "Спросить", "Никогда"],
            dictator_core::UiLanguage::En => ["Allow", "Ask", "Never"],
        };
        for (idx, tool) in keys.into_iter().enumerate() {
            if idx > 0 {
                inset_divider(ui, theme, 36.0);
            }
            let cur = state
                .config
                .tool_rules
                .get(&tool)
                .map(|s| parse_action_rule(s))
                .unwrap_or(ActionRule::Ask);
            let mut r_idx = match cur {
                ActionRule::Allow => 0,
                ActionRule::Ask => 1,
                ActionRule::Never => 2,
            };
            setting_row(ui, theme, Some(IconKind::Privacy), &tool, None, |ui| {
                if choice_tabs(ui, theme, &labels, &mut r_idx) {
                    let chosen = match r_idx {
                        0 => ActionRule::Allow,
                        2 => ActionRule::Never,
                        _ => ActionRule::Ask,
                    };
                    if chosen == ActionRule::Ask {
                        state.config.tool_rules.remove(&tool);
                    } else {
                        state
                            .config
                            .tool_rules
                            .insert(tool.clone(), format_action_rule(chosen).into());
                    }
                }
            });
        }
        let _ = RichText::new("");
    });
}

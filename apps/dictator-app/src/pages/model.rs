use dictator_core::{CustomApiMode, ReasoningEffort};
use dictator_models::{curated_presets, estimate_ram_mb, HealthStatus, ModelProvider};
use dictator_proxy::DEFAULT_UNKNOWN_CONTEXT_TOKENS;
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::{AppState, ModalState, ModelTargetSlot};
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card, choice_tabs, inset_divider, mono_switch, nav_row, note, page_header,
    pill_button, primary_pill_button, selectable_row, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Model.icon(),
        tr(lang, "Модель", "Model"),
        tr(lang, "ИИ агента и правила его работы.", "Agent AI runtimes, Hugging Face GGUF models, and rules."),
    );

    draw_accounts_card(ui, theme, state);
    draw_model_card(ui, theme, state);
    draw_behavior_card(ui, theme, state);
    draw_cloud_key_card(ui, theme, state);

    if state.model_show_add || state.config.provider == "hf-local" || !state.hf_repos.is_empty() || state.hf_download.is_some() {
        draw_hf_hub(ui, theme, state);
    }
}

fn provider_icon(id: &str) -> IconKind {
    match id {
        "ollama" | "lmstudio" | "llamacpp" => IconKind::Ollama,
        "hf-local" => IconKind::HuggingFace,
        "anthropic" => IconKind::Claude,
        "openai" => IconKind::OpenAi,
        "aimlapi" => IconKind::AimL,
        _ => IconKind::KeyChip,
    }
}

fn draw_accounts_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Аккаунты ИИ", "AI Accounts"));
    let featured = ["ollama", "hf-local", "anthropic", "openai", "aimlapi"];

    card(ui, theme, |ui| {
        for id in &featured {
            if let Some(p) = state.providers.iter().find(|p| p.id == *id).cloned() {
                provider_row(ui, theme, state, &p);
                inset_divider(ui, theme, 36.0);
            }
        }

        let add_sub = tr(
            lang,
            "AI/ML API, LM Studio, llama.cpp, OpenRouter, xAI, Custom API...",
            "AI/ML API, LM Studio, llama.cpp, OpenRouter, xAI, Custom API...",
        );
        if selectable_row(
            ui,
            theme,
            Some(IconKind::Plus),
            tr(lang, "Добавить", "Add"),
            Some(add_sub),
            false,
            true,
        ) {
            state.model_show_add = !state.model_show_add;
        }

        if state.model_show_add {
            inset_divider(ui, theme, 36.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(36.0);
                let mut picked_provider: Option<(String, bool)> = None;
                for p in &state.providers {
                    let selected = p.id == state.config.provider;
                    let clicked = if selected {
                        primary_pill_button(ui, theme, &p.title, true).clicked()
                    } else {
                        pill_button(ui, theme, &p.title, false, true).clicked()
                    };
                    if clicked {
                        picked_provider = Some((p.id.clone(), p.is_custom));
                    }
                }
                if let Some((pid, is_custom)) = picked_provider {
                    if state.config.provider != pid {
                        state.chat_pending_queue.clear();
                        state.chat_generation = state.chat_generation.saturating_add(1);
                    }
                    state.config.provider = pid.clone();
                    if !is_custom {
                        state.config.custom_base_url.clear();
                    }
                    state.probe_provider(&pid);
                }
            });

            let cur = state.current_provider();
            if cur.is_local || cur.is_custom {
                let hint_url = if cur.is_custom {
                    "https://api.example.com/v1"
                } else {
                    cur.base_url.as_str()
                };
                let pid = state.config.provider.clone();
                if cur.is_custom {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(36.0);
                        ui.label(RichText::new(tr(lang, "Имя (необяз.):", "Name (optional):")).size(12.0).color(theme.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.config.custom_name)
                                .hint_text("vLLM / LiteLLM / DeepSeek")
                                .desired_width(220.0),
                        );
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(36.0);
                    ui.label(
                        RichText::new(if cur.is_custom {
                            tr(lang, "Адрес API:", "API URL:")
                        } else {
                            tr(lang, "Локальный URL:", "Local URL:")
                        })
                        .size(12.0)
                        .color(theme.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut state.config.custom_base_url)
                            .hint_text(hint_url)
                            .desired_width(240.0),
                    );
                    if pill_button(
                        ui,
                        theme,
                        tr(lang, "Проверить и подключить", "Check & Connect"),
                        false,
                        true,
                    )
                    .clicked()
                    {
                        if state.config.custom_base_url.trim().is_empty() && !cur.is_custom {
                            state.probe_provider(&pid);
                        } else if let Some(clean) = ModelProvider::normalize_custom_url(&state.config.custom_base_url) {
                            state.config.custom_base_url = clean;
                            state.probe_provider(&pid);
                        } else {
                            state.error = Some(tr(lang, "Укажите корректный https:// или локальный http:// адрес", "Enter a valid https:// or local http:// endpoint URL").into());
                        }
                    }
                });

                if cur.is_custom {
                    ui.add_space(6.0);
                    let mut api_idx = match state.config.custom_api {
                        CustomApiMode::Auto => 0,
                        CustomApiMode::Chat => 1,
                        CustomApiMode::Responses => 2,
                    };
                    let api_labels = [
                        tr(lang, "Авто", "Auto"),
                        "Chat Completions",
                        "Responses",
                    ];
                    setting_row(ui, theme, None, tr(lang, "Протокол API", "API Protocol"), None, |ui| {
                        if choice_tabs(ui, theme, &api_labels, &mut api_idx) {
                            state.config.custom_api = match api_idx {
                                1 => CustomApiMode::Chat,
                                2 => CustomApiMode::Responses,
                                _ => CustomApiMode::Auto,
                            };
                        }
                    });
                    setting_row(
                        ui,
                        theme,
                        None,
                        tr(lang, "Передавать глубину размышлений", "Send reasoning effort"),
                        Some(tr(lang, "Передавать параметр reasoning_effort на этот эндпоинт", "Forward reasoning_effort to this custom endpoint")),
                        |ui| {
                            mono_switch(ui, theme, &mut state.config.custom_sends_effort, true);
                        },
                    );
                    let detected = state.provider_context_windows.get(&pid).copied();
                    let auto_lbl = match detected {
                        Some(toks) => format!("{} ({toks})", tr(lang, "Авто", "Auto")),
                        None => format!("{} ({})", tr(lang, "Авто", "Auto"), DEFAULT_UNKNOWN_CONTEXT_TOKENS),
                    };
                    let mut ctx_idx = usize::from(state.custom_context_manual);
                    let ctx_labels = [auto_lbl.as_str(), tr(lang, "Вручную", "Manual")];
                    setting_row(ui, theme, None, tr(lang, "Окно контекста", "Context window"), None, |ui| {
                        if choice_tabs(ui, theme, &ctx_labels, &mut ctx_idx) {
                            state.custom_context_manual = ctx_idx == 1;
                            if !state.custom_context_manual {
                                state.config.custom_context_window = None;
                            }
                        }
                    });
                    if state.custom_context_manual {
                        ui.horizontal(|ui| {
                            ui.add_space(36.0);
                            ui.label(RichText::new(tr(lang, "Токенов:", "Tokens:")).size(12.0).color(theme.muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut state.custom_context_input)
                                    .hint_text("128000")
                                    .desired_width(120.0),
                            );
                            if pill_button(ui, theme, tr(lang, "Сохранить", "Save"), false, true).clicked() {
                                match state.custom_context_input.trim().parse::<u32>() {
                                    Ok(n) if n > 0 => {
                                        state.config.custom_context_window = Some(n);
                                        state.notice = Some(format!("Context window set to {n} tokens"));
                                    }
                                    _ => {
                                        state.error = Some(tr(lang, "Введите положительное целое число токенов", "Enter a positive whole number of tokens").into());
                                    }
                                }
                            }
                        });
                    }
                }
            }
            let cloud_with_keys: Vec<ModelProvider> = state
                .providers
                .iter()
                .filter(|p| {
                    !p.is_local
                        && state
                            .read_vault_secret(AppState::secret_name_for_provider(&p.id))
                            .is_some()
                })
                .cloned()
                .collect();
            for acct in cloud_with_keys {
                inset_divider(ui, theme, 36.0);
                let is_active = state.config.provider == acct.id;
                let sub = if is_active {
                    tr(
                        lang,
                        "Активный аккаунт (сначала выберите другой провайдер для удаления ключа)",
                        "Active provider (switch provider before disconnecting)",
                    )
                } else {
                    tr(
                        lang,
                        "Сохранённый API-ключ в SecretVault",
                        "Stored API key in SecretVault",
                    )
                };
                setting_row(
                    ui,
                    theme,
                    Some(provider_icon(&acct.id)),
                    &acct.title,
                    Some(sub),
                    |ui| {
                        if pill_button(
                            ui,
                            theme,
                            tr(lang, "Отключить", "Remove Key"),
                            true,
                            true,
                        )
                        .clicked()
                        {
                            state.remove_provider_key(&acct.id);
                        }
                    },
                );
            }
        }
    });
    note(
        ui,
        theme,
        tr(
            lang,
            "Подключайте сколько угодно аккаунтов и переключайтесь одним нажатием.",
            "Connect as many AI accounts as you want and switch with one click.",
        ),
    );
}

fn provider_row(ui: &mut Ui, theme: MonoTheme, state: &mut AppState, p: &ModelProvider) {
    let lang = state.config.language;
    let active = state.config.provider == p.id;
    let has_key = p.is_local
        || state
            .read_vault_secret(AppState::secret_name_for_provider(&p.id))
            .is_some();
    let probe = state.provider_probes.get(&p.id).map(|x| x.0.clone());
    let sub = if active {
        let base = if p.is_local {
            tr(lang, "Используется · Локально · API-ключ не нужен", "Active · Local · API key not required")
        } else if has_key {
            tr(lang, "Используется · ключ в Секретах", "Active · Key stored in Vault")
        } else {
            tr(lang, "Выбран · добавьте API-ключ в Секретах", "Selected · add API key in Secrets")
        };
        if !p.is_local && !has_key {
            base.to_string()
        } else {
                match probe {
                    Some(HealthStatus::Ok) => format!("{base} · Online"),
                    Some(HealthStatus::NoModelsLoaded) => format!("{base} · No models loaded"),
                    Some(HealthStatus::Timeout) => format!("{base} · Timed out"),
                    Some(HealthStatus::Rejected(_)) => format!("{base} · Rejected"),
                    _ => base.to_string(),
                }
        }
    } else if p.is_local {
        tr(lang, "Локально · API-ключ не нужен", "Local runtime · Zero cloud uploads").to_string()
    } else if has_key {
        tr(lang, "Внешний API · ключ сохранён", "External API · Key in Vault").to_string()
    } else {
        tr(lang, "Внешний API · ключ в Секретах", "External API · Encrypted in Vault").to_string()
    };

    if selectable_row(ui, theme, Some(provider_icon(&p.id)), &p.title, Some(&sub), active, false) {
        if state.config.provider != p.id {
            state.chat_pending_queue.clear();
            state.chat_generation = state.chat_generation.saturating_add(1);
        }
        state.config.provider = p.id.clone();
        if p.is_custom {
            state.model_show_add = true;
        } else {
            state.config.custom_base_url.clear();
        }
        state.probe_provider(&p.id);
    }
}

fn draw_model_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Модель", "Model"));
    let pid = state.config.provider.clone();

    card(ui, theme, |ui| {
        let chosen = if state.config.model.is_empty() {
            tr(lang, "Лучшая доступная", "Best available")
        } else {
            state.config.model.as_str()
        };
        if nav_row(ui, theme, IconKind::Sparkle, tr(lang, "Модель", "Model"), chosen) {
            state.probe_provider(&pid);
            state.refresh_local_models();
            state.active_modal = Some(ModalState::ModelPicker {
                slot: ModelTargetSlot::Main,
                filter: String::new(),
            });
        }
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Bolt),
            tr(lang, "Автоматическая скорость", "Auto speed"),
            Some(tr(lang, "Быстро для простых вопросов, полная модель для сложных задач", "Fast replies for short tasks, full model for complex work")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.auto_speed, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        let fast_val = if state.config.fast_model.is_empty() {
            tr(lang, "Та же, что и основная", "Same as main model")
        } else {
            state.config.fast_model.as_str()
        };
        if nav_row(ui, theme, IconKind::Gauge, tr(lang, "Быстрая модель", "Fast model"), fast_val) {
            state.probe_provider(&pid);
            state.refresh_local_models();
            state.active_modal = Some(ModalState::ModelPicker {
                slot: ModelTargetSlot::Fast,
                filter: String::new(),
            });
        }
        inset_divider(ui, theme, 36.0);

        let mut eff_idx = match state.config.reasoning_effort {
            ReasoningEffort::Auto => 0,
            ReasoningEffort::Low => 1,
            ReasoningEffort::Medium => 2,
            ReasoningEffort::High => 3,
        };
        let eff_labels = [
            tr(lang, "Авто", "Auto"),
            tr(lang, "Низкая", "Low"),
            tr(lang, "Средняя", "Medium"),
            tr(lang, "Высокая", "High"),
        ];
        setting_row(
            ui,
            theme,
            Some(IconKind::Sparkle),
            tr(lang, "Глубина размышлений", "Reasoning effort"),
            Some(tr(lang, "Управляет параметром reasoning_effort у совместимых моделей", "Passes reasoning effort to OpenAI, xAI, OpenRouter, and custom endpoints")),
            |ui| {
                if choice_tabs(ui, theme, &eff_labels, &mut eff_idx) {
                    state.config.reasoning_effort = match eff_idx {
                        1 => ReasoningEffort::Low,
                        2 => ReasoningEffort::Medium,
                        3 => ReasoningEffort::High,
                        _ => ReasoningEffort::Auto,
                    };
                }
            },
        );
    });
    note(
        ui,
        theme,
        tr(
            lang,
            "Новая модель применяется сразу во всех чатах и Telegram.",
            "A new model applies right away across local chats and Telegram.",
        ),
    );
}

fn draw_behavior_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Поведение", "Behavior"));
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Privacy),
            tr(lang, "Доступ в интернет", "Internet access"),
            Some(tr(lang, "Выключен по умолчанию для полной изоляции песочницы", "Disabled by default for strict sandbox isolation")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.internet_access, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Power),
            tr(lang, "Выполнять команды без вопросов", "Run actions without asking"),
            Some(tr(lang, "Отключено в режиме Lockdown", "Overridden when Lockdown Mode is active")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.auto_approve, !state.config.lockdown);
            },
        );
        inset_divider(ui, theme, 36.0);

        let caps = [0u32, 200, 500, 1000, 2000, 5000];
        let mut cap_idx = caps.iter().position(|c| *c == state.config.daily_limit).unwrap_or(2);
        let cap_labels = [
            tr(lang, "Безлим", "Unlim"),
            "200",
            "500",
            "1000",
            "2000",
            "5000",
        ];
        setting_row(
            ui,
            theme,
            Some(IconKind::Gauge),
            tr(lang, "Запросы к ИИ в день", "Daily AI request quota"),
            Some(&format!("{}: {}", tr(lang, "Использовано сегодня", "Used today"), state.usage.used_today())),
            |ui| {
                if choice_tabs(ui, theme, &cap_labels, &mut cap_idx) {
                    state.config.daily_limit = caps[cap_idx];
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        let unloads = [0u64, 60, 300, 900];
        let mut u_idx = unloads.iter().position(|s| *s == state.config.auto_unload_idle_secs).unwrap_or(0);
        let u_labels = match lang {
            dictator_core::UiLanguage::Ru => ["Выкл", "1м", "5м", "15м"],
            dictator_core::UiLanguage::En => ["Off", "1m", "5m", "15m"],
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Tray),
            tr(lang, "Автовыгрузка модели ОЗУ", "Auto-unload idle model"),
            Some(tr(lang, "Освобождает память при простое llama-server", "Frees RAM when llama-server sits idle")),
            |ui| {
                if choice_tabs(ui, theme, &u_labels, &mut u_idx) {
                    state.config.auto_unload_idle_secs = unloads[u_idx];
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Chat),
            tr(lang, "Инструкции агенту", "Custom Instructions"),
            Some(tr(lang, "Постоянное правило в системном промпте для чата и Telegram", "Persistent rule appended to the agent system prompt")),
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.config.custom_instructions)
                        .hint_text(tr(lang, "Напр.: Отвечай кратко и с примерами кода", "e.g. Reply concisely with exact file paths"))
                        .desired_width(210.0),
                );
            },
        );
    });
}

fn draw_cloud_key_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    if state.current_provider().is_local {
        return;
    }
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Ключ API (в зашифрованном хранилище)", "API Key (Encrypted Vault)"));
    if !vault_unlock_card(ui, theme, state) {
        return;
    }
    let key_name = AppState::secret_name_for_provider(&state.config.provider);
    let has_key = state.read_vault_secret(key_name).is_some();
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            None,
            key_name,
            Some(if has_key { tr(lang, "Сохранён в SecretVault", "Stored in Vault") } else { tr(lang, "Не задан", "Not set") }),
            |ui| {
                if has_key && pill_button(ui, theme, tr(lang, "Удалить", "Clear"), true, true).clicked() {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(v) = guard.as_ref() {
                        match v.remove(key_name) {
                            Ok(_) => {
                                state.provider_probes.remove(&state.config.provider);
                                state.notice = Some(format!("Cleared {key_name}"));
                            }
                            Err(err) => {
                                state.error = Some(format!("Vault refused to clear {key_name}: {err}"));
                            }
                        }
                    } else {
                        state.error = Some("Unlock Vault before removing API keys".into());
                    }
                }
            },
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut *state.api_key_input)
                    .password(true)
                    .hint_text(tr(lang, "Вставьте API-ключ", "Paste API key"))
                    .desired_width((ui.available_width() - 120.0).max(200.0)),
            );
            if primary_pill_button(ui, theme, tr(lang, "Сохранить", "Save"), !state.api_key_input.trim().is_empty()).clicked() {
                let res = {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    guard.as_ref().map(|v| v.set(key_name, state.api_key_input.trim()))
                };
                if let Some(Ok(())) = res {
                    state.api_key_input = Zeroizing::new(String::new());
                    state.notice = Some(format!("Saved {key_name}"));
                    let pid = state.config.provider.clone();
                    state.probe_provider(&pid);
                }
            }
        });
        if state.config.provider == "openai" {
            inset_divider(ui, theme, 0.0);
            let meta = &state.config.chatgpt_meta;
            let meta_sub = if meta.reauthorizes_same_account() {
                format!(
                    "{}: {}",
                    tr(lang, "Привязана сессия", "Linked session"),
                    if meta.email.is_empty() { meta.client_id.as_str() } else { meta.email.as_str() }
                )
            } else {
                tr(lang, "Чистый вход без привязки к прошлому workspace", "Clean session registration (any ChatGPT account/workspace)").to_string()
            };
            setting_row(
                ui,
                theme,
                Some(IconKind::OpenAi),
                tr(lang, "Сброс OAuth-регистрации ChatGPT", "Switch / Reset ChatGPT Account"),
                Some(&meta_sub),
                |ui| {
                    if pill_button(ui, theme, tr(lang, "Сбросить привязку", "Reset Account"), true, true).clicked() {
                        state.reset_chatgpt_account();
                    }
                },
            );
        }
    });
}

fn draw_hf_hub(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, "Hugging Face Hub (GGUF)");
    card(ui, theme, |ui| {
        if !state.binary_available("llama-server") {
            setting_row(
                ui,
                theme,
                Some(IconKind::HuggingFace),
                tr(lang, "Движок llama-server", "llama-server Runtime"),
                Some(tr(
                    lang,
                    "Не установлен. Нужен для запуска скачанных .gguf моделей",
                    "Not installed yet. Required to run local GGUF models",
                )),
                |ui| {
                    if primary_pill_button(ui, theme, tr(lang, "Установить", "Install"), true).clicked() {
                        state.install_runtime_engine("llama-server");
                    }
                },
            );
            inset_divider(ui, theme, 36.0);
        }
        for preset in curated_presets() {
            let sub = format!("{}  |  ~{} MB RAM", preset.repo_id, preset.min_ram_mb);
            let busy = state.hf_download.is_some();
            setting_row(ui, theme, None, preset.label, Some(&sub), |ui| {
                if primary_pill_button(ui, theme, tr(lang, "Скачать", "Pull"), !busy).clicked() {
                    let file = dictator_models::HfModelFile {
                        rfilename: preset.filename.into(),
                        size: None,
                        sha256: None,
                    };
                    state.download_hf_file(preset.repo_id.into(), file);
                }
            });
        }
        inset_divider(ui, theme, 0.0);

        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut state.hf_query)
                        .hint_text(tr(lang, "Поиск GGUF (например: qwen3, llama)", "Search Hugging Face GGUF (e.g. qwen3, llama)"))
                        .desired_width(340.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || primary_pill_button(ui, theme, tr(lang, "Найти", "Search"), !state.hf_searching).clicked())
                && !state.hf_searching
            {
                state.search_hf();
            }
        });

        if state.hf_searching {
            note(ui, theme, tr(lang, "Поиск на Hugging Face...", "Searching Hugging Face Hub..."));
        }

        if let Some(dl) = &state.hf_download {
            ui.add_space(6.0);
            let ratio = dl.total.filter(|t| *t > 0).map_or(0.0, |t| dl.received as f32 / t as f32);
            let mb = dl.received / (1024 * 1024);
            ui.add(egui::ProgressBar::new(ratio).text(format!("{}/{} ({mb} MB)", dl.repo_id, dl.filename)));
        }

        let repos = state.hf_repos.clone();
        for repo in repos {
            let sub = format!("{} downloads  |  {} likes", repo.downloads, repo.likes);
            let selected = state.hf_selected_repo.as_deref() == Some(&repo.id);
            setting_row(ui, theme, None, &repo.id, Some(&sub), |ui| {
                let lbl = if selected { tr(lang, "Выбран", "Selected") } else { tr(lang, "Файлы", "Files") };
                if pill_button(ui, theme, lbl, false, !state.hf_loading_files).clicked() {
                    state.load_hf_files(repo.id.clone());
                }
            });
            if selected {
                if state.hf_loading_files {
                    note(ui, theme, tr(lang, "Загрузка списка .gguf...", "Loading GGUF files..."));
                } else {
                    let files = state.hf_files.clone();
                    for f in files.into_iter().take(10) {
                        let bytes = f.size.unwrap_or(0);
                        let ram = estimate_ram_mb(bytes);
                        let size_label = format!("{} MB · ~{} MB RAM", bytes / (1024 * 1024), ram);
                        let busy = state.hf_download.is_some();
                        setting_row(ui, theme, None, &f.rfilename, Some(&size_label), |ui| {
                            if primary_pill_button(ui, theme, tr(lang, "Скачать", "Pull"), !busy).clicked() {
                                state.download_hf_file(repo.id.clone(), f.clone());
                            }
                        });
                    }
                }
            }
            let cloud_with_keys: Vec<ModelProvider> = state
                .providers
                .iter()
                .filter(|p| {
                    !p.is_local
                        && state
                            .read_vault_secret(AppState::secret_name_for_provider(&p.id))
                            .is_some()
                })
                .cloned()
                .collect();
            for acct in cloud_with_keys {
                inset_divider(ui, theme, 36.0);
                let is_active = state.config.provider == acct.id;
                let sub = if is_active {
                    tr(
                        lang,
                        "Активный аккаунт (сначала выберите другой провайдер для удаления ключа)",
                        "Active provider (switch provider before disconnecting)",
                    )
                } else {
                    tr(
                        lang,
                        "Сохранённый API-ключ в SecretVault",
                        "Stored API key in SecretVault",
                    )
                };
                setting_row(
                    ui,
                    theme,
                    Some(provider_icon(&acct.id)),
                    &acct.title,
                    Some(sub),
                    |ui| {
                        if pill_button(
                            ui,
                            theme,
                            tr(lang, "Отключить", "Remove Key"),
                            true,
                            true,
                        )
                        .clicked()
                        {
                            state.remove_provider_key(&acct.id);
                        }
                    },
                );
            }
        }
    });
}

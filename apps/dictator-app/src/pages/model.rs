use dictator_models::{curated_presets, estimate_ram_mb, HealthStatus, ModelProvider};
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card_frame, choice_tabs, inset_divider, mono_switch, nav_row, note, page_header,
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
        _ => IconKind::KeyChip,
    }
}

fn draw_accounts_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Аккаунты ИИ", "AI Accounts"));
    let featured = ["ollama", "hf-local", "anthropic", "openai"];

    card_frame(theme).show(ui, |ui| {
        for id in &featured {
            if let Some(p) = state.providers.iter().find(|p| p.id == *id).cloned() {
                provider_row(ui, theme, state, &p);
                inset_divider(ui, theme, 36.0);
            }
        }

        let add_sub = tr(
            lang,
            "LM Studio, llama.cpp, Hugging Face Hub, OpenRouter, Grok...",
            "LM Studio, llama.cpp, Hugging Face Hub, OpenRouter, Grok...",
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
                for p in &state.providers {
                    let selected = p.id == state.config.provider;
                    let clicked = if selected {
                        primary_pill_button(ui, theme, &p.title, true).clicked()
                    } else {
                        pill_button(ui, theme, &p.title, false, true).clicked()
                    };
                    if clicked {
                        state.config.provider = p.id.clone();
                        state.config.custom_base_url.clear();
                        state.probe_provider(&p.id);
                    }
                }
            });

            if state.current_provider().is_local {
                let hint_url = state.current_provider().base_url;
                let pid = state.config.provider.clone();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(36.0);
                    ui.label(RichText::new(tr(lang, "Локальный URL:", "Local URL:")).size(12.0).color(theme.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.config.custom_base_url)
                            .hint_text(hint_url)
                            .desired_width(240.0),
                    );
                    if pill_button(ui, theme, tr(lang, "Применить", "Apply"), false, true).clicked() {
                        if state.config.custom_base_url.trim().is_empty() {
                            state.probe_provider(&pid);
                        } else if let Some(clean) = ModelProvider::normalize_custom_url(&state.config.custom_base_url) {
                            state.config.custom_base_url = clean;
                            state.probe_provider(&pid);
                        } else {
                            state.error = Some(tr(lang, "URL должен вести на локальный адрес", "Custom URL must point to a local host").into());
                        }
                    }
                });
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
    let probe = state.provider_probes.get(&p.id).map(|x| x.0.clone());
    let sub = if active {
        let base = if p.is_local {
            tr(lang, "Используется · Локально · API-ключ не нужен", "Active · Local · API key not required")
        } else {
            tr(lang, "Используется · ключ в Секретах", "Active · Key stored in Vault")
        };
        match probe {
            Some(HealthStatus::Ok) => format!("{base} · Online"),
            Some(HealthStatus::NoModelsLoaded) => format!("{base} · No models loaded"),
            Some(HealthStatus::Rejected(_)) => format!("{base} · Rejected"),
            _ => base.to_string(),
        }
    } else if p.is_local {
        tr(lang, "Локально · API-ключ не нужен", "Local runtime · Zero cloud uploads").to_string()
    } else {
        tr(lang, "Внешний API · ключ в Секретах", "External API · Encrypted in Vault").to_string()
    };

    if selectable_row(ui, theme, Some(provider_icon(&p.id)), &p.title, Some(&sub), active, false) {
        state.config.provider = p.id.clone();
        state.config.custom_base_url.clear();
        state.probe_provider(&p.id);
    }
}

fn draw_model_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Модель", "Model"));
    let pid = state.config.provider.clone();
    let probed_models = state
        .provider_probes
        .get(&pid)
        .map(|p| p.1.clone())
        .unwrap_or_default();

    card_frame(theme).show(ui, |ui| {
        let chosen = if state.config.model.is_empty() {
            tr(lang, "Лучшая доступная", "Best available")
        } else {
            state.config.model.as_str()
        };
        if nav_row(ui, theme, IconKind::Sparkle, tr(lang, "Модель", "Model"), chosen) {
            state.model_show_picker = !state.model_show_picker;
            state.probe_provider(&pid);
            state.refresh_local_models();
        }

        if state.model_show_picker {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                ui.vertical(|ui| {
                    if !probed_models.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for m in &probed_models {
                                let act = state.config.model == *m;
                                let clicked = if act {
                                    primary_pill_button(ui, theme, m, true).clicked()
                                } else {
                                    pill_button(ui, theme, m, false, true).clicked()
                                };
                                if clicked {
                                    state.config.model = m.clone();
                                    state.notice = Some(format!("Model: {m}"));
                                }
                            }
                        });
                    }
                    let local = state.local_models.clone();
                    if local.is_empty() && probed_models.is_empty() {
                        note(
                            ui,
                            theme,
                            tr(lang, "Локальные модели не найдены. Скачайте GGUF через + Добавить или Hugging Face ниже.", "No local models detected. Download a GGUF from Hugging Face below."),
                        );
                    } else {
                        for item in &local {
                            let size_mb = item.size_bytes / (1024 * 1024);
                            let sub = format!("{size_mb} MB · ~{} MB RAM", item.estimated_ram_mb);
                            let act = state.config.model == item.id;
                            setting_row(ui, theme, None, &item.id, Some(&sub), |ui| {
                                let lbl = if act { tr(lang, "Активна", "Loaded") } else { tr(lang, "Включить", "Load") };
                                if pill_button(ui, theme, lbl, false, !act).clicked() {
                                    state.activate_local_model(item);
                                }
                            });
                        }
                    }
                });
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
    });
}

fn draw_behavior_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Поведение", "Behavior"));
    card_frame(theme).show(ui, |ui| {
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

        let caps = [100u32, 500, 2000];
        let mut cap_idx = caps.iter().position(|c| *c == state.config.daily_limit).unwrap_or(2);
        setting_row(
            ui,
            theme,
            Some(IconKind::Gauge),
            tr(lang, "Запросы к ИИ в день", "Daily AI request quota"),
            Some(&format!("{}: {}", tr(lang, "Использовано сегодня", "Used today"), state.usage.used_today())),
            |ui| {
                if choice_tabs(ui, theme, &["100", "500", "2000"], &mut cap_idx) {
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
    card_frame(theme).show(ui, |ui| {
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
                        let _ = v.remove(key_name);
                    }
                }
            },
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut *state.api_key_input)
                    .password(true)
                    .hint_text(tr(lang, "Вставьте API-ключ", "Paste API key"))
                    .desired_width(260.0),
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
    });
}

fn draw_hf_hub(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, "Hugging Face Hub (GGUF)");
    card_frame(theme).show(ui, |ui| {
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
        }
    });
}

use dictator_models::{curated_presets, estimate_ram_mb, HealthStatus, ModelProvider};
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, check_circle, divider, icon_tile, mono_switch, nav_row, note, page_header, pill_button, primary_pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Model.icon(),
        tr(lang, "Модель", "Model"),
        tr(lang, "ИИ агента, локальные GGUF и правила его работы.", "Agent AI runtimes, Hugging Face GGUF models, and limits."),
    );

    draw_accounts_card(ui, theme, state);
    draw_model_card(ui, theme, state);
    draw_cloud_key_card(ui, theme, state);

    if state.model_show_add || state.config.provider == "hf-local" || !state.hf_repos.is_empty() || state.hf_download.is_some() {
        draw_hf_hub(ui, theme, state);
    }

    draw_limits_card(ui, theme, state);
}

fn draw_accounts_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Аккаунты ИИ", "AI Accounts"));
    let featured = ["ollama", "hf-local", "anthropic", "openai"];

    card_frame(theme).show(ui, |ui| {
        for (idx, id) in featured.iter().enumerate() {
            if idx > 0 {
                divider(ui, theme);
            }
            if let Some(p) = state.providers.iter().find(|p| p.id == *id).cloned() {
                provider_row(ui, theme, state, &p);
            }
        }
        divider(ui, theme);

        let add_sub = tr(
            lang,
            "LM Studio, llama.cpp, OpenRouter, Grok, Hugging Face Hub...",
            "LM Studio, llama.cpp, OpenRouter, Grok, Hugging Face Hub...",
        );
        let add_resp = ui.horizontal(|ui| {
            icon_tile(ui, theme, IconKind::Plus);
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr(lang, "Добавить", "Add provider & GGUF")).size(13.0).color(theme.text));
                ui.label(RichText::new(add_sub).size(11.5).color(theme.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lbl = if state.model_show_add {
                    tr(lang, "Скрыть", "Hide")
                } else {
                    tr(lang, "Открыть", "Browse")
                };
                if pill_button(ui, theme, lbl, false, true).clicked() {
                    state.model_show_add = !state.model_show_add;
                }
            });
        });
        let _ = add_resp;

        if state.model_show_add {
            divider(ui, theme);
            ui.horizontal_wrapped(|ui| {
                for p in &state.providers {
                    let selected = p.id == state.config.provider;
                    let label = if selected { format!("* {}", p.title) } else { p.title.clone() };
                    if pill_button(ui, theme, &label, false, true).clicked() {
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
                    ui.label(RichText::new(tr(lang, "Свой локальный URL:", "Custom local URL:")).size(12.0).color(theme.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.config.custom_base_url)
                            .hint_text(hint_url)
                            .desired_width(250.0),
                    );
                    if pill_button(ui, theme, tr(lang, "Применить", "Apply"), false, true).clicked() {
                        if state.config.custom_base_url.trim().is_empty() {
                            state.probe_provider(&pid);
                        } else if let Some(clean) = ModelProvider::normalize_custom_url(&state.config.custom_base_url) {
                            state.config.custom_base_url = clean;
                            state.probe_provider(&pid);
                        } else {
                            state.error = Some(tr(lang, "URL должен вести на локальный/приватный адрес", "Custom URL must point to a local/private host").into());
                        }
                    }
                });
            }
        }
    });
}

fn provider_row(ui: &mut Ui, theme: MonoTheme, state: &mut AppState, p: &ModelProvider) {
    let lang = state.config.language;
    let active = state.config.provider == p.id;
    let probe = state.provider_probes.get(&p.id).map(|x| x.0.clone());
    let sub = if active {
        let base = if p.is_local {
            tr(lang, "Используется · Локально · API-ключ не нужен", "Active · Local · No API key needed")
        } else {
            tr(lang, "Используется · Ключ в Секретах", "Active · Key stored in Vault")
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
        tr(lang, "Внешний API · Ключ в Секретах", "External API · Encrypted in Vault").to_string()
    };

    let icon = if p.is_local { IconKind::Model } else { IconKind::KeyChip };
    setting_row(ui, theme, Some(icon), &p.title, Some(&sub), |ui| {
        if active {
            check_circle(ui, theme);
        } else if pill_button(ui, theme, tr(lang, "Выбрать", "Select"), false, true).clicked() {
            state.config.provider = p.id.clone();
            state.config.custom_base_url.clear();
            state.probe_provider(&p.id);
        }
    });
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
                                let txt = if act { format!("* {m}") } else { m.clone() };
                                if pill_button(ui, theme, &txt, false, true).clicked() {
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
                            tr(lang, "Локальные модели не найдены. Скачайте GGUF на Hugging Face ниже.", "No local models detected. Download a GGUF from Hugging Face below."),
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
        divider(ui, theme);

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
        divider(ui, theme);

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

fn draw_limits_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Лимиты ОЗУ и квоты", "Memory & Quotas"));
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Автовыгрузка простаивающей модели", "Auto-unload idle model"),
            Some(tr(lang, "Освобождает ОЗУ, когда локальная модель не используется", "Frees RAM when llama-server sits idle")),
            |ui| {
                for (lbl, secs) in [("Never", 0u64), ("1m", 60), ("5m", 300), ("15m", 900)] {
                    let tag = if state.config.auto_unload_idle_secs == secs { format!("[{lbl}]") } else { lbl.into() };
                    if pill_button(ui, theme, &tag, false, true).clicked() {
                        state.config.auto_unload_idle_secs = secs;
                    }
                }
            },
        );
        divider(ui, theme);

        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Максимум токенов / дневной лимит", "Max tokens / Daily quota"),
            Some(&format!("{} used today", state.usage.used_today())),
            |ui| {
                for cap in [2000u32, 500, 100] {
                    let tag = if state.config.daily_limit == cap { format!("[{cap}]") } else { cap.to_string() };
                    if pill_button(ui, theme, &tag, false, true).clicked() {
                        state.config.daily_limit = cap;
                    }
                }
            },
        );
    });
}

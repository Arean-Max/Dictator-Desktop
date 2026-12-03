use dictator_models::{curated_presets, estimate_ram_mb, HealthStatus, ModelProvider};
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_amber, accent_mint, accent_rose, MonoTheme};
use crate::widgets::{caption, card_frame, divider, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Model.accent(),
        Section::Model.glyph(),
        "Models",
        "2-click local runtimes, Hugging Face GGUF downloads, and resource caps",
    );

    draw_provider_switcher(ui, theme, state);
    draw_detected_and_local(ui, theme, state);
    draw_cloud_key_card(ui, theme, state);
    draw_hf_hub(ui, theme, state);
    draw_limits_card(ui, theme, state);
}

fn draw_provider_switcher(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    caption(ui, theme, "Provider (Local First)");
    card_frame(theme).show(ui, |ui| {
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
        divider(ui, theme);

        let pid = state.config.provider.clone();
        let probe = state.provider_probes.get(&pid).cloned();
        let (status_text, status_color) = match probe.as_ref().map(|p| &p.0) {
            Some(HealthStatus::Ok) => ("Online", accent_mint()),
            Some(HealthStatus::NoModelsLoaded) => ("Running, no models loaded", accent_amber()),
            Some(HealthStatus::Rejected(code)) => {
                let _ = code;
                ("Authentication rejected", accent_rose())
            }
            _ => ("Not running locally or unchecked", theme.muted),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Endpoint status:").size(12.5).color(theme.muted));
            ui.label(RichText::new(status_text).size(12.5).strong().color(status_color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, "Probe", false, true).clicked() {
                    state.probe_provider(&pid);
                }
            });
        });

        if state.current_provider().is_local {
            let hint_url = state.current_provider().base_url;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Custom URL:").size(12.0).color(theme.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut state.config.custom_base_url)
                        .hint_text(hint_url)
                        .desired_width(280.0),
                );
                if pill_button(ui, theme, "Apply", false, true).clicked() {
                    if state.config.custom_base_url.trim().is_empty() {
                        state.probe_provider(&pid);
                    } else if let Some(clean) = ModelProvider::normalize_custom_url(&state.config.custom_base_url) {
                        state.config.custom_base_url = clean;
                        state.probe_provider(&pid);
                    } else {
                        state.error = Some("Custom URL must point to a local/private host".into());
                    }
                }
            });
        }
    });
}

fn draw_detected_and_local(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let pid = state.config.provider.clone();
    let probed_models = state
        .provider_probes
        .get(&pid)
        .map(|p| p.1.clone())
        .unwrap_or_default();

    caption(ui, theme, "Quick Select Model");
    card_frame(theme).show(ui, |ui| {
        if !probed_models.is_empty() {
            ui.label(RichText::new("Detected in runtime:").size(12.0).color(theme.muted));
            ui.horizontal_wrapped(|ui| {
                for m in &probed_models {
                    let active = state.config.model == *m;
                    let text = if active { format!("[Active] {m}") } else { m.clone() };
                    if pill_button(ui, theme, &text, false, true).clicked() {
                        state.config.model = m.clone();
                        state.notice = Some(format!("Selected {m}"));
                    }
                }
            });
            divider(ui, theme);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("Downloaded GGUF / Whisper files:").size(12.0).color(theme.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, "Rescan", false, true).clicked() {
                    state.refresh_local_models();
                }
            });
        });

        let local = state.local_models.clone();
        if local.is_empty() {
            note(ui, theme, "No downloaded models yet. Pull a preset or search Hugging Face below.");
        } else {
            for item in &local {
                let size_mb = item.size_bytes / (1024 * 1024);
                let sub = if item.is_speech {
                    format!("Speech model  |  {size_mb} MB disk")
                } else {
                    format!("{size_mb} MB disk  |  ~{} MB RAM", item.estimated_ram_mb)
                };
                let active = state.config.model == item.id || state.config.whisper_model == item.path.to_string_lossy();
                let btn_label = if active { "Loaded" } else { "Use" };
                setting_row(ui, theme, None, &item.id, Some(&sub), |ui| {
                    if pill_button(ui, theme, btn_label, false, !active).clicked() {
                        state.activate_local_model(item);
                    }
                });
            }
        }
    });
}

fn draw_cloud_key_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    if state.current_provider().is_local {
        return;
    }
    caption(ui, theme, "Provider API Key (Encrypted)");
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
            Some(if has_key { "Stored encrypted in SecretVault" } else { "Not set" }),
            |ui| {
                if has_key && pill_button(ui, theme, "Clear", true, true).clicked() {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(v) = guard.as_ref() {
                        let _ = v.remove(key_name);
                    }
                    state.notice = Some(format!("Removed {key_name}"));
                }
            },
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut *state.api_key_input)
                    .password(true)
                    .hint_text("Paste API key")
                    .desired_width(260.0),
            );
            if pill_button(ui, theme, "Save Key", false, !state.api_key_input.trim().is_empty()).clicked() {
                let res = {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    guard
                        .as_ref()
                        .map(|v| v.set(key_name, state.api_key_input.trim()))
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
    caption(ui, theme, "Hugging Face Hub");
    card_frame(theme).show(ui, |ui| {
        for preset in curated_presets() {
            let sub = format!("{}  |  ~{} MB RAM  |  {}", preset.repo_id, preset.min_ram_mb, preset.kind);
            let busy = state.hf_download.is_some();
            setting_row(ui, theme, None, preset.label, Some(&sub), |ui| {
                if pill_button(ui, theme, "Pull", false, !busy).clicked() {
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
                        .hint_text("Search Hugging Face GGUF (e.g. qwen3, llama, mistral)")
                        .desired_width(340.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || pill_button(ui, theme, "Search", false, !state.hf_searching).clicked())
                && !state.hf_searching
            {
                state.search_hf();
            }
        });

        if state.hf_searching {
            note(ui, theme, "Searching Hugging Face Hub...");
        }

        if let Some(dl) = &state.hf_download {
            ui.add_space(6.0);
            let ratio = dl.total.filter(|t| *t > 0).map_or(0.0, |t| dl.received as f32 / t as f32);
            let mb = dl.received / (1024 * 1024);
            ui.add(egui::ProgressBar::new(ratio).text(format!("Downloading {}/{} ({mb} MB)", dl.repo_id, dl.filename)));
        }

        let repos = state.hf_repos.clone();
        for repo in repos {
            let sub = format!("{} downloads  |  {} likes", repo.downloads, repo.likes);
            let selected = state.hf_selected_repo.as_deref() == Some(&repo.id);
            setting_row(ui, theme, None, &repo.id, Some(&sub), |ui| {
                let lbl = if selected { "Selected" } else { "Files" };
                if pill_button(ui, theme, lbl, false, !state.hf_loading_files).clicked() {
                    state.load_hf_files(repo.id.clone());
                }
            });
            if selected {
                if state.hf_loading_files {
                    note(ui, theme, "Loading GGUF shards...");
                } else {
                    let files = state.hf_files.clone();
                    if files.is_empty() {
                        note(ui, theme, "No .gguf or .bin files found in this repo.");
                    } else {
                        for f in files.into_iter().take(12) {
                            let bytes = f.size.unwrap_or(0);
                            let ram = estimate_ram_mb(bytes);
                            let size_label = format!("{} MB disk  |  ~{} MB RAM", bytes / (1024 * 1024), ram);
                            let busy = state.hf_download.is_some();
                            setting_row(ui, theme, None, &f.rfilename, Some(&size_label), |ui| {
                                if pill_button(ui, theme, "Download", false, !busy).clicked() {
                                    state.download_hf_file(repo.id.clone(), f.clone());
                                }
                            });
                        }
                    }
                }
            }
        }
    });
}

fn draw_limits_card(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    caption(ui, theme, "Memory & Quota Guards");
    card_frame(theme).show(ui, |ui| {
        setting_row(ui, theme, None, "Auto-unload idle local model", Some("Frees llama.cpp RAM after inactivity"), |ui| {
            for (lbl, secs) in [("Never", 0u64), ("1m", 60), ("5m", 300), ("15m", 900)] {
                let active = state.config.auto_unload_idle_secs == secs;
                let tag = if active { format!("[{lbl}]") } else { lbl.into() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.auto_unload_idle_secs = secs;
                }
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Max output tokens per turn", None, |ui| {
            for tok in [8192u32, 4096, 2048, 1024] {
                let tag = if state.config.max_tokens == tok { format!("[{tok}]") } else { tok.to_string() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.max_tokens = tok;
                }
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Daily request quota", Some(&format!("{} used today", state.usage.used_today())), |ui| {
            for cap in [2000u32, 500, 100] {
                let tag = if state.config.daily_limit == cap { format!("[{cap}]") } else { cap.to_string() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.daily_limit = cap;
                }
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Unload local server process now", Some("Stops background llama-server immediately"), |ui| {
            if pill_button(ui, theme, "Unload Now", true, true).clicked() {
                state.llama_server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                state.notice = Some("Stopped local llama-server".into());
            }
        });
    });
}

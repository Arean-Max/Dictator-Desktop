use dictator_models::{curated_presets, HfModelFile};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, Sense, Stroke, Ui,
    Vec2,
};

use crate::icons::paint_neural_orb;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, ModalState, ModelTargetSlot};
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, card, inset_divider, note, pill_button, primary_pill_button, reg_text,
    selectable_row,
};

pub fn draw_modals(ctx: &egui::Context, theme: MonoTheme, state: &mut AppState) {
    let Some(current) = state.active_modal.clone() else {
        return;
    };
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.active_modal = None;
        return;
    }

    let screen = ctx.content_rect();
    let backdrop = egui::Area::new(egui::Id::unique("dictator_modal_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(if theme.dark { 150 } else { 72 }),
            );
            if resp.clicked() {
                state.active_modal = None;
            }
        });
    ctx.move_to_top(backdrop.response.layer_id);

    let width = match &current {
        ModalState::ModelPicker { .. } => 430.0f32.min(screen.width() - 40.0),
        ModalState::About => 330.0f32.min(screen.width() - 40.0),
        _ => 360.0f32.min(screen.width() - 40.0),
    };
    let pos = egui::pos2(
        screen.center().x - width * 0.5,
        (screen.center().y - 190.0).max(screen.top() + 36.0),
    );
    let surface = if theme.dark {
        Color32::from_rgb(26, 26, 28)
    } else {
        Color32::WHITE
    };

    let dialog = egui::Area::new(egui::Id::unique("dictator_modal_dialog"))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(surface)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 28,
                    spread: 2,
                    color: Color32::from_black_alpha(if theme.dark { 130 } else { 42 }),
                })
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    match current {
                        ModalState::About => draw_about(ui, theme, state),
                        ModalState::ModelPicker { slot, filter } => {
                            draw_model_picker(ui, theme, state, slot, filter);
                        }
                        ModalState::ConfirmResetMemory => {
                            draw_confirm_reset_memory(ui, theme, state);
                        }
                        ModalState::ConfirmDisconnectTelegram => {
                            draw_confirm_disconnect(ui, theme, state);
                        }
                    }
                });
        });
    ctx.move_to_top(dialog.response.layer_id);
}

fn draw_about(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let os_name = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Desktop"
    };
    ui.vertical_centered(|ui| {
        paint_neural_orb(ui, theme, state.anim_start.elapsed().as_secs_f32(), state.agent_running);
        ui.add_space(6.0);
        ui.label(bold_text("Dictator", 20.0, theme.text));
        ui.add_space(2.0);
        let ver = env!("CARGO_PKG_VERSION");
        ui.label(reg_text(
            &format!(
                "{} {ver} ({})",
                tr(lang, "Версия", "Version"),
                tr(lang, "локальная сборка", "local build")
            ),
            12.5,
            theme.muted,
        ));
        ui.add_space(6.0);
        ui.label(reg_text(
            &format!("{os_name} · Rust · Zero Telemetry · MIT"),
            11.5,
            theme.muted,
        ));
        ui.add_space(14.0);
        ui.columns(2, |cols| {
            cols[0].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let copy_lbl = tr(lang, "Копировать", "Copy");
                if pill_button(ui, theme, copy_lbl, false, true).clicked() {
                    ui.ctx().copy_text(format!(
                        "Dictator Desktop {ver} ({os_name}, {}, {})",
                        state.config.provider,
                        if state.config.model.is_empty() { "default" } else { &state.config.model }
                    ));
                    state.notice = Some(tr(lang, "Сведения скопированы", "Copied build info").into());
                }
            });
            cols[1].with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if primary_pill_button(ui, theme, tr(lang, "Готово", "Done"), true).clicked() {
                    state.active_modal = None;
                }
            });
        });
    });
}

fn draw_model_picker(
    ui: &mut Ui,
    theme: MonoTheme,
    state: &mut AppState,
    slot: ModelTargetSlot,
    mut filter: String,
) {
    let lang = state.config.language;
    ui.horizontal(|ui| {
        let title = match slot {
            ModelTargetSlot::Main => tr(lang, "Выбор модели ИИ", "Choose AI Model"),
            ModelTargetSlot::Fast => tr(lang, "Быстрая модель", "Fast Model"),
        };
        ui.label(bold_text(title, 16.0, theme.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_button(ui, theme, tr(lang, "Закрыть", "Close"), false, true).clicked() {
                state.active_modal = None;
            }
        });
    });
    ui.add_space(8.0);
    ui.add(
        egui::TextEdit::singleline(&mut filter)
            .hint_text(tr(lang, "Поиск моделей...", "Search models..."))
            .desired_width(ui.available_width()),
    );
    let q = filter.trim().to_lowercase();
    if let Some(ModalState::ModelPicker { filter: ref mut f, .. }) = state.active_modal {
        *f = filter;
    }
    ui.add_space(8.0);

    let pid = state.config.provider.clone();
    let probed = state
        .provider_probes
        .get(&pid)
        .map(|p| p.1.clone())
        .unwrap_or_default();
    let selected = match slot {
        ModelTargetSlot::Main => state.config.model.clone(),
        ModelTargetSlot::Fast => state.config.fast_model.clone(),
    };
    let mut picked: Option<String> = None;
    let mut picked_local = None;

    egui::ScrollArea::vertical()
        .id_salt("model_picker_list")
        .min_scrolled_height(290.0)
        .max_height(340.0)
        .show(ui, |ui| {
        card(ui, theme, |ui| {
            let default_lbl = match slot {
                ModelTargetSlot::Main => tr(lang, "Лучшая доступная", "Best available"),
                ModelTargetSlot::Fast => tr(lang, "Та же, что и основная", "Same as main model"),
            };
            if q.is_empty() || default_lbl.to_lowercase().contains(&q) {
                if selectable_row(ui, theme, None, default_lbl, None, selected.is_empty(), false) {
                    picked = Some(String::new());
                }
                inset_divider(ui, theme, 0.0);
            }

            let mut any = false;
            for model in &probed {
                if !q.is_empty() && !model.to_lowercase().contains(&q) {
                    continue;
                }
                if any {
                    inset_divider(ui, theme, 0.0);
                }
                any = true;
                let sub = state.current_provider().title;
                if selectable_row(ui, theme, None, model, Some(&sub), selected == *model, false) {
                    picked = Some(model.clone());
                }
            }

            for item in &state.local_models {
                if item.is_speech {
                    continue;
                }
                if !q.is_empty() && !item.id.to_lowercase().contains(&q) {
                    continue;
                }
                if any {
                    inset_divider(ui, theme, 0.0);
                }
                any = true;
                let size_mb = item.size_bytes / (1024 * 1024);
                let sub = format!("Local GGUF · {size_mb} MB · ~{} MB RAM", item.estimated_ram_mb);
                if selectable_row(ui, theme, None, &item.id, Some(&sub), selected == item.id, false) {
                    picked_local = Some(item.clone());
                }
            }

            if !any && probed.is_empty() {
                note(
                    ui,
                    theme,
                    tr(
                        lang,
                        "Ничего не найдено. Скачайте GGUF из пресетов ниже или проверьте подключение провайдера.",
                        "No models detected yet. Pull a preset below or check your provider.",
                    ),
                );
            }
        });

        ui.add_space(8.0);
        card(ui, theme, |ui| {
            let chat_presets: Vec<_> = curated_presets()
                .into_iter()
                .filter(|p| {
                    p.kind == "chat"
                        && (q.is_empty()
                            || p.label.to_lowercase().contains(&q)
                            || p.repo_id.to_lowercase().contains(&q))
                })
                .collect();
            for (i, preset) in chat_presets.into_iter().enumerate() {
                if i > 0 {
                    inset_divider(ui, theme, 0.0);
                }
                let busy = state.hf_download.is_some();
                let meta = format!("~{} MB RAM · {}", preset.min_ram_mb, preset.repo_id);
                crate::widgets::setting_row(ui, theme, None, preset.label, Some(&meta), |ui| {
                    if pill_button(ui, theme, tr(lang, "Скачать GGUF", "Pull GGUF"), false, !busy).clicked() {
                        state.download_hf_file(
                            preset.repo_id.into(),
                            HfModelFile {
                                rfilename: preset.filename.into(),
                                size: None,
                                sha256: None,
                            },
                        );
                        state.section = Section::Model;
                        state.active_modal = None;
                    }
                });
            }
        });
    });

    if let Some(m) = picked {
        match slot {
            ModelTargetSlot::Main => state.config.model = m,
            ModelTargetSlot::Fast => state.config.fast_model = m,
        }
        state.sync_proxy_target();
        state.sync_ipc_snapshot();
        state.active_modal = None;
    } else if let Some(item) = picked_local {
        match slot {
            ModelTargetSlot::Main => state.activate_local_model(&item),
            ModelTargetSlot::Fast => state.config.fast_model = item.id,
        }
        state.active_modal = None;
    }
}

fn draw_confirm_reset_memory(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.label(bold_text(tr(lang, "Сбросить память агента?", "Reset Agent Memory?"), 16.0, theme.text));
    ui.add_space(6.0);
    ui.label(reg_text(
        tr(
            lang,
            "Все сохранённые факты, история чатов и локальный журнал активности будут очищены.",
            "All saved memories, local chat history, and activity logs will be cleared.",
        ),
        12.5,
        theme.muted,
    ));
    ui.add_space(14.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if pill_button(ui, theme, tr(lang, "Сбросить", "Reset"), true, true).clicked() {
            let now = AppState::now_secs();
            if let Some(store) = &state.memory_store {
                if let Err(err) = store.clear_memories() {
                    state.error = Some(err.to_string());
                    return;
                }
                let _ = store.clear_activity();
            }
            state.usage.clear_at(now);
            state.reset_chat_session();
            state.reload_memories();
            state.reload_activities();
            state.notice = Some(tr(lang, "Память агента очищена", "Agent memory cleared").into());
            state.active_modal = None;
        }
        ui.add_space(6.0);
        if pill_button(ui, theme, tr(lang, "Отмена", "Cancel"), false, true).clicked() {
            state.active_modal = None;
        }
    });
    let _ = (Align2::CENTER_CENTER, Rect::NOTHING, Vec2::ZERO, CursorIcon::Default);
}

fn draw_confirm_disconnect(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    ui.label(bold_text(tr(lang, "Отключить Telegram?", "Disconnect Telegram?"), 16.0, theme.text));
    ui.add_space(6.0);
    ui.label(reg_text(
        tr(
            lang,
            "Агент перестанет отвечать в Telegram, пока вы снова не привяжете владельца.",
            "The agent will stop replying in Telegram until you pair again.",
        ),
        12.5,
        theme.muted,
    ));
    ui.add_space(14.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if pill_button(ui, theme, tr(lang, "Отключить", "Disconnect"), true, true).clicked() {
            state.telegram.owner = None;
            state.save_telegram_state();
            state.stop_telegram_bot();
            state.notice = Some(tr(lang, "Telegram отключён", "Disconnected Telegram").into());
            state.active_modal = None;
        }
        ui.add_space(6.0);
        if pill_button(ui, theme, tr(lang, "Отмена", "Cancel"), false, true).clicked() {
            state.active_modal = None;
        }
    });
}

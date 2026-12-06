use dictator_core::SandboxMode;
use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Frame, Margin, RichText, Stroke, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, choice_tabs, inset_divider, mono_switch, note, page_header,
    pill_button, progress_meter, reg_text, segmented_tabs, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Computer.icon(),
        tr(lang, "Компьютер", "Computer"),
        tr(lang, "Изолированная среда агента. Наблюдайте, управляйте и запускайте команды.", "Isolated sandbox environment. Monitor, control, and manage tools."),
    );

    let tabs = match lang {
        dictator_core::UiLanguage::Ru => ["Обзор", "Рабочий стол", "Активность"],
        dictator_core::UiLanguage::En => ["Overview", "Desktop", "Activity"],
    };
    segmented_tabs(ui, theme, &tabs, &mut state.computer_tab);

    match state.computer_tab {
        0 => draw_overview(ui, theme, state),
        1 => draw_workspace(ui, theme, state),
        _ => crate::pages::activity::draw_embedded(ui, theme, state),
    }
}

fn draw_overview(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let m = state.sys_metrics.clone();

    caption(ui, theme, tr(lang, "Использование", "Usage"));
    card(ui, theme, |ui| {
        metric_row(
            ui,
            theme,
            IconKind::KeyChip,
            tr(lang, "ЦП", "CPU"),
            &format!("{} {}", m.cpu_cores, tr(lang, "ядра", "cores")),
            m.cpu_percent,
        );
        inset_divider(ui, theme, 36.0);

        metric_row(
            ui,
            theme,
            IconKind::Model,
            tr(lang, "Память", "Memory"),
            &format!("{:.1} {} {:.1} {}", m.mem_used_gb, tr(lang, "из", "of"), m.mem_total_gb, tr(lang, "ГБ", "GB")),
            m.mem_percent,
        );
        inset_divider(ui, theme, 36.0);

        metric_row(
            ui,
            theme,
            IconKind::Disk,
            tr(lang, "Диск", "Disk"),
            &format!("{:.1} {} {:.1} {}", m.disk_used_gb, tr(lang, "из", "of"), m.disk_total_gb, tr(lang, "ГБ", "GB")),
            m.disk_percent,
        );
    });
    note(
        ui,
        theme,
        tr(lang, "Работает · обновляется каждые 2 секунды", "Running · refreshes every 2 seconds"),
    );

    ui.add_space(12.0);
    Frame::NONE
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::NONE
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    setting_row(
                        ui,
                        theme,
                        Some(IconKind::Terminal),
                        tr(lang, "Управлять", "Control"),
                        Some(tr(lang, "Терминал агента в ~/work", "Agent terminal in ~/work")),
                        |ui| {
                            let caret = if state.terminal_expanded { "^" } else { "v" };
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(caret).size(12.0).color(theme.muted))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                state.terminal_expanded = !state.terminal_expanded;
                            }
                            ui.add_space(4.0);
                            for preset in ["ps", "df -h", "ls -la"] {
                                if pill_button(ui, theme, preset, false, !state.sandbox_running).clicked() {
                                    state.sandbox_cmd = preset.into();
                                    state.run_sandbox_command();
                                }
                                ui.add_space(4.0);
                            }
                        },
                    );
                });

            if state.terminal_expanded {
                let term_radius = CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 11,
                    se: 11,
                };
                Frame::NONE
                    .fill(Color32::from_rgb(13, 13, 14))
                    .corner_radius(term_radius)
                    .inner_margin(Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for line in state.terminal_log.iter().rev().take(12).rev() {
                            let color = if line.starts_with("~/work $") {
                                Color32::WHITE
                            } else if line.starts_with("err:") || line.starts_with("error:") {
                                Color32::from_rgb(245, 92, 107)
                            } else {
                                Color32::from_rgb(160, 165, 172)
                            };
                            ui.label(RichText::new(line).monospace().size(12.0).color(color));
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("~/work $").monospace().size(12.0).color(Color32::WHITE));
                            let enter = ui
                                .add(
                                    egui::TextEdit::singleline(&mut state.sandbox_cmd)
                                        .text_color(Color32::WHITE)
                                        .frame(Frame::NONE)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_width(ui.available_width() - 8.0),
                                )
                                .lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if enter && !state.sandbox_running {
                                state.run_sandbox_command();
                            }
                        });
                    });
            }
        });
}

fn metric_row(ui: &mut Ui, theme: MonoTheme, icon: IconKind, label: &str, sub: &str, pct: u8) {
    setting_row(ui, theme, Some(icon), label, Some(sub), |ui| {
        ui.label(reg_text(&format!("{pct}%"), 12.5, theme.text));
        ui.add_space(10.0);
        progress_meter(ui, theme, pct as f32 / 100.0, 125.0);
    });
}

fn draw_workspace(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Рабочий стол агента", "Agent Desktop"));
    card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            let (thumb_rect, resp) = ui.allocate_exact_size(egui::Vec2::new(224.0, 134.0), egui::Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(thumb_rect, CornerRadius::same(8), Color32::from_rgb(13, 13, 14));
            if let Some((fname, body)) = &state.computer_selected_file {
                let preview_rect = thumb_rect.shrink(8.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(preview_rect));
                child.label(RichText::new(fname).monospace().size(10.5).color(theme.ok));
                let snippet: String = body.chars().take(180).collect();
                child.label(RichText::new(snippet).monospace().size(10.0).color(Color32::WHITE));
            } else {
                let inner = egui::Rect::from_center_size(thumb_rect.center(), egui::Vec2::splat(30.0));
                crate::icons::draw_icon(ui.painter(), inner, IconKind::Computer, Color32::from_white_alpha(128));
            }
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.add_space(16.0);
                ui.label(bold_text(tr(lang, "Рабочий стол песочницы", "The agent's sandbox workspace"), 14.0, theme.text));
                ui.label(reg_text(
                    &format!(
                        "{:?} · {} {} · {} {}",
                        state.backend,
                        state.workspace_files.len(),
                        tr(lang, "файлов", "files"),
                        state.tasks.len(),
                        tr(lang, "задач", "tasks")
                    ),
                    11.5,
                    theme.muted,
                ));
                ui.add_space(6.0);
                if pill_button(ui, theme, tr(lang, "Терминал", "Open Console"), false, true).clicked() {
                    state.computer_tab = 0;
                }
            });
            if resp.clicked() {
                state.computer_tab = 0;
            }
        });
    });

    caption(ui, theme, tr(lang, "Изоляция и сеть", "Isolation & Network"));
    card(ui, theme, |ui| {
        let backend_note = format!("Driver: {:?}", state.backend);
        let modes = [
            SandboxMode::Auto,
            SandboxMode::Bubblewrap,
            SandboxMode::Container,
            SandboxMode::Process,
        ];
        let mut mode_idx = modes.iter().position(|m| *m == state.config.sandbox_mode).unwrap_or(0);
        setting_row(ui, theme, None, tr(lang, "Режим песочницы", "Sandbox Mode"), Some(&backend_note), |ui| {
            if choice_tabs(ui, theme, &["Auto", "bwrap", "Container", "Process"], &mut mode_idx) {
                state.config.sandbox_mode = modes[mode_idx];
            }
        });
        inset_divider(ui, theme, 0.0);

        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Доступ в интернет внутри песочницы", "Sandbox Internet Access"),
            Some(tr(lang, "Отключён по умолчанию (--unshare-net / --network none)", "Blocked by default (--unshare-net / --network none)")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.internet_access, true);
            },
        );
        inset_divider(ui, theme, 0.0);

        let caps = [256u32, 512, 1024, 2048];
        let mut cap_idx = caps.iter().position(|c| *c == state.config.sandbox_memory_mb).unwrap_or(1);
        setting_row(ui, theme, None, tr(lang, "Лимит памяти песочницы", "Memory Cap"), None, |ui| {
            if choice_tabs(ui, theme, &["256 MB", "512 MB", "1024 MB", "2048 MB"], &mut cap_idx) {
                state.config.sandbox_memory_mb = caps[cap_idx];
            }
        });
    });

    caption(ui, theme, tr(lang, "Рабочая папка ~/work", "Workspace Folder"));
    card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(state.paths.data_dir.display().to_string()).size(11.5).color(theme.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, tr(lang, "Обновить", "Refresh"), false, true).clicked() {
                    state.refresh_workspace_files();
                }
                if pill_button(ui, theme, tr(lang, "Приватность", "Privacy"), false, true).clicked() {
                    state.section = Section::Privacy;
                }
            });
        });
        if state.workspace_files.is_empty() {
            note(ui, theme, tr(lang, "Рабочая папка пока пуста.", "Workspace directory is empty."));
        } else {
            ui.add_space(4.0);
            let files = state.workspace_files.clone();
            ui.horizontal_wrapped(|ui| {
                for entry in files {
                    if pill_button(ui, theme, &entry, false, true).clicked() {
                        if let Ok(p) = dictator_guard::sanitize::resolve_under(&state.paths.data_dir, &entry)
                            && let Ok(bytes) = std::fs::read(p)
                        {
                            let cap = bytes.len().min(4096);
                            state.computer_selected_file =
                                Some((entry, String::from_utf8_lossy(&bytes[..cap]).into_owned()));
                        }
                    }
                }
            });
        }
    });
}

use dictator_core::SandboxMode;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, primary_pill_button, progress_meter, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Computer.icon(),
        tr(lang, "Компьютер", "Computer"),
        &format!(
            "{} ({:?}). {}",
            tr(lang, "Изолированная среда агента", "Isolated sandbox environment"),
            state.backend,
            tr(lang, "Наблюдайте, управляйте и запускайте команды.", "Inspect resources and run sandboxed commands.")
        ),
    );

    let tabs = match lang {
        dictator_core::UiLanguage::Ru => ["Обзор", "Рабочий стол", "Активность"],
        dictator_core::UiLanguage::En => ["Overview", "Workspace", "Activity"],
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
    card_frame(theme).show(ui, |ui| {
        metric_row(
            ui,
            theme,
            IconKind::KeyChip,
            tr(lang, "ЦП", "CPU"),
            &format!("{} {}", m.cpu_cores, tr(lang, "ядра", "cores")),
            m.cpu_percent,
        );
        divider(ui, theme);

        metric_row(
            ui,
            theme,
            IconKind::Model,
            tr(lang, "Память", "Memory"),
            &format!("{:.1} {} {:.1} GB", m.mem_used_gb, tr(lang, "из", "of"), m.mem_total_gb),
            m.mem_percent,
        );
        divider(ui, theme);

        metric_row(
            ui,
            theme,
            IconKind::Disk,
            tr(lang, "Диск", "Disk"),
            &format!("{:.1} {} {:.1} GB", m.disk_used_gb, tr(lang, "из", "of"), m.disk_total_gb),
            m.disk_percent,
        );
    });

    caption(ui, theme, "");
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Terminal),
            tr(lang, "Управлять", "Control"),
            Some(tr(lang, "Терминал агента в ~/work (песочница)", "Agent sandbox terminal in ~/work")),
            |ui| {
                if pill_button(ui, theme, tr(lang, "Настройки песочницы", "Sandbox Config"), false, true).clicked() {
                    state.computer_tab = 1;
                }
            },
        );
        ui.add_space(6.0);

        Frame::NONE
            .fill(Color32::from_rgb(12, 12, 14))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 10))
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
                                .desired_width(ui.available_width() - 95.0),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (enter || primary_pill_button(ui, theme, tr(lang, "Выполнить", "Run"), !state.sandbox_running).clicked())
                        && !state.sandbox_running
                    {
                        state.run_sandbox_command();
                    }
                });
            });
    });
}

fn metric_row(ui: &mut Ui, theme: MonoTheme, icon: IconKind, label: &str, sub: &str, pct: u8) {
    setting_row(ui, theme, Some(icon), label, Some(sub), |ui| {
        ui.label(RichText::new(format!("{pct}%")).size(12.5).color(theme.text));
        ui.add_space(10.0);
        progress_meter(ui, theme, pct as f32 / 100.0, 125.0);
    });
}

fn draw_workspace(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Изоляция и сеть", "Isolation & Network"));
    card_frame(theme).show(ui, |ui| {
        let backend_note = format!("Driver: {:?}", state.backend);
        setting_row(ui, theme, None, tr(lang, "Режим песочницы", "Sandbox Mode"), Some(&backend_note), |ui| {
            for (lbl, mode) in [
                ("Auto", SandboxMode::Auto),
                ("bwrap", SandboxMode::Bubblewrap),
                ("Container", SandboxMode::Container),
                ("Process", SandboxMode::Process),
            ] {
                let tag = if state.config.sandbox_mode == mode { format!("[{lbl}]") } else { lbl.into() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.sandbox_mode = mode;
                }
            }
        });
        divider(ui, theme);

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
        divider(ui, theme);

        setting_row(ui, theme, None, tr(lang, "Лимит памяти песочницы", "Memory Cap"), None, |ui| {
            for mb in [256u32, 512, 1024, 2048] {
                let tag = if state.config.sandbox_memory_mb == mb { format!("[{mb} MB]") } else { format!("{mb} MB") };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.sandbox_memory_mb = mb;
                }
            }
        });
    });

    caption(ui, theme, tr(lang, "Рабочая папка ~/work", "Workspace Folder"));
    card_frame(theme).show(ui, |ui| {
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
            ui.horizontal_wrapped(|ui| {
                for entry in &state.workspace_files {
                    ui.label(RichText::new(entry).monospace().size(11.5).color(theme.text));
                }
            });
        }
    });
}

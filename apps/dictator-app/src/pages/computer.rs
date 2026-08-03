use dictator_core::SandboxMode;
use eframe::egui::{self, RichText, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_amber, accent_mint, accent_rose, MonoTheme};
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Computer.accent(),
        Section::Computer.glyph(),
        "Computer",
        "Host memory usage, sandbox isolation, and workspace execution",
    );

    caption(ui, theme, "Host RAM & Isolation");
    card_frame(theme).show(ui, |ui| {
        let total = state.host_stats.total_mb.max(1);
        let used = total.saturating_sub(state.host_stats.available_mb);
        let ratio = (used as f32 / total as f32).clamp(0.0, 1.0);
        ui.label(
            RichText::new(format!(
                "System RAM: {} MB used / {} MB free ({} MB total)",
                used, state.host_stats.available_mb, total
            ))
            .size(12.5)
            .color(theme.text),
        );
        ui.add_space(4.0);
        ui.add(egui::ProgressBar::new(ratio).text(format!("{:.0}% host RAM in use", ratio * 100.0)));
        divider(ui, theme);

        let backend_note = format!("Active host isolation driver: {:?}", state.backend);
        setting_row(ui, theme, None, "Sandbox Backend", Some(&backend_note), |ui| {
            let modes = [
                ("Auto", SandboxMode::Auto),
                ("bwrap", SandboxMode::Bubblewrap),
                ("Container", SandboxMode::Container),
                ("Process", SandboxMode::Process),
            ];
            for (lbl, mode) in modes {
                let tag = if state.config.sandbox_mode == mode { format!("[{lbl}]") } else { lbl.into() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.sandbox_mode = mode;
                }
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Sandbox Internet Access", Some("Blocked by default (--unshare-net / --network none)"), |ui| {
            mono_switch(ui, theme, &mut state.config.internet_access, true);
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Memory Cap", None, |ui| {
            for mb in [256u32, 512, 1024, 2048] {
                let tag = if state.config.sandbox_memory_mb == mb { format!("[{mb} MB]") } else { format!("{mb} MB") };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.sandbox_memory_mb = mb;
                }
            }
        });
    });

    caption(ui, theme, "Run Sandboxed Command");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut state.sandbox_cmd)
                        .hint_text("Enter command to run inside workspace sandbox")
                        .desired_width(380.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || pill_button(ui, theme, "Run Isolated", false, !state.sandbox_running).clicked())
                && !state.sandbox_running
            {
                state.run_sandbox_command();
            }
        });

        if state.sandbox_running {
            note(ui, theme, "Executing command inside isolated sandbox...");
        } else if let Some(out) = &state.sandbox_output {
            ui.add_space(6.0);
            let badge_color = if out.exit_code == 0 {
                accent_mint()
            } else if out.timed_out {
                accent_amber()
            } else {
                accent_rose()
            };
            ui.label(
                RichText::new(format!("Exit code: {}  |  timed_out: {}", out.exit_code, out.timed_out))
                    .size(12.0)
                    .strong()
                    .color(badge_color),
            );
            if !out.stdout.is_empty() {
                ui.label(RichText::new(&out.stdout).monospace().size(11.5).color(theme.text));
            }
            if !out.stderr.is_empty() {
                ui.label(RichText::new(&out.stderr).monospace().size(11.5).color(accent_rose()));
            }
        } else {
            note(ui, theme, "Output is truncated safely at 60,000 characters.");
        }
    });

    caption(ui, theme, "Workspace Folder");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(state.paths.data_dir.display().to_string()).size(11.5).color(theme.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, theme, "Refresh", false, true).clicked() {
                    state.refresh_workspace_files();
                }
            });
        });
        if state.workspace_files.is_empty() {
            note(ui, theme, "Workspace directory is empty.");
        } else {
            ui.horizontal_wrapped(|ui| {
                for entry in &state.workspace_files {
                    ui.label(RichText::new(entry).monospace().size(11.5).color(theme.text));
                }
            });
        }
    });
}

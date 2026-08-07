use dictator_sandbox::open_https_url;
use eframe::egui::{self, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::System.accent(),
        Section::System.glyph(),
        "System",
        "Typed host actions, desktop startup behavior, and safe browser launch",
    );

    caption(ui, theme, "Host Permissions");
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            None,
            "Auto-approve safe read actions",
            Some("Disabled by default; bypassed completely when Lockdown Mode is active"),
            |ui| {
                mono_switch(ui, theme, &mut state.config.auto_approve, !state.config.lockdown);
            },
        );
        divider(ui, theme);

        setting_row(
            ui,
            theme,
            None,
            "Launch at login",
            Some("Start background agent silently on desktop login"),
            |ui| {
                mono_switch(ui, theme, &mut state.config.launch_at_login, true);
            },
        );
        divider(ui, theme);

        setting_row(
            ui,
            theme,
            None,
            "Local IPC Socket / Pipe",
            Some(&state.paths.ipc_endpoint()),
            |ui| {
                if pill_button(ui, theme, "Copy", false, true).clicked() {
                    ui.ctx().copy_text(state.paths.ipc_endpoint());
                    state.notice = Some("Copied IPC endpoint".into());
                }
            },
        );
    });

    caption(ui, theme, "Safe Browser Launch (SSRF Protected)");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.system_url_input)
                    .hint_text("https://example.com")
                    .desired_width(340.0),
            );
            if pill_button(ui, theme, "Open URL", false, !state.system_url_input.trim().is_empty()).clicked() {
                let url = state.system_url_input.trim().to_string();
                match open_https_url(&url) {
                    Ok(()) => {
                        state.record_activity("system", "ok", &format!("opened {url}"));
                        state.notice = Some("Opened clean HTTPS URL".into());
                    }
                    Err(err) => state.error = Some(err.to_string()),
                }
            }
        });
        note(ui, theme, "Rejects file://, localhost/private IPs, and non-HTTPS links.");
    });
}

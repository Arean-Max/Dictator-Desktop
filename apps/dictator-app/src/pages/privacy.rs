use eframe::egui::{RichText, Ui};

use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_mint, accent_rose, MonoTheme};
use crate::widgets::{caption, card_frame, divider, mono_switch, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Privacy.accent(),
        Section::Privacy.glyph(),
        "Privacy & Security",
        "Zero telemetry audit, network isolation, and emergency lockdown control",
    );

    caption(ui, theme, "Telemetry & Network Audit");
    card_frame(theme).show(ui, |ui| {
        for (idx, (label, detail, val)) in [
            ("Telemetry Beacons", "No AppCenter, Firebase, or analytics SDKs linked", "0"),
            ("Remote Crash Reporting", "Local 256-line redacted journal only", "Removed"),
            ("Personal Session Safety", "Telegram uses isolated @BotFather token", "Bot API"),
            (
                "Sandbox Network",
                "Isolates container/bwrap commands from LAN and Internet",
                if state.config.internet_access { "Enabled" } else { "Blocked" },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if idx > 0 {
                divider(ui, theme);
            }
            setting_row(ui, theme, None, label, Some(detail), |ui| {
                ui.label(RichText::new(val).size(12.0).strong().color(accent_mint()));
            });
        }
    });

    caption(ui, theme, "Lockdown Mode");
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            None,
            "Enable Emergency Lockdown",
            Some("Forces all Telegram and host Allow rules back to interactive confirmation"),
            |ui| {
                mono_switch(ui, theme, &mut state.config.lockdown, true);
            },
        );
        divider(ui, theme);

        if state.config.lockdown {
            ui.label(
                RichText::new("LOCKDOWN ACTIVE: Automatic approvals and remembered permissions are suspended.")
                    .size(12.0)
                    .strong()
                    .color(accent_rose()),
            );
            divider(ui, theme);
        }

        setting_row(ui, theme, None, "Quick Safe Reset", Some("Disables sandbox internet access and stops active Telegram bot"), |ui| {
            if pill_button(ui, theme, "Harden Now", true, true).clicked() {
                state.config.internet_access = false;
                state.config.auto_approve = false;
                state.config.lockdown = true;
                state.stop_telegram_bot();
                state.lock_vault();
                state.notice = Some("Hardened privacy settings and locked vault".into());
            }
        });
    });
}

use dictator_sandbox::open_https_url;
use eframe::egui::{self, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card, inset_divider, mono_switch, note, page_header, pill_button,
    primary_pill_button, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::System.icon(),
        Section::System.title(lang),
        tr(lang, "Системные разрешения, автозапуск и безопасное открытие ссылок", "Host permissions, desktop startup, and SSRF-safe URL launch"),
    );

    caption(ui, theme, tr(lang, "Разрешения хоста", "Host Permissions"));
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::System),
            tr(lang, "Автоподтверждение безопасного чтения", "Auto-approve safe read actions"),
            Some(tr(lang, "Выключено по умолчанию; полностью блокируется в режиме Lockdown", "Disabled by default; bypassed when Lockdown Mode is active")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.auto_approve, !state.config.lockdown);
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Power),
            tr(lang, "Запускать при входе в систему", "Launch at login"),
            Some(tr(lang, "Автозапуск фонового демона (proxy + IPC)", "Start background daemon silently on desktop login")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.launch_at_login, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(ui, theme, Some(IconKind::Terminal), tr(lang, "Локальный IPC сокет / канал", "Local IPC Socket / Pipe"), Some(&state.paths.ipc_endpoint()), |ui| {
            if pill_button(ui, theme, tr(lang, "Копировать", "Copy"), false, true).clicked() {
                ui.ctx().copy_text(state.paths.ipc_endpoint());
                state.notice = Some(tr(lang, "IPC-адрес скопирован", "Copied IPC endpoint").into());
            }
        });
        inset_divider(ui, theme, 36.0);

        setting_row(ui, theme, Some(IconKind::Privacy), tr(lang, "Приватность и Lockdown", "Privacy & Lockdown"), Some(tr(lang, "Аудит телеметрии и экстренная блокировка правил", "Zero-telemetry check and emergency lockdown")), |ui| {
            if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                state.section = Section::Privacy;
            }
        });
    });

    caption(ui, theme, tr(lang, "Безопасное открытие HTTPS (защита от SSRF)", "Safe Browser Launch (SSRF Protected)"));
    card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.system_url_input)
                    .hint_text("https://example.com")
                    .desired_width((ui.available_width() - 135.0).max(220.0)),
            );
            if primary_pill_button(ui, theme, tr(lang, "Открыть URL", "Open URL"), !state.system_url_input.trim().is_empty()).clicked() {
                let url = state.system_url_input.trim().to_string();
                match open_https_url(&url) {
                    Ok(()) => {
                        state.record_activity("system", "ok", &format!("opened {url}"));
                        state.notice = Some(tr(lang, "HTTPS-ссылка открыта", "Opened clean HTTPS URL").into());
                    }
                    Err(err) => state.error = Some(err.to_string()),
                }
            }
        });
        note(ui, theme, tr(lang, "Блокирует file://, localhost/приватные IP и ссылки без HTTPS.", "Rejects file://, localhost/private IPs, and non-HTTPS links."));
    });
}

use dictator_sandbox::open_https_url;
use eframe::egui::Ui;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, ModalState};
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card, inset_divider, mono_switch, page_header, pill_button, primary_pill_button,
    setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Updates.icon(),
        tr(lang, "Обновления", "Updates"),
        tr(
            lang,
            "Новые версии локальных движков и самого Dictator.",
            "Runtime binaries and Dictator application updates.",
        ),
    );

    caption(ui, theme, tr(lang, "Локальные движки и агент", "Agent & Local Runtimes"));
    card(ui, theme, |ui| {
        let llama_ok = state.binary_available("llama-server");
        let whisper_ok = state.binary_available("whisper-cli");
        let runtime_sub = format!(
            "llama-server: {}  ·  whisper-cli: {}",
            if llama_ok { tr(lang, "Готов", "Ready") } else { tr(lang, "Не найден", "Missing") },
            if whisper_ok { tr(lang, "Готов", "Ready") } else { tr(lang, "Не найден", "Missing") },
        );
        setting_row(
            ui,
            theme,
            Some(IconKind::Sparkle),
            tr(lang, "Локальный инференс и речь", "Local LLM & Speech Engines"),
            Some(&runtime_sub),
            |ui| {
                let can_install = !state.config.is_remote_backend();
                if !llama_ok && pill_button(ui, theme, tr(lang, "Скачать llama.cpp", "Install llama.cpp"), false, can_install).clicked() {
                    state.install_runtime_engine("llama-server");
                }
                if !whisper_ok && pill_button(ui, theme, tr(lang, "Скачать Whisper", "Install Whisper"), false, can_install).clicked() {
                    state.install_runtime_engine("whisper-cli");
                }
                if llama_ok && whisper_ok {
                    if pill_button(ui, theme, tr(lang, "Обновить кэш", "Refresh"), false, can_install).clicked() {
                        state.refresh_local_models();
                        state.notice = Some(tr(lang, "Локальные движки проверены", "Runtime engines verified").into());
                    }
                }
            },
        );
        if state.config.is_remote_backend() {
            inset_divider(ui, theme, 36.0);
            ui.label(
                eframe::egui::RichText::new(tr(
                    lang,
                    "Обновления локального агента, движков и речи отключены в режиме Remote SSH.",
                    "Local engine, voice, and agent updates are disabled in Remote SSH mode.",
                ))
                .size(11.5)
                .color(theme.muted),
            );
        }
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Tray),
            tr(lang, "Автопроверка локальных релизов", "Check for updates automatically"),
            Some(tr(
                lang,
                "Отключено по умолчанию для нулевой сетевой активности в фоне",
                "Disabled by default for zero silent background connections",
            )),
            |ui| {
                mono_switch(ui, theme, &mut state.config.auto_check_updates, true);
            },
        );
    });

    caption(ui, theme, "Dictator Desktop");
    card(ui, theme, |ui| {
        let detail = match &state.app_update_info {
            Some(info) if info.update_available => format!(
                "{}: {} ({})",
                tr(lang, "Доступна версия", "Available"),
                info.latest_tag,
                tr(lang, "релиз на GitHub", "GitHub release")
            ),
            Some(info) => format!(
                "{}: {}",
                tr(lang, "Установлена актуальная версия", "Up to date"),
                info.latest_tag
            ),
            None => format!(
                "{} {} · {} (MIT)",
                tr(lang, "Сборка", "Build"),
                env!("CARGO_PKG_VERSION"),
                tr(lang, "нулевая телеметрия", "zero telemetry")
            ),
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Updates),
            &format!("Dictator {}", env!("CARGO_PKG_VERSION")),
            Some(&detail),
            |ui| {
                if let Some(info) = &state.app_update_info
                    && info.update_available
                {
                    if primary_pill_button(ui, theme, tr(lang, "Открыть релиз", "Open Release"), true).clicked() {
                        let _ = open_https_url(&info.release_url);
                    }
                    ui.add_space(6.0);
                }
                let check_lbl = if state.app_update_checking {
                    tr(lang, "Проверка...", "Checking...")
                } else {
                    tr(lang, "Проверить обновления", "Check for Updates")
                };
                if pill_button(ui, theme, check_lbl, false, !state.app_update_checking).clicked() {
                    state.check_github_updates();
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        setting_row(
            ui,
            theme,
            Some(IconKind::Home),
            tr(lang, "О программе Dictator", "About Dictator"),
            Some(tr(lang, "Версия, платформа и сведения о сборке", "Build metadata, OS info, and license")),
            |ui| {
                if pill_button(ui, theme, tr(lang, "Открыть", "Open"), false, true).clicked() {
                    state.active_modal = Some(ModalState::About);
                }
            },
        );
    });
}

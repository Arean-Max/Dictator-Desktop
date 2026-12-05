use eframe::egui::{RichText, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, inset_divider, mono_switch, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Privacy.icon(),
        tr(lang, "Приватность и безопасность", "Privacy & Security"),
        tr(lang, "Отсутствие телеметрии, изоляция сети и режим экстренной блокировки", "Zero telemetry audit, network isolation, and emergency lockdown"),
    );

    caption(ui, theme, tr(lang, "Аудит телеметрии и сети", "Telemetry & Network Audit"));
    card_frame(theme).show(ui, |ui| {
        for (idx, (label, detail, val)) in [
            (
                tr(lang, "Модули телеметрии", "Telemetry Beacons"),
                tr(lang, "AppCenter, Firebase и рекламные SDK полностью удалены", "No AppCenter, Firebase, or analytics SDKs linked"),
                "0",
            ),
            (
                tr(lang, "Отправка отчётов о сбоях", "Remote Crash Reporting"),
                tr(lang, "Только локальный журнал из 256 строк с авто-очисткой секретов", "Local 256-line redacted journal only"),
                tr(lang, "Отключено", "Removed"),
            ),
            (
                tr(lang, "Сохранность личной сессии", "Personal Session Safety"),
                tr(lang, "Telegram работает строго через токен @BotFather", "Telegram uses isolated @BotFather token"),
                "Bot API",
            ),
            (
                tr(lang, "Сеть в песочнице", "Sandbox Network"),
                tr(lang, "Изолирует команды bwrap/контейнеров от LAN и интернета", "Isolates container/bwrap commands from LAN and Internet"),
                if state.config.internet_access { tr(lang, "Вкл", "Enabled") } else { tr(lang, "Блок", "Blocked") },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if idx > 0 {
                inset_divider(ui, theme, 36.0);
            }
            setting_row(ui, theme, Some(IconKind::Privacy), label, Some(detail), |ui| {
                ui.label(RichText::new(val).size(12.0).strong().color(theme.ok));
            });
        }
    });

    caption(ui, theme, tr(lang, "Экстренный режим (Lockdown)", "Lockdown Mode"));
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Privacy),
            tr(lang, "Включить режим Lockdown", "Enable Emergency Lockdown"),
            Some(tr(lang, "Переводит все автоматические разрешения Allow обратно в Ask", "Forces all Telegram and host Allow rules back to confirmation")),
            |ui| {
                mono_switch(ui, theme, &mut state.config.lockdown, true);
            },
        );
        inset_divider(ui, theme, 36.0);

        if state.config.lockdown {
            ui.label(
                RichText::new(tr(lang, "LOCKDOWN АКТИВЕН: автоподтверждения отключены.", "LOCKDOWN ACTIVE: automatic approvals suspended."))
                    .size(12.0)
                    .strong()
                    .color(theme.danger),
            );
            inset_divider(ui, theme, 0.0);
        }

        setting_row(
            ui,
            theme,
            Some(IconKind::Power),
            tr(lang, "Быстрая жёсткая блокировка", "Quick Safe Reset"),
            Some(tr(lang, "Выключает интернет в песочнице, останавливает бота и запирает хранилище", "Disables internet access, stops Telegram bot, locks vault")),
            |ui| {
                if pill_button(ui, theme, tr(lang, "Заблокировать всё", "Harden Now"), true, true).clicked() {
                    state.config.internet_access = false;
                    state.config.auto_approve = false;
                    state.config.lockdown = true;
                    state.stop_telegram_bot();
                    state.lock_vault();
                    state.notice = Some(tr(lang, "Настройки безопасности усилены", "Hardened settings and locked vault").into());
                }
            },
        );
    });
}

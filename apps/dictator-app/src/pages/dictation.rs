use eframe::egui::{self, CornerRadius, CursorIcon, Frame, Margin, RichText, Sense, Stroke, Ui};

use crate::dot_scope_view::paint_dot_scope;
use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Dictation.icon(),
        tr(lang, "Диктовка", "Dictation"),
        tr(lang, "Удерживайте клавишу и говорите. Текст появится в поле ввода.", "Hold a shortcut in any app, speak, and release."),
    );

    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Dictation),
            tr(lang, "Диктовка везде", "Dictate anywhere"),
            Some(tr(lang, "Держите клавишу и говорите в любом приложении", "Hold the shortcut anywhere and start speaking")),
            |ui| {
                mono_switch(ui, theme, &mut state.dictation_enabled, true);
            },
        );
    });

    caption(ui, theme, tr(lang, "Сочетание", "Shortcut"));
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Keyboard),
            tr(lang, "Сочетание", "Shortcut"),
            Some(tr(lang, "Удерживайте для речи, два нажатия - без удержания", "Hold to speak, double-tap for hands-free")),
            |ui| {
                if pill_button(ui, theme, tr(lang, "Изменить", "Change"), false, true).clicked() {
                    state.hotkey_picker_open = !state.hotkey_picker_open;
                }
                ui.add_space(4.0);
                Frame::NONE
                    .fill(theme.tile_bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&state.config.dictation_hotkey).size(12.0).color(theme.text));
                    });
            },
        );
        if state.hotkey_picker_open {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                for key in ["Alt", "Ctrl+Space", "F8", "Super"] {
                    let active = state.config.dictation_hotkey == key;
                    let lbl = if active { format!("[{key}]") } else { key.into() };
                    if pill_button(ui, theme, &lbl, false, true).clicked() {
                        state.config.dictation_hotkey = key.into();
                        state.hotkey_picker_open = false;
                    }
                }
            });
        }
        divider(ui, theme);

        let side_labels = match lang {
            dictator_core::UiLanguage::Ru => ["Слева", "Любая", "Справа"],
            dictator_core::UiLanguage::En => ["Left", "Any", "Right"],
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::ArrowsLR),
            tr(lang, "Сторона", "Side"),
            Some(&format!(
                "{} {}",
                tr(lang, "Клавиша для запуска диктовки:", "Key side for dictation:"),
                state.config.dictation_hotkey
            )),
            |ui| {
                segmented_tabs(ui, theme, &side_labels, &mut state.dictation_side);
            },
        );
    });

    caption(ui, theme, tr(lang, "После диктовки", "After dictation"));
    card_frame(theme).show(ui, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Wand),
            tr(lang, "Обработка с ИИ", "Clean up with AI"),
            Some(tr(lang, "Исправляет ошибки диктовки, сохраняя ваши слова", "Fixes punctuation and phrasing while keeping your words")),
            |ui| {
                mono_switch(ui, theme, &mut state.dictation_ai_cleanup, true);
            },
        );
        divider(ui, theme);

        let speech_models: Vec<_> = state.local_models.iter().filter(|m| m.is_speech).cloned().collect();
        if speech_models.is_empty() {
            setting_row(
                ui,
                theme,
                Some(IconKind::Model),
                tr(lang, "Локальная модель Whisper", "Offline Whisper Model"),
                Some(tr(lang, "Не установлена. Скачайте Whisper Tiny (~220 МБ ОЗУ) в Моделях", "Not downloaded yet. Pull Whisper Tiny in Models")),
                |ui| {
                    if pill_button(ui, theme, tr(lang, "Скачать", "Download"), false, true).clicked() {
                        state.section = Section::Model;
                    }
                },
            );
        } else {
            for item in &speech_models {
                let active = state.config.whisper_model == item.path.to_string_lossy();
                let lbl = if active {
                    tr(lang, "Выбрана", "Active")
                } else {
                    tr(lang, "Выбрать", "Use")
                };
                setting_row(
                    ui,
                    theme,
                    Some(IconKind::Model),
                    &item.id,
                    Some(tr(lang, "Офлайн Whisper (без интернета)", "Offline Whisper model")),
                    |ui| {
                        if pill_button(ui, theme, lbl, false, !active).clicked() {
                            state.activate_local_model(item);
                        }
                    },
                );
            }
        }
    });

    ui.add_space(14.0);
    draw_hud_preview(ui, theme, state);
}

fn draw_hud_preview(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    let recording = state.capture.is_some();
    let preview = if !state.last_transcript.is_empty() {
        state.last_transcript.clone()
    } else {
        tr(
            lang,
            "Напомни отправить новую сборку в пять и проверить микрофон перед записью.",
            "Click Listen below, speak briefly, then click again to test offline transcription.",
        )
        .to_string()
    };

    ui.vertical_centered(|ui| {
        Frame::NONE
            .fill(theme.card)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new(preview).size(13.0).color(if state.last_transcript.is_empty() { theme.muted } else { theme.text }));
                if !state.last_transcript.is_empty() {
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pill_button(ui, theme, tr(lang, "Копировать", "Copy"), false, true).clicked() {
                            ui.ctx().copy_text(state.last_transcript.clone());
                            state.notice = Some(tr(lang, "Текст скопирован", "Copied transcript").into());
                        }
                    });
                }
            });

        ui.add_space(10.0);
        let pill_bg = theme.active_bg;
        let pill_fg = theme.active_fg;
        let now = std::time::Instant::now();
        let dt = now.duration_since(state.last_frame).as_secs_f32().clamp(0.004, 0.05);
        let loudness = state.capture.as_ref().map_or(if recording { 0.35 } else { 0.12 }, |c| c.loudness());

        let resp = Frame::NONE
            .fill(pill_bg)
            .corner_radius(CornerRadius::same(20))
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    Frame::NONE
                        .fill(pill_fg.linear_multiply(0.16))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&state.config.dictation_hotkey).size(11.5).color(pill_fg));
                        });
                    ui.add_space(6.0);
                    paint_dot_scope(ui, MonoTheme::from_dark(true), &mut state.dot_scope, dt, loudness);
                    ui.add_space(8.0);
                    let status_txt = if recording {
                        tr(lang, "Слушаю", "Listening")
                    } else {
                        tr(lang, "Тест записи", "Test Mic")
                    };
                    ui.label(RichText::new(status_txt).size(12.5).strong().color(pill_fg));
                });
            })
            .response
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);

        if resp.clicked() {
            state.toggle_dictation();
        }
        note(
            ui,
            theme,
            tr(lang, "Микрофон открывается только во время записи (0 КБ в простое).", "Microphone buffer is zero-sized when idle."),
        );
    });
}

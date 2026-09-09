use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Frame, Margin, Sense, Stroke, Ui};

use crate::dot_scope_view::paint_dot_scope;
use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, choice_tabs, inset_divider, keycap_badge, mono_switch, page_header,
    pill_button, reg_text, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Dictation.icon(),
        tr(lang, "Диктовка", "Dictation"),
        tr(lang, "Удерживайте клавишу и говорите. Текст появится в поле ввода.", "Hold a shortcut in any app, speak, and release."),
    );

    card(ui, theme, |ui| {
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
    card(ui, theme, |ui| {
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
                ui.add_space(6.0);
                keycap_badge(ui, theme, &state.config.dictation_hotkey);
            },
        );
        if state.hotkey_picker_open {
            ui.add_space(4.0);
            let keys = ["Alt", "Ctrl+Space", "F8", "Super"];
            let mut idx = keys.iter().position(|k| *k == state.config.dictation_hotkey).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.add_space(36.0);
                if choice_tabs(ui, theme, &keys, &mut idx) {
                    state.config.dictation_hotkey = keys[idx].into();
                    state.hotkey_picker_open = false;
                }
            });
        }
        inset_divider(ui, theme, 36.0);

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
                "{} {} {}",
                tr(lang, "Клавиша", "Key"),
                state.config.dictation_hotkey,
                tr(lang, "для запуска диктовки", "to start dictating")
            )),
            |ui| {
                choice_tabs(ui, theme, &side_labels, &mut state.dictation_side);
            },
        );
    });

    caption(ui, theme, tr(lang, "После диктовки", "After dictation"));
    card(ui, theme, |ui| {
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
        inset_divider(ui, theme, 36.0);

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
                        state.model_show_add = true;
                        state.section = Section::Model;
                    }
                },
            );
        } else {
            for (i, item) in speech_models.iter().enumerate() {
                if i > 0 {
                    inset_divider(ui, theme, 36.0);
                }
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

    ui.add_space(18.0);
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
            "Напомни отправить Анне новую сборку в пять и забронировать столик на пятницу.",
            "Remind me to send Anna the new build at five and book a table for Friday.",
        )
        .to_string()
    };

    let avail = ui.available_width();
    let bubble_inner_w = avail.min(400.0) - 36.0;
    let bubble_total_w = bubble_inner_w + 38.0;
    let bubble_pad = ((avail - bubble_total_w) * 0.5).max(0.0);
    let bubble_fill = if theme.dark { theme.card } else { Color32::WHITE };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(bubble_pad);
        Frame::NONE
            .fill(bubble_fill)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(CornerRadius::same(16))
            .shadow(egui::Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 1,
                color: Color32::from_black_alpha(if theme.dark { 70 } else { 22 }),
            })
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(bubble_inner_w.max(160.0));
                    ui.add(egui::Label::new(reg_text(&preview, 13.0, theme.text)).wrap());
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
            });
    });

    ui.add_space(12.0);
    let pill_w = 212.0;
    let pill_pad = ((avail - pill_w) * 0.5).max(0.0);
    let pill_bg = Color32::from_rgb(15, 15, 17);
    let pill_fg = Color32::WHITE;
    let now = std::time::Instant::now();
    let dt = now.duration_since(state.last_frame).as_secs_f32().clamp(0.004, 0.05);
    let loudness = state.capture.as_ref().map_or(if recording { 0.35 } else { 0.14 }, |c| c.loudness());

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(pill_pad);
        let resp = Frame::NONE
            .fill(pill_bg)
            .corner_radius(CornerRadius::same(22))
            .shadow(egui::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: Color32::from_black_alpha(38),
            })
            .inner_margin(Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    Frame::NONE
                        .fill(Color32::from_rgb(44, 44, 48))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(7, 3))
                        .show(ui, |ui| {
                            ui.label(bold_text(&state.config.dictation_hotkey, 11.5, pill_fg));
                        });
                    ui.add_space(8.0);
                    paint_dot_scope(ui, MonoTheme::from_dark(true), &mut state.dot_scope, dt, loudness);
                    ui.add_space(8.0);
                    let status_txt = if recording {
                        tr(lang, "Слушаю", "Listening")
                    } else {
                        tr(lang, "Слушаю", "Listening")
                    };
                    ui.label(bold_text(status_txt, 12.5, pill_fg));
                });
            })
            .response
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);

        if resp.clicked() {
            state.toggle_dictation();
        }
    });
}

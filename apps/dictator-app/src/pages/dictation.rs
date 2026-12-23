use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Frame, Margin, Sense, Stroke, Ui};

use crate::dot_scope_view::paint_dot_scope;
use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    bold_text, caption, card, choice_tabs, inset_divider, keycap_badge, mono_switch, page_header,
    pill_button, primary_pill_button, reg_text, setting_row,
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
        inset_divider(ui, theme, 36.0);

        let mode_labels = match lang {
            dictator_core::UiLanguage::Ru => ["Удерживать", "Нажать"],
            dictator_core::UiLanguage::En => ["Hold", "Toggle"],
        };
        let mut mode_idx = usize::from(state.config.dictation_toggle_mode);
        setting_row(
            ui,
            theme,
            Some(IconKind::Bolt),
            tr(lang, "Режим сочетания", "Shortcut mode"),
            Some(if state.config.dictation_toggle_mode {
                tr(lang, "Нажмите один раз для старта и ещё раз для остановки", "Press once to start and again to finish")
            } else {
                tr(lang, "Удерживайте во время речи и отпустите", "Hold while speaking and release")
            }),
            |ui| {
                if choice_tabs(ui, theme, &mode_labels, &mut mode_idx) {
                    if mode_idx == 1
                        && state
                            .config
                            .dictation_hotkey
                            .eq_ignore_ascii_case(&state.config.dictation_cancel_hotkey)
                    {
                        state.error = Some(
                            tr(
                                lang,
                                "Сочетание отмены не может совпадать с клавишей диктовки.",
                                "Cancel shortcut cannot match the dictation hotkey in Tap mode.",
                            )
                            .into(),
                        );
                    } else {
                        state.config.dictation_toggle_mode = mode_idx == 1;
                    }
                }
            },
        );
        if state.config.dictation_toggle_mode {
            inset_divider(ui, theme, 36.0);
            setting_row(
                ui,
                theme,
                Some(IconKind::Privacy),
                tr(lang, "Отмена диктовки", "Cancel shortcut"),
                Some(tr(lang, "Отменяет текущую запись без вставки текста", "Discards the active recording without pasting")),
                |ui| {
                    keycap_badge(ui, theme, &state.config.dictation_cancel_hotkey);
                },
            );
        }
    });

    caption(ui, theme, tr(lang, "Речь", "Speech"));
    card(ui, theme, |ui| {
        let langs = ["auto", "ru", "en"];
        let lang_labels = [tr(lang, "Авто", "Auto"), "RU", "EN"];
        let mut lang_idx = langs
            .iter()
            .position(|l| *l == state.config.speech_language)
            .unwrap_or(0);
        let has_whisper_bin = state.binary_available("whisper-cli");
        let speech_models: Vec<_> = state.local_models.iter().filter(|m| m.is_speech).cloned().collect();
        let sub = if !has_whisper_bin && speech_models.is_empty() {
            tr(lang, "Локальный Whisper (установите CLI и модель Tiny)", "Local Whisper (install CLI engine & Tiny model)")
        } else if !has_whisper_bin {
            tr(lang, "Модель готова (установите бинарник whisper-cli)", "Model ready (install whisper-cli engine binary)")
        } else if speech_models.is_empty() {
            tr(lang, "Движок готов (скачайте модель Whisper Tiny)", "Engine ready (pull Whisper Tiny model)")
        } else {
            tr(lang, "Офлайн Whisper готов к работе на ПК", "Offline Whisper ready on this computer")
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Dictation),
            tr(lang, "Язык и Whisper", "Language & Whisper"),
            Some(sub),
            |ui| {
                if choice_tabs(ui, theme, &lang_labels, &mut lang_idx) {
                    state.config.speech_language = langs[lang_idx].into();
                }
                if speech_models.is_empty() {
                    ui.add_space(6.0);
                    let busy = state.hf_download.is_some();
                    if primary_pill_button(ui, theme, tr(lang, "Tiny", "Pull Tiny"), !busy).clicked() {
                        state.download_hf_file(
                            "ggerganov/whisper.cpp".into(),
                            dictator_models::HfModelFile {
                                rfilename: "ggml-tiny.bin".into(),
                                size: Some(77_691_713),
                                sha256: None,
                            },
                        );
                    }
                }
                if !has_whisper_bin {
                    ui.add_space(6.0);
                    if pill_button(ui, theme, tr(lang, "Уст. CLI", "Install CLI"), false, true).clicked() {
                        state.install_runtime_engine("whisper-cli");
                    }
                }
            },
        );
        if state.dictation_more_open {
            let unpulled: Vec<_> = dictator_dictation::curated_whisper_models()
                .iter()
                .copied()
                .filter(|p| {
                    !speech_models
                        .iter()
                        .any(|m| m.id.eq_ignore_ascii_case(p.filename))
                })
                .collect();
            if !unpulled.is_empty() {
                inset_divider(ui, theme, 36.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(36.0);
                    ui.label(reg_text(
                        tr(lang, "Модели:", "Models:"),
                        11.5,
                        theme.muted,
                    ));
                    let busy = state.hf_download.is_some();
                    for preset in unpulled {
                        let short = preset.id.split('-').next().unwrap_or(preset.id);
                        let lbl = if preset.size_mb >= 1000 {
                            format!("{short} {:.1}G", preset.size_mb as f32 / 1000.0)
                        } else {
                            format!("{short} {}M", preset.size_mb)
                        };
                        if pill_button(ui, theme, &lbl, false, !busy)
                            .on_hover_text(format!("{} ({})", preset.label, preset.filename))
                            .clicked()
                        {
                            state.whisper_download_preset = Some(preset.id.to_string());
                            state.download_hf_file(
                                "ggerganov/whisper.cpp".into(),
                                dictator_models::HfModelFile {
                                    rfilename: preset.filename.into(),
                                    size: Some(u64::from(preset.size_mb) * 1_000_000),
                                    sha256: None,
                                },
                            );
                        }
                    }
                });
            }
            inset_divider(ui, theme, 36.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(36.0);
                ui.label(reg_text(
                    tr(lang, "Языки:", "Languages:"),
                    11.5,
                    theme.muted,
                ));
                for opt in dictator_dictation::curated_whisper_languages() {
                    let selected = state
                        .config
                        .whisper_languages
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(opt.code));
                    let opt_label = tr(lang, opt.label_ru, opt.label_en);
                    let lbl = opt.code.to_ascii_uppercase();
                    let resp = if selected {
                        primary_pill_button(ui, theme, &lbl, true)
                    } else {
                        pill_button(ui, theme, &lbl, false, true)
                    };
                    if resp.on_hover_text(opt_label).clicked() {
                        if selected {
                            state
                                .config
                                .whisper_languages
                                .retain(|c| !c.eq_ignore_ascii_case(opt.code));
                        } else {
                            state.config.whisper_languages.push(opt.code.into());
                        }
                    }
                }
            });
        }
        for item in &speech_models {
            inset_divider(ui, theme, 36.0);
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
                Some(tr(lang, "Офлайн Whisper", "Offline Whisper model")),
                |ui| {
                    if pill_button(ui, theme, lbl, false, !active).clicked() {
                        state.activate_local_model(item);
                    }
                },
            );
        }
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        ui.label(bold_text(tr(lang, "После диктовки", "After dictation"), 12.0, theme.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let lbl = if state.dictation_more_open {
                tr(lang, "Скрыть настройки", "Hide options")
            } else {
                tr(lang, "Ещё настройки", "More options")
            };
            if ui
                .add(
                    egui::Button::new(reg_text(lbl, 11.5, theme.muted))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                state.dictation_more_open = !state.dictation_more_open;
            }
        });
    });
    ui.add_space(4.0);
    card(ui, theme, |ui| {
        let route_model = if !state.config.fast_model.is_empty() {
            state.config.fast_model.clone()
        } else if !state.config.model.is_empty() {
            state.config.model.clone()
        } else {
            state.current_provider().title.to_string()
        };
        let cleanup_sub = format!(
            "{} ({route_model})",
            tr(
                lang,
                "Исправляет пунктуацию и опечатки через модель",
                "Fixes punctuation and misheard words via"
            )
        );
        setting_row(
            ui,
            theme,
            Some(IconKind::Wand),
            tr(lang, "Обработка с ИИ", "Clean up with AI"),
            Some(&cleanup_sub),
            |ui| {
                mono_switch(ui, theme, &mut state.dictation_ai_cleanup, true);
            },
        );

        if state.dictation_more_open {
            inset_divider(ui, theme, 36.0);
            setting_row(
                ui,
                theme,
                Some(IconKind::Dictation),
                tr(lang, "Звуки диктовки", "Dictation sounds"),
                Some(tr(lang, "Мягкий сигнал при старте, остановке и вставке текста", "Soft tone when dictation starts, stops, and pastes")),
                |ui| {
                    mono_switch(ui, theme, &mut state.config.dictation_sounds, true);
                },
            );
            inset_divider(ui, theme, 36.0);
            let mut vol = state.config.dictation_sound_volume_pct as f32;
            setting_row(
                ui,
                theme,
                Some(IconKind::Gauge),
                tr(lang, "Громкость сигналов", "Sound volume"),
                None,
                |ui| {
                    if ui
                        .add_enabled(
                            state.config.dictation_sounds,
                            egui::Slider::new(&mut vol, 0.0..=100.0).show_value(false),
                        )
                        .changed()
                    {
                        state.config.dictation_sound_volume_pct = vol.round().clamp(0.0, 100.0) as u8;
                    }
                    ui.add_space(6.0);
                    if pill_button(ui, theme, tr(lang, "Тест", "Test"), false, state.config.dictation_sounds).clicked() {
                        state.test_dictation_sound();
                    }
                },
            );
            inset_divider(ui, theme, 36.0);
            setting_row(
                ui,
                theme,
                Some(IconKind::Tray),
                tr(lang, "Восстанавливать буфер после вставки", "Restore clipboard after pasting"),
                Some(tr(lang, "Возвращает скопированный вами текст после автовставки", "Restores previous clipboard content right after pasting")),
                |ui| {
                    mono_switch(ui, theme, &mut state.config.dictation_restore_clipboard, true);
                },
            );
            inset_divider(ui, theme, 36.0);
            let mut mic_choices: Vec<String> = vec![tr(lang, "Системный по умолчанию", "System Default").into()];
            for dev in &state.input_devices {
                mic_choices.push(dev.clone());
            }
            let mut mic_idx = if state.config.dictation_device.is_empty() {
                0
            } else {
                state
                    .input_devices
                    .iter()
                    .position(|d| d == &state.config.dictation_device)
                    .map(|i| i + 1)
                    .unwrap_or(0)
            };
            let current_mic = mic_choices[mic_idx].clone();
            setting_row(
                ui,
                theme,
                Some(IconKind::Dictation),
                tr(lang, "Микрофон", "Microphone Device"),
                Some(&current_mic),
                |ui| {
                    if mic_choices.len() > 1 {
                        if pill_button(ui, theme, tr(lang, "Сменить", "Cycle"), false, true).clicked() {
                            mic_idx = (mic_idx + 1) % mic_choices.len();
                            state.config.dictation_device = if mic_idx == 0 {
                                String::new()
                            } else {
                                state.input_devices[mic_idx - 1].clone()
                            };
                        }
                        ui.add_space(4.0);
                    }
                    if pill_button(ui, theme, tr(lang, "Обновить", "Refresh"), false, true).clicked() {
                        state.refresh_input_devices();
                    }
                },
            );
            inset_divider(ui, theme, 36.0);
            let (paste_msg, paste_ok) = crate::desktop_os::dictation_paste_status();
            setting_row(
                ui,
                theme,
                Some(IconKind::Terminal),
                tr(lang, "Готовность системы вставки", "System Paste Readiness"),
                Some(paste_msg),
                |ui| {
                    let badge = if paste_ok {
                        tr(lang, "Готово", "Ready")
                    } else {
                        tr(lang, "Нужна настройка", "Needs setup")
                    };
                    let color = if paste_ok { theme.ok } else { theme.warn };
                    ui.label(bold_text(badge, 12.0, color));
                },
            );
            inset_divider(ui, theme, 36.0);
            setting_row(
                ui,
                theme,
                Some(IconKind::Secrets),
                tr(lang, "Только копировать (не вставлять)", "Copy instead of pasting"),
                Some(tr(lang, "Текст попадает в буфер обмена без имитации Ctrl+V", "Writes to clipboard without simulating paste keystrokes")),
                |ui| {
                    mono_switch(ui, theme, &mut state.config.dictation_copy_only, true);
                },
            );
        }
    });

    ui.add_space(8.0);
    draw_hud_preview(ui, theme, state);

    ui.add_space(10.0);
    caption(ui, theme, tr(lang, "Словарь и история", "Vocabulary & History"));
    card(ui, theme, |ui| {
        let vocab_sub = if state.dictation_vocab_save_failed {
            tr(
                lang,
                "Ошибка сохранения словаря на диск: ваши правки сохранены в редакторе, нажмите Сохранить для повтора",
                "Could not save vocabulary to disk: your edits remain intact, click Save to retry",
            )
            .to_string()
        } else if state.dictation_vocab.rejected.is_empty() {
            format!(
                "{} · {} -> {}",
                tr(lang, "Термины и автозамены для Whisper и ИИ-обработки", "Whole-word replacements and glossary hints"),
                tr(lang, "услышано", "heard"),
                tr(lang, "записать", "written"),
            )
        } else {
            format!(
                "{} ({} {})",
                tr(lang, "Часть строк словаря пропущена при проверке", "Some vocabulary lines were skipped"),
                state.dictation_vocab.rejected.len(),
                tr(lang, "шт.", "items"),
            )
        };
        let vocab_btn = if state.dictation_vocab_save_failed {
            tr(lang, "Повторить", "Retry")
        } else {
            tr(lang, "Сохранить", "Save")
        };
        setting_row(
            ui,
            theme,
            Some(IconKind::Wand),
            tr(lang, "Пользовательский словарь", "Custom Vocabulary"),
            Some(&vocab_sub),
            |ui| {
                if primary_pill_button(ui, theme, vocab_btn, true).clicked() {
                    state.save_dictation_vocabulary();
                }
            },
        );
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut state.dictation_vocab_input)
                .desired_rows(3)
                .desired_width(ui.available_width())
                .hint_text(tr(
                    lang,
                    "виспр -> Whisper\nDictator Desktop",
                    "whisp -> Whisper\nDictator Desktop",
                )),
        );

        inset_divider(ui, theme, 36.0);
        let limits = [0u8, 1, 5, 10];
        let limit_labels = [tr(lang, "Выкл", "Off"), "1", "5", "10"];
        let mut limit_idx = limits
            .iter()
            .position(|l| *l == state.config.dictation_history_limit)
            .unwrap_or(1);
        let has_copy = state.dictation_history.latest().is_some() || !state.last_transcript.is_empty();
        setting_row(
            ui,
            theme,
            Some(IconKind::Dictation),
            tr(lang, "История диктовки", "Recent Dictations"),
            Some(tr(
                lang,
                "Хранит недавние распознавания в памяти сеанса для быстрого копирования",
                "Keeps recent local transcriptions in session RAM for one-click copy",
            )),
            |ui| {
                if choice_tabs(ui, theme, &limit_labels, &mut limit_idx) {
                    let lim = limits[limit_idx];
                    state.config.dictation_history_limit = lim;
                    state.dictation_history.set_limit(lim);
                }
                ui.add_space(6.0);
                if pill_button(ui, theme, tr(lang, "Копировать последнюю", "Copy Last"), false, has_copy).clicked() {
                    state.copy_last_dictation(Some(ui.ctx()));
                }
                if !state.dictation_history.entries().is_empty() {
                    ui.add_space(4.0);
                    if pill_button(ui, theme, tr(lang, "Очистить", "Clear"), true, true).clicked() {
                        state.dictation_history.clear();
                    }
                }
            },
        );
        let hist_items: Vec<String> = state
            .dictation_history
            .entries()
            .into_iter()
            .map(|e| e.text.clone())
            .collect();
        for entry_text in hist_items {
            inset_divider(ui, theme, 36.0);
            setting_row(ui, theme, Some(IconKind::Dictation), &entry_text, None, |ui| {
                if pill_button(ui, theme, tr(lang, "Копировать", "Copy"), false, true).clicked() {
                    ui.ctx().copy_text(entry_text.clone());
                    state.notice = Some(tr(lang, "Скопировано из истории", "Copied from history").into());
                }
            });
        }
    });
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
            .inner_margin(Margin::symmetric(18, 12))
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

    ui.add_space(10.0);
    let pill_w = 228.0;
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
            .inner_margin(Margin::symmetric(14, 6))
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

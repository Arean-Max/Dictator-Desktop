use eframe::egui::{self, RichText, Ui};

use crate::dot_scope_view::paint_dot_scope;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Dictation.accent(),
        Section::Dictation.glyph(),
        "Dictation",
        "Lazy zero-idle-RAM microphone capture and offline Whisper transcription",
    );

    caption(ui, theme, "Voice Capture");
    card_frame(theme).show(ui, |ui| {
        setting_row(ui, theme, None, "Enable dictation shortcut", Some("Microphone stays closed until triggered"), |ui| {
            mono_switch(ui, theme, &mut state.dictation_enabled, true);
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Trigger mode", None, |ui| {
            for mode in ["Push-to-talk", "Hands-free"] {
                let tag = if state.dictation_mode == mode { format!("[{mode}]") } else { mode.into() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.dictation_mode = mode.into();
                }
            }
        });
        divider(ui, theme);

        setting_row(ui, theme, None, "Hotkey", None, |ui| {
            for key in ["Alt", "Ctrl+Space", "F8"] {
                let tag = if state.config.dictation_hotkey == key { format!("[{key}]") } else { key.into() };
                if pill_button(ui, theme, &tag, false, true).clicked() {
                    state.config.dictation_hotkey = key.into();
                }
            }
        });
    });

    caption(ui, theme, "Offline Whisper Model");
    card_frame(theme).show(ui, |ui| {
        let speech_models: Vec<_> = state.local_models.iter().filter(|m| m.is_speech).cloned().collect();
        if speech_models.is_empty() {
            setting_row(
                ui,
                theme,
                None,
                "No local Whisper model installed",
                Some("Download Whisper Tiny (~220 MB RAM) from Models -> Hugging Face"),
                |ui| {
                    if pill_button(ui, theme, "Get Whisper", false, true).clicked() {
                        state.section = Section::Model;
                    }
                },
            );
        } else {
            for item in &speech_models {
                let active = state.config.whisper_model == item.path.to_string_lossy();
                let lbl = if active { "Active" } else { "Select" };
                setting_row(ui, theme, None, &item.id, Some("Offline ggml Whisper binary"), |ui| {
                    if pill_button(ui, theme, lbl, false, !active).clicked() {
                        state.activate_local_model(item);
                    }
                });
            }
        }
    });

    caption(ui, theme, "Live DotScope & Test");
    card_frame(theme).show(ui, |ui| {
        let recording = state.capture.is_some();
        setting_row(
            ui,
            theme,
            None,
            if recording { "Listening from microphone..." } else { "Microphone idle (0 KB buffer)" },
            Some("Test capture and run local whisper-cli transcription"),
            |ui| {
                let label = if recording { "Stop & Transcribe" } else { "Start Mic Test" };
                if pill_button(ui, theme, label, recording, true).clicked() {
                    state.toggle_dictation();
                }
            },
        );
        ui.add_space(6.0);
        let now = std::time::Instant::now();
        let dt = now.duration_since(state.last_frame).as_secs_f32().clamp(0.004, 0.05);
        let loudness = state.capture.as_ref().map_or(0.0, |c| c.loudness());
        ui.horizontal(|ui| {
            paint_dot_scope(ui, theme, &mut state.dot_scope, dt, loudness);
            ui.add_space(10.0);
            ui.label(RichText::new(format!("{:?}", state.dot_scope.stage)).size(12.0).color(theme.muted));
        });
        if !state.last_transcript.is_empty() {
            divider(ui, theme);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&state.last_transcript).size(12.5).color(theme.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, theme, "Copy", false, true).clicked() {
                        ui.ctx().copy_text(state.last_transcript.clone());
                        state.notice = Some("Transcript copied".into());
                    }
                });
            });
        } else {
            note(ui, theme, "Press Start Mic Test, speak briefly, then press Stop & Transcribe.");
        }
    });
}

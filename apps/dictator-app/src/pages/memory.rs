use dictator_core::UiLanguage;
use dictator_sandbox::MemoryKind;
use eframe::egui::{self, Ui};

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::section::Section;
use crate::state::{AppState, DeepMemoryInstallState, ModalState};
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card, choice_tabs, inset_divider, mono_switch, note, page_header, pill_button,
    primary_pill_button, progress_meter, segmented_tabs, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Memory.icon(),
        tr(lang, "Память", "Memory"),
        tr(lang, "Что агент знает о вас из каждого диалога.", "What the agent knows about you across conversations."),
    );

    if state.config.is_remote_backend() {
        note(
            ui,
            theme,
            tr(
                lang,
                "Удалённый агент Hermes (Remote SSH) управляет локальным контекстом отдельно: установка Deep Memory и фоновый просмотр на этом экране отключены.",
                "Remote SSH mode active: Deep Memory installation and memory review are disabled while using a remote Hermes backend.",
            ),
        );
    }

    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            Some(IconKind::Memory),
            tr(lang, "Локальная SQLite-память", "Embedded Deep Memory"),
            Some(tr(lang, "Встроенная FTS-база без Java и фоновых Python-демонов", "Zero JVM or Python overhead, instant encrypted SQLite index")),
            |ui| {
                mono_switch(ui, theme, &mut state.memory_deep_enabled, !state.config.is_remote_backend());
            },
        );
        inset_divider(ui, theme, 36.0);
        match state.deep_memory_install.clone() {
            DeepMemoryInstallState::Installing { progress, stage } => {
                setting_row(ui, theme, None, tr(lang, "Установка Deep Memory", "Installing Deep Memory"), Some(&stage), |ui| {
                    progress_meter(ui, theme, progress, 120.0);
                });
            }
            DeepMemoryInstallState::Failed(err) => {
                setting_row(ui, theme, None, tr(lang, "Ошибка установки", "Install Failed"), Some(&err), |ui| {
                    if primary_pill_button(ui, theme, tr(lang, "Повторить", "Try Again"), !state.config.is_remote_backend()).clicked() {
                        state.start_deep_memory_install();
                    }
                });
            }
            DeepMemoryInstallState::NotInstalled => {
                setting_row(ui, theme, None, tr(lang, "Индекс SQLite не инициализирован", "Deep Memory Not Installed"), None, |ui| {
                    if primary_pill_button(ui, theme, tr(lang, "Установить", "Install"), !state.config.is_remote_backend()).clicked() {
                        state.start_deep_memory_install();
                    }
                });
            }
            DeepMemoryInstallState::Installed => {
                setting_row(
                    ui,
                    theme,
                    None,
                    tr(lang, "Состояние индекса", "Index Status"),
                    Some(tr(lang, "Готов · SQLite FTS активен", "Ready · Encrypted SQLite index active")),
                    |ui| {
                        if pill_button(ui, theme, tr(lang, "Переиндексировать", "Re-verify"), false, !state.config.is_remote_backend()).clicked() {
                            state.start_deep_memory_install();
                        }
                    },
                );
            }
        }
    });
    note(
        ui,
        theme,
        tr(lang, "Всё хранится локально на этом компьютере. Попросите агента запомнить или забыть факт в чате.", "Everything stays local on this machine."),
    );

    ui.add_space(10.0);
    let saved_lbl = match lang {
        UiLanguage::Ru => format!("Сохранённые · {}", state.memories.len()),
        UiLanguage::En => format!("Saved · {}", state.memories.len()),
    };
    let learned_lbl = match lang {
        UiLanguage::Ru => format!("Поиск · {}", state.memories.len()),
        UiLanguage::En => format!("Lookup · {}", state.memories.len()),
    };
    let tasks_lbl = match lang {
        UiLanguage::Ru => format!("Задачи · {}", state.tasks.len()),
        UiLanguage::En => format!("Tasks · {}", state.tasks.len()),
    };
    segmented_tabs(ui, theme, &[&saved_lbl, &learned_lbl, &tasks_lbl], &mut state.memory_tab);

    match state.memory_tab {
        1 => draw_lookup_tab(ui, theme, state),
        2 => draw_tasks_tab(ui, theme, state),
        _ => draw_saved_tab(ui, theme, state),
    }

    caption(ui, theme, "");
    let empty = state.memories.is_empty();
    card(ui, theme, |ui| {
        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Забыть всё", "Forget Everything"),
            Some(tr(lang, "Удаляет все сохранённые факты и заметки из базы SQLite", "Removes all saved memories from local SQLite database")),
            |ui| {
                if pill_button(ui, theme, tr(lang, "Забыть всё", "Forget Everything"), true, !empty).clicked() {
                    state.active_modal = Some(ModalState::ConfirmResetMemory);
                }
            },
        );
    });
}

fn draw_saved_tab(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    if !state.memories.is_empty() {
        caption(ui, theme, tr(lang, "Сохранённые факты", "Saved Memories"));
        card(ui, theme, |ui| {
            let mut to_forget = None;
            for (idx, item) in state.memories.iter().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 36.0);
                }
                let sub = format!("{} · {}", item.kind.as_str(), item.source);
                setting_row(ui, theme, Some(IconKind::Memory), &item.content, Some(&sub), |ui| {
                    if pill_button(ui, theme, tr(lang, "Забыть", "Forget"), true, true).clicked() {
                        to_forget = Some(item.id);
                    }
                });
            }
            if let Some(id) = to_forget {
                if let Some(store) = &state.memory_store {
                    match store.forget_memory_checked(id) {
                        Ok(_) => state.reload_memories(),
                        Err(err) => state.error = Some(err.to_string()),
                    }
                }
            }
        });
    }

    let add_caption = if state.memories.is_empty() {
        tr(lang, "Пока ничего не сохранено", "Nothing saved yet")
    } else {
        tr(lang, "Добавить", "Add")
    };
    caption(ui, theme, add_caption);
    card(ui, theme, |ui| {
        let kinds = [
            MemoryKind::Profile,
            MemoryKind::Preference,
            MemoryKind::Person,
            MemoryKind::Project,
            MemoryKind::Routine,
            MemoryKind::Fact,
        ];
        let mut kind_idx = kinds.iter().position(|k| *k == state.memory_kind).unwrap_or(5);
        let kind_labels = match lang {
            UiLanguage::Ru => ["Профиль", "Предпочт.", "Человек", "Проект", "Рутина", "Факт"],
            UiLanguage::En => ["Profile", "Pref", "Person", "Project", "Routine", "Fact"],
        };
        setting_row(ui, theme, None, tr(lang, "Категория", "Kind"), None, |ui| {
            if choice_tabs(ui, theme, &kind_labels, &mut kind_idx) {
                state.memory_kind = kinds[kind_idx];
            }
        });
        inset_divider(ui, theme, 0.0);

        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut state.memory_input)
                        .hint_text(tr(lang, "Напр.: Отвечать кратко и на русском", "e.g. Prefer concise Russian replies"))
                        .desired_width((ui.available_width() - 105.0).max(200.0)),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (enter || primary_pill_button(ui, theme, tr(lang, "Добавить", "Add"), !state.memory_input.trim().is_empty()).clicked())
                && !state.memory_input.trim().is_empty()
            {
                let content = state.memory_input.trim().to_string();
                let kind = state.memory_kind;
                if let Some(store) = &state.memory_store {
                    match store.add_memory(kind, &content, "manual") {
                        Ok(_) => {
                            state.memory_input.clear();
                            state.reload_memories();
                        }
                        Err(err) => {
                            state.error = Some(err.to_string());
                        }
                    }
                }
            }
        });
    });
}

fn draw_lookup_tab(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Спросить у памяти", "Ask Your Memory"));
    card(ui, theme, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.memory_query)
                .hint_text(tr(lang, "Поиск по сохранённым фактам...", "Search stored facts..."))
                .desired_width(ui.available_width()),
        );
        inset_divider(ui, theme, 0.0);
        let q = state.memory_query.trim();
        let hits: Vec<dictator_sandbox::MemoryRecord> = if q.is_empty() {
            state.memories.clone()
        } else if let Some(store) = &state.memory_store {
            store.search_memories(q, 50).unwrap_or_default()
        } else {
            let ql = q.to_lowercase();
            state
                .memories
                .iter()
                .filter(|m| m.content.to_lowercase().contains(&ql) || m.kind.as_str().contains(&ql))
                .cloned()
                .collect()
        };
        if hits.is_empty() {
            note(ui, theme, tr(lang, "Совпадений не найдено.", "No matching memories found."));
        } else {
            for (idx, item) in hits.into_iter().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 36.0);
                }
                setting_row(ui, theme, Some(IconKind::Memory), &item.content, Some(item.kind.as_str()), |_| {});
            }
        }
    });
}

fn draw_tasks_tab(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    caption(ui, theme, tr(lang, "Активные задачи", "Open Tasks"));
    card(ui, theme, |ui| {
        if state.tasks.is_empty() {
            note(
                ui,
                theme,
                tr(
                    lang,
                    "Активных задач пока нет. Ассистент может создавать напоминания через add_task.",
                    "No open tasks yet. Ask the assistant to create reminders via add_task.",
                ),
            );
        } else {
            let mut complete_id = None;
            for (idx, task) in state.tasks.iter().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 36.0);
                }
                let due = if task.due.is_empty() { None } else { Some(task.due.as_str()) };
                setting_row(ui, theme, Some(IconKind::Updates), &task.title, due, |ui| {
                    if pill_button(ui, theme, tr(lang, "Готово", "Complete"), false, true).clicked() {
                        complete_id = Some(task.id);
                    }
                });
            }
            if let Some(id) = complete_id {
                if let Some(store) = &state.memory_store {
                    let _ = store.complete_task(id);
                }
                state.reload_memories();
            }
        }
    });
}

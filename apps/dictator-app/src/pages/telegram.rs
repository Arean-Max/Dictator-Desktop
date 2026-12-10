use dictator_guard::ActionRule;
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::icons::IconKind;
use crate::l10n::tr;
use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::MonoTheme;
use crate::widgets::{
    caption, card, choice_tabs, inset_divider, mono_switch, note, page_header, pill_button,
    primary_pill_button, reg_text, segmented_tabs, setting_row,
};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    let lang = state.config.language;
    page_header(
        ui,
        theme,
        Section::Telegram.icon(),
        "Telegram",
        tr(lang, "Что агент может делать для вас в Telegram без риска для аккаунта.", "What the agent may do in Telegram via @BotFather."),
    );

    let tabs = match lang {
        dictator_core::UiLanguage::Ru => ["Разрешения", "Журнал активности"],
        dictator_core::UiLanguage::En => ["Permissions", "Activity Log"],
    };
    segmented_tabs(ui, theme, &tabs, &mut state.telegram_tab);

    if state.telegram_tab == 1 {
        crate::pages::activity::draw_embedded(ui, theme, state);
        return;
    }

    if !state.telegram_reset_diffs.is_empty() {
        caption(ui, theme, tr(lang, "Сброс разрешений", "Permissions Reset"));
        card(ui, theme, |ui| {
            let subtitle = tr(
                lang,
                "Настройки были изменены вне Dictator, поэтому ослабленные правила переведены в Ask.",
                "Telegram settings changed outside Dictator, so loosened rules were reset to Ask.",
            );
            setting_row(
                ui,
                theme,
                Some(IconKind::Privacy),
                tr(lang, "Разрешения Telegram сброшены на «Спросить»", "Telegram permissions were reset to Ask"),
                Some(subtitle),
                |ui| {
                    if let Some(restorable) = state.telegram_restorable.clone()
                        && pill_button(ui, theme, tr(lang, "Восстановить", "Restore"), false, true).clicked()
                    {
                        if state.telegram_review_restore {
                            state.telegram.policy = restorable;
                            state.telegram_reset_diffs.clear();
                            state.telegram_restorable = None;
                            state.telegram_review_restore = false;
                            state.save_telegram_state();
                            state.notice = Some(tr(lang, "Прежние разрешения восстановлены", "Restored previous permissions").into());
                        } else {
                            state.telegram_review_restore = true;
                        }
                    }
                    ui.add_space(4.0);
                    if pill_button(ui, theme, tr(lang, "Оставить как есть", "Keep as is"), false, true).clicked() {
                        state.telegram_reset_diffs.clear();
                        state.telegram_restorable = None;
                        state.telegram_review_restore = false;
                        state.save_telegram_state();
                    }
                },
            );
            if state.telegram_review_restore {
                inset_divider(ui, theme, 0.0);
                for diff in &state.telegram_reset_diffs {
                    ui.label(reg_text(&format!("- {diff}"), 11.5, theme.warn));
                }
            }
        });
    }

    caption(ui, theme, tr(lang, "Бот удалённого управления", "Remote Control Bot"));
    if !vault_unlock_card(ui, theme, state) {
        return;
    }

    let has_token = state.read_vault_secret("TELEGRAM_BOT_TOKEN").is_some();
    card(ui, theme, |ui| {
        let status_label = if state.bot_running {
            match &state.bot_username {
                Some(name) => format!("@{} · {}", name, tr(lang, "подключён", "connected")),
                None => tr(lang, "Подключение к Bot API...", "Connecting to Bot API...").into(),
            }
        } else if has_token {
            tr(lang, "Токен в хранилище (остановлен)", "Token stored in Vault (stopped)").into()
        } else {
            tr(lang, "Добавьте токен бота от @BotFather", "Add a bot token from @BotFather to start").into()
        };

        setting_row(ui, theme, Some(IconKind::Telegram), "Bot API", Some(&status_label), |ui| {
            if state.bot_running {
                if pill_button(ui, theme, tr(lang, "Отключить", "Stop"), true, true).clicked() {
                    state.stop_telegram_bot();
                }
            } else if primary_pill_button(ui, theme, tr(lang, "Подключить бота", "Connect Bot"), has_token).clicked() {
                state.start_telegram_bot();
            }
        });
        inset_divider(ui, theme, 36.0);

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut *state.bot_token_input)
                    .password(true)
                    .hint_text("123456:ABC-DEF... (@BotFather)")
                    .desired_width((ui.available_width() - 150.0).max(200.0)),
            );
            if primary_pill_button(ui, theme, tr(lang, "Сохранить токен", "Save Token"), !state.bot_token_input.trim().is_empty()).clicked() {
                let saved = {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    guard
                        .as_ref()
                        .map(|v| v.set("TELEGRAM_BOT_TOKEN", state.bot_token_input.trim()))
                };
                if let Some(Ok(())) = saved {
                    state.bot_token_input = Zeroizing::new(String::new());
                    state.notice = Some(tr(lang, "Токен бота зашифрован", "Saved TELEGRAM_BOT_TOKEN cleanly").into());
                }
            }
        });

        if let Some(err) = &state.bot_error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).size(11.5).color(theme.danger));
        }
    });
    note(
        ui,
        theme,
        tr(lang, "Личная MTProto-сессия, контакты и личные чаты не затрагиваются.", "Your personal Telegram session and private keys are never touched."),
    );

    caption(ui, theme, tr(lang, "Привязка владельца", "Owner Pairing"));
    card(ui, theme, |ui| {
        if let Some(owner) = state.telegram.owner.clone() {
            let sub = format!("ID {} · Chat {}", owner.user_id, owner.chat_id);
            setting_row(ui, theme, None, &owner.name, Some(&sub), |ui| {
                if pill_button(ui, theme, tr(lang, "Отвязать", "Unpair"), true, true).clicked() {
                    state.telegram.owner = None;
                    state.save_telegram_state();
                    state.stop_telegram_bot();
                }
            });
        } else {
            let now = AppState::now_secs();
            let active_code = state.pairing.lock().unwrap_or_else(|e| e.into_inner()).active_display(now);
            let burned = state.pairing.lock().unwrap_or_else(|e| e.into_inner()).burned;
            let subtitle = if burned {
                tr(lang, "Предыдущий код аннулирован после неверных попыток", "Previous pairing code burned after too many failed attempts").into()
            } else if let Some(code) = &active_code {
                format!("{} `/pair {code}`", tr(lang, "Отправьте боту в личку:", "Send in private chat:"))
            } else {
                tr(lang, "Одноразовый 8-значный код (действует 10 минут)", "Single-use 8-character code (10 min expiry)").into()
            };
            setting_row(ui, theme, None, tr(lang, "Привязать аккаунт", "Pair Your Account"), Some(&subtitle), |ui| {
                if let Some(code) = &active_code {
                    if pill_button(ui, theme, tr(lang, "Отмена", "Cancel"), true, true).clicked() {
                        state.pairing.lock().unwrap_or_else(|e| e.into_inner()).cancel();
                    }
                    ui.add_space(6.0);
                    if pill_button(ui, theme, tr(lang, "Копировать /pair", "Copy /pair"), false, true).clicked() {
                        ui.ctx().copy_text(format!("/pair {code}"));
                        state.notice = Some(tr(lang, "Команда /pair скопирована", "Copied /pair command").into());
                    }
                } else if primary_pill_button(ui, theme, tr(lang, "Создать код", "New Code"), true).clicked() {
                    let code = state.pairing.lock().unwrap_or_else(|e| e.into_inner()).begin(now);
                    state.notice = Some(format!("/pair {code}"));
                }
            });
        }
    });

    caption(ui, theme, tr(lang, "Права и правила", "Permissions & Action Rules"));
    card(ui, theme, |ui| {
        let mut changed = false;
        setting_row(
            ui,
            theme,
            Some(IconKind::Telegram),
            tr(lang, "Разрешить команды владельца", "Allow paired owner commands"),
            Some(tr(lang, "Группы, боты, пересылки и правки всегда отклоняются", "Non-private chats, bots, forwards and edits are dropped")),
            |ui| {
                if mono_switch(ui, theme, &mut state.telegram.policy.enabled, true).changed() {
                    changed = true;
                }
            },
        );
        inset_divider(ui, theme, 36.0);

        let full_note = if state.telegram.policy.full_access {
            tr(lang, "Недеструктивные действия выполняются автоматически", "Non-destructive actions run automatically")
        } else {
            tr(lang, "Безопасный режим: спрашивать подтверждение", "Safe mode: ask confirmation first")
        };
        setting_row(ui, theme, Some(IconKind::Secrets), tr(lang, "Полный доступ (кроме удаления)", "Full Access (non-destructive)"), Some(full_note), |ui| {
            if state.telegram.policy.full_access {
                if pill_button(ui, theme, tr(lang, "Отключить", "Disable"), false, true).clicked() {
                    state.telegram.policy.full_access = false;
                    state.full_access_confirm = false;
                    changed = true;
                }
            } else if state.full_access_confirm {
                if pill_button(ui, theme, tr(lang, "Нет", "No"), false, true).clicked() {
                    state.full_access_confirm = false;
                }
                ui.add_space(4.0);
                if pill_button(ui, theme, tr(lang, "Да", "Yes"), true, true).clicked() {
                    state.telegram.policy.full_access = true;
                    state.full_access_confirm = false;
                    changed = true;
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr(lang, "Точно?", "Confirm?")).size(11.5).color(theme.warn));
            } else if pill_button(ui, theme, tr(lang, "Включить", "Enable"), false, true).clicked() {
                state.full_access_confirm = true;
            }
        });
        inset_divider(ui, theme, 36.0);

        let rule_labels = match lang {
            dictator_core::UiLanguage::Ru => ["Всегда", "Спросить", "Никогда"],
            dictator_core::UiLanguage::En => ["Allow", "Ask", "Never"],
        };
        for (idx, (action_id, label)) in [
            ("reply_text", tr(lang, "Ответ модели в чат", "Model chat reply")),
            ("read_files", tr(lang, "Чтение файлов рабочей папки", "Read workspace files")),
            ("run_command", tr(lang, "Запуск команд в песочнице", "Run sandbox command")),
            ("send_file", tr(lang, "Отправка вложений", "Send attachment")),
            ("delete_messages", tr(lang, "Удаление / разрушительные действия", "Destructive delete")),
        ]
        .into_iter()
        .enumerate()
        {
            if idx > 0 {
                inset_divider(ui, theme, 0.0);
            }
            let current = state
                .telegram
                .policy
                .actions
                .get(action_id)
                .copied()
                .unwrap_or(ActionRule::Ask);
            let mut r_idx = match current {
                ActionRule::Allow => 0,
                ActionRule::Ask => 1,
                ActionRule::Never => 2,
            };
            setting_row(ui, theme, None, label, None, |ui| {
                if choice_tabs(ui, theme, &rule_labels, &mut r_idx) {
                    let next = match r_idx {
                        0 => ActionRule::Allow,
                        2 => ActionRule::Never,
                        _ => ActionRule::Ask,
                    };
                    state.telegram.policy.actions.insert(action_id.into(), next);
                    changed = true;
                }
            });
        }
        inset_divider(ui, theme, 0.0);
        let mut sm_idx = match state.telegram.policy.saved_messages {
            ActionRule::Allow => 0,
            ActionRule::Ask => 1,
            ActionRule::Never => 2,
        };
        setting_row(
            ui,
            theme,
            None,
            tr(lang, "Читать Избранное (Saved Messages)", "Read Saved Messages"),
            Some(tr(lang, "Чтение и поиск по Избранному без влияния на сохранение", "Reading and searching Saved Messages cleanly")),
            |ui| {
                if choice_tabs(ui, theme, &rule_labels, &mut sm_idx) {
                    state.telegram.policy.saved_messages = match sm_idx {
                        0 => ActionRule::Allow,
                        2 => ActionRule::Never,
                        _ => ActionRule::Ask,
                    };
                    changed = true;
                }
            },
        );
        if changed {
            state.save_telegram_state();
        }
    });

    caption(ui, theme, tr(lang, "Чёрный список чатов (777000 заблокирован всегда)", "Blocked Chats (777000 Always Blocked)"));
    card(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.block_chat_input)
                    .hint_text("Chat ID")
                    .desired_width((ui.available_width() - 140.0).max(200.0)),
            );
            if primary_pill_button(ui, theme, tr(lang, "Заблокировать", "Block"), !state.block_chat_input.trim().is_empty()).clicked() {
                state
                    .telegram
                    .policy
                    .blocked_chats
                    .insert(state.block_chat_input.trim().to_string());
                state.block_chat_input.clear();
                state.save_telegram_state();
            }
        });
        let blocked: Vec<String> = state.telegram.policy.blocked_chats.iter().cloned().collect();
        if blocked.is_empty() {
            ui.add_space(4.0);
            ui.label(reg_text(tr(lang, "Дополнительных блокировок нет. Сервисный 777000 и секретные чаты заблокированы политикой.", "No extra blocked chat IDs. Service chat 777000 and secret chats are blocked by policy."), 11.5, theme.muted));
        } else {
            for cid in blocked {
                inset_divider(ui, theme, 0.0);
                setting_row(ui, theme, None, &cid, Some(tr(lang, "Заблокирован", "Blocked permanently")), |ui| {
                    if pill_button(ui, theme, tr(lang, "Разблокировать", "Unblock"), false, true).clicked() {
                        state.telegram.policy.blocked_chats.remove(&cid);
                        state.save_telegram_state();
                    }
                });
            }
        }
    });

    if !state.telegram.policy.always_allow.is_empty() {
        caption(ui, theme, tr(lang, "Разрешено всегда", "Always Allowed Rules"));
        card(ui, theme, |ui| {
            let mut forget_target: Option<(String, Option<String>)> = None;
            for (idx, rule) in state.telegram.policy.always_allow.iter().enumerate() {
                if idx > 0 {
                    inset_divider(ui, theme, 0.0);
                }
                let place = rule
                    .title
                    .as_deref()
                    .or(rule.chat.as_deref())
                    .unwrap_or_else(|| tr(lang, "Во всех чатах", "In every chat"));
                setting_row(ui, theme, None, &rule.action, Some(place), |ui| {
                    if pill_button(ui, theme, tr(lang, "Забыть", "Forget"), false, true).clicked() {
                        forget_target = Some((rule.action.clone(), rule.chat.clone()));
                    }
                });
            }
            if let Some((act, chat)) = forget_target {
                state.telegram.policy.forget_always(&act, chat.as_deref());
                state.save_telegram_state();
            }
        });
        note(
            ui,
            theme,
            tr(
                lang,
                "В режиме Lockdown и при внешнем контенте подтверждение запрашивается заново.",
                "Lockdown Mode and external untrusted content always override Always allow rules.",
            ),
        );
    }
}

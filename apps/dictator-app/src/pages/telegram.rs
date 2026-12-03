use dictator_guard::ActionRule;
use eframe::egui::{self, RichText, Ui};
use zeroize::Zeroizing;

use crate::pages::vault_unlock_card;
use crate::section::Section;
use crate::state::AppState;
use crate::theme::{accent_amber, accent_mint, accent_rose, MonoTheme};
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Telegram.accent(),
        Section::Telegram.glyph(),
        "Telegram",
        "Official @BotFather Bot API connection with zero MTProto session risk",
    );

    caption(ui, theme, "Session-Safe Connection");
    card_frame(theme).show(ui, |ui| {
        ui.label(
            RichText::new("Uses only an isolated bot token from @BotFather over HTTPS Bot API.")
                .size(12.5)
                .color(theme.text),
        );
        ui.label(
            RichText::new("Your personal Telegram account session, auth keys, and contacts are never touched.")
                .size(11.5)
                .color(theme.muted),
        );
    });

    caption(ui, theme, "Bot Token & Bridge");
    if !vault_unlock_card(ui, theme, state) {
        return;
    }

    let has_token = state.read_vault_secret("TELEGRAM_BOT_TOKEN").is_some();
    card_frame(theme).show(ui, |ui| {
        let status_label = if state.bot_running {
            match &state.bot_username {
                Some(name) => format!("Connected as @{name}"),
                None => "Connecting to Bot API...".into(),
            }
        } else if has_token {
            "Token stored in Vault (stopped)".into()
        } else {
            "No @BotFather token saved".into()
        };

        setting_row(ui, theme, None, "Bot API Listener", Some(&status_label), |ui| {
            if state.bot_running {
                if pill_button(ui, theme, "Stop", true, true).clicked() {
                    state.stop_telegram_bot();
                }
            } else if pill_button(ui, theme, "Connect Bot", false, has_token).clicked() {
                state.start_telegram_bot();
            }
        });
        divider(ui, theme);

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut *state.bot_token_input)
                    .password(true)
                    .hint_text("123456:ABC-DEF... from @BotFather")
                    .desired_width(280.0),
            );
            if pill_button(ui, theme, "Save Token", false, !state.bot_token_input.trim().is_empty()).clicked() {
                let saved = {
                    let guard = state.vault.read().unwrap_or_else(|e| e.into_inner());
                    guard
                        .as_ref()
                        .map(|v| v.set("TELEGRAM_BOT_TOKEN", state.bot_token_input.trim()))
                };
                if let Some(Ok(())) = saved {
                    state.bot_token_input = Zeroizing::new(String::new());
                    state.notice = Some("Saved TELEGRAM_BOT_TOKEN cleanly".into());
                }
            }
        });

        if let Some(err) = &state.bot_error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).size(11.5).color(accent_rose()));
        }
    });

    caption(ui, theme, "Owner Pairing");
    card_frame(theme).show(ui, |ui| {
        if let Some(owner) = state.telegram.owner.clone() {
            let sub = format!(
                "User ID {}  |  Chat {}",
                owner.user_id, owner.chat_id
            );
            setting_row(ui, theme, None, &format!("Paired: {}", owner.name), Some(&sub), |ui| {
                if pill_button(ui, theme, "Unpair", true, true).clicked() {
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
                "Previous pairing code burned after too many failed attempts".into()
            } else if let Some(code) = &active_code {
                format!("Send `/pair {code}` to your bot in private chat")
            } else {
                "Generate an 8-character single-use code (10 min expiry)".into()
            };
            setting_row(ui, theme, None, "Pair Your Account", Some(&subtitle), |ui| {
                if let Some(code) = &active_code {
                    if pill_button(ui, theme, "Copy /pair", false, true).clicked() {
                        ui.ctx().copy_text(format!("/pair {code}"));
                        state.notice = Some("Copied /pair command".into());
                    }
                    if pill_button(ui, theme, "Cancel", true, true).clicked() {
                        state.pairing.lock().unwrap_or_else(|e| e.into_inner()).cancel();
                    }
                } else if pill_button(ui, theme, "New Code", false, true).clicked() {
                    let code = state.pairing.lock().unwrap_or_else(|e| e.into_inner()).begin(now);
                    state.notice = Some(format!("Pairing code: /pair {code}"));
                }
            });
        }
    });

    caption(ui, theme, "Permissions & Action Rules");
    card_frame(theme).show(ui, |ui| {
        let mut changed = false;
        setting_row(ui, theme, None, "Allow paired owner commands", Some("Non-private chats, bots, forwards and edits are always dropped"), |ui| {
            if mono_switch(ui, theme, &mut state.telegram.policy.enabled, true).changed() {
                changed = true;
            }
        });
        divider(ui, theme);

        let full_note = if state.telegram.policy.full_access {
            "Non-destructive actions run automatically unless lockdown is enabled"
        } else {
            "Safe mode: Ask before acting"
        };
        setting_row(ui, theme, None, "Full Access (non-destructive)", Some(full_note), |ui| {
            if state.telegram.policy.full_access {
                if pill_button(ui, theme, "Disable", false, true).clicked() {
                    state.telegram.policy.full_access = false;
                    state.full_access_confirm = false;
                    changed = true;
                }
            } else if state.full_access_confirm {
                ui.label(RichText::new("Confirm?").size(11.5).color(accent_amber()));
                if pill_button(ui, theme, "Yes", true, true).clicked() {
                    state.telegram.policy.full_access = true;
                    state.full_access_confirm = false;
                    changed = true;
                }
                if pill_button(ui, theme, "No", false, true).clicked() {
                    state.full_access_confirm = false;
                }
            } else if pill_button(ui, theme, "Enable", false, true).clicked() {
                state.full_access_confirm = true;
            }
        });
        divider(ui, theme);

        for (action_id, label) in [
            ("reply_text", "Model chat reply"),
            ("read_files", "Read workspace files"),
            ("run_command", "Run sandbox command"),
            ("send_file", "Send attachment"),
            ("delete_messages", "Destructive delete"),
        ] {
            let current = state
                .telegram
                .policy
                .actions
                .get(action_id)
                .copied()
                .unwrap_or(ActionRule::Ask);
            let mut idx = match current {
                ActionRule::Allow => 0,
                ActionRule::Ask => 1,
                ActionRule::Never => 2,
            };
            setting_row(ui, theme, None, label, None, |ui| {
                if segmented_tabs(ui, theme, &["Allow", "Ask", "Never"], &mut idx) {
                    let next = match idx {
                        0 => ActionRule::Allow,
                        2 => ActionRule::Never,
                        _ => ActionRule::Ask,
                    };
                    state.telegram.policy.actions.insert(action_id.into(), next);
                    changed = true;
                }
            });
        }
        if changed {
            state.save_telegram_state();
        }
    });

    caption(ui, theme, "Blocked Chats (777000 Always Blocked)");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.block_chat_input)
                    .hint_text("Chat ID to block")
                    .desired_width(220.0),
            );
            if pill_button(ui, theme, "Block", false, !state.block_chat_input.trim().is_empty()).clicked() {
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
            note(ui, theme, "No extra blocked chat IDs. Service chat 777000 and secret chats are blocked by policy.");
        } else {
            for cid in blocked {
                setting_row(ui, theme, None, &cid, Some("Blocked permanently"), |ui| {
                    if pill_button(ui, theme, "Unblock", false, true).clicked() {
                        state.telegram.policy.blocked_chats.remove(&cid);
                        state.save_telegram_state();
                    }
                });
            }
        }
        let _ = accent_mint();
    });
}

use dictator_guard::ssrf::is_local_ai_endpoint;
use eframe::egui::{self, Ui};

use crate::section::Section;
use crate::state::{AppState, CustomMcpServer};
use crate::theme::MonoTheme;
use crate::widgets::{caption, card_frame, divider, mono_switch, note, page_header, pill_button, segmented_tabs, setting_row};

pub fn draw(ui: &mut Ui, theme: MonoTheme, state: &mut AppState) {
    page_header(
        ui,
        theme,
        Section::Plugins.accent(),
        Section::Plugins.glyph(),
        "Plugins",
        "Built-in local capabilities and custom MCP endpoints",
    );

    segmented_tabs(ui, theme, &["All", "Apps", "Services", "Add-ons"], &mut state.plugins_tab);

    caption(ui, theme, "Capabilities");
    card_frame(theme).show(ui, |ui| {
        let filter = match state.plugins_tab {
            1 => Some("App"),
            2 => Some("Service"),
            3 => Some("Add-on"),
            _ => None,
        };
        let mut count = 0usize;
        let mut plugin_dirty = false;
        for plugin in &mut state.plugins {
            if let Some(kind) = filter
                && plugin.kind != kind
            {
                continue;
            }
            if count > 0 {
                divider(ui, theme);
            }
            count += 1;
            let sub = format!("{}  |  {}", plugin.kind, plugin.summary);
            setting_row(ui, theme, None, plugin.title, Some(&sub), |ui| {
                if mono_switch(ui, theme, &mut plugin.enabled, true).changed() {
                    plugin_dirty = true;
                }
            });
        }
        if plugin_dirty {
            state.save_plugin_flags();
        }
        if count == 0 {
            note(ui, theme, "No plugins match the selected category.");
        }
    });

    caption(ui, theme, "Custom Local MCP Endpoints");
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_name_input)
                    .hint_text("Name (e.g. git)")
                    .desired_width(130.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.mcp_url_input)
                    .hint_text("http://127.0.0.1:9000/mcp")
                    .desired_width(250.0),
            );
            if pill_button(
                ui,
                theme,
                "Add",
                false,
                !state.mcp_name_input.trim().is_empty() && !state.mcp_url_input.trim().is_empty(),
            )
            .clicked()
            {
                let url = state.mcp_url_input.trim().to_string();
                if is_local_ai_endpoint(&url) {
                    state.mcp_servers.push(CustomMcpServer {
                        name: state.mcp_name_input.trim().to_string(),
                        url,
                        enabled: true,
                    });
                    state.mcp_name_input.clear();
                    state.mcp_url_input.clear();
                    state.save_mcp_servers();
                } else {
                    state.error = Some("MCP URL must point to a local/private host".into());
                }
            }
        });
        divider(ui, theme);

        if state.mcp_servers.is_empty() {
            note(ui, theme, "No custom MCP servers added yet. Built-in stdio MCP is available via `dictator mcp`.");
        } else {
            let mut remove_idx = None;
            let mut dirty = false;
            for (idx, srv) in state.mcp_servers.iter_mut().enumerate() {
                if idx > 0 {
                    divider(ui, theme);
                }
                setting_row(ui, theme, None, &srv.name, Some(&srv.url), |ui| {
                    if pill_button(ui, theme, "Remove", true, true).clicked() {
                        remove_idx = Some(idx);
                    }
                    if mono_switch(ui, theme, &mut srv.enabled, true).changed() {
                        dirty = true;
                    }
                });
            }
            if let Some(idx) = remove_idx {
                state.mcp_servers.remove(idx);
                dirty = true;
            }
            if dirty {
                state.save_mcp_servers();
            }
        }
    });
}

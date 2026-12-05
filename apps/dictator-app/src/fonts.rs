use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

static FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Cantarell-Regular.otf");
static FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Cantarell-Bold.otf");
static FONT_MONO: &[u8] = include_bytes!("../assets/fonts/SourceCodePro-Regular.otf");

pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();

    defs.font_data
        .insert("ui_regular".into(), Arc::new(FontData::from_static(FONT_REGULAR)));
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "ui_regular".into());
    }

    defs.font_data
        .insert("ui_bold".into(), Arc::new(FontData::from_static(FONT_BOLD)));
    let mut bold_list = vec!["ui_bold".into()];
    if let Some(prop) = defs.families.get(&FontFamily::Proportional) {
        bold_list.extend(prop.iter().cloned());
    }
    defs.families.insert(FontFamily::Name("bold".into()), bold_list);

    defs.font_data
        .insert("ui_mono".into(), Arc::new(FontData::from_static(FONT_MONO)));
    if let Some(list) = defs.families.get_mut(&FontFamily::Monospace) {
        list.insert(0, "ui_mono".into());
        list.push("ui_regular".into());
    }

    ctx.set_fonts(defs);
}

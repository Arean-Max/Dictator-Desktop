use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();

    if let Some(bytes) = load_first(&regular_candidates()) {
        defs.font_data
            .insert("ui_regular".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "ui_regular".into());
        }
    }

    if let Some(bytes) = load_first(&bold_candidates()) {
        defs.font_data
            .insert("ui_bold".into(), Arc::new(FontData::from_owned(bytes)));
        let mut bold_list = vec!["ui_bold".into()];
        if let Some(prop) = defs.families.get(&FontFamily::Proportional) {
            bold_list.extend(prop.iter().cloned());
        }
        defs.families.insert(FontFamily::Name("bold".into()), bold_list);
    } else if let Some(prop) = defs.families.get(&FontFamily::Proportional).cloned() {
        defs.families.insert(FontFamily::Name("bold".into()), prop);
    }

    if let Some(bytes) = load_first(&mono_candidates()) {
        defs.font_data
            .insert("ui_mono".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = defs.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "ui_mono".into());
        }
    }
    if let Some(list) = defs.families.get_mut(&FontFamily::Monospace)
        && defs.font_data.contains_key("ui_regular")
    {
        list.push("ui_regular".into());
    }

    ctx.set_fonts(defs);
}

fn load_first(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

fn regular_candidates() -> Vec<&'static str> {
    if cfg!(target_os = "windows") {
        vec![
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ]
    } else {
        vec![
            "/usr/share/fonts/abattis-cantarell-fonts/Cantarell-Regular.otf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
    }
}

fn bold_candidates() -> Vec<&'static str> {
    if cfg!(target_os = "windows") {
        vec![
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
        ]
    } else {
        vec![
            "/usr/share/fonts/abattis-cantarell-fonts/Cantarell-Bold.otf",
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
    }
}

fn mono_candidates() -> Vec<&'static str> {
    if cfg!(target_os = "windows") {
        vec![
            "C:\\Windows\\Fonts\\consola.ttf",
            "C:\\Windows\\Fonts\\lucon.ttf",
        ]
    } else {
        vec![
            "/usr/share/fonts/adwaita-mono-fonts/AdwaitaMono-Regular.ttf",
            "/usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ]
    }
}

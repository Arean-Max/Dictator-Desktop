use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dictator_core::{
    AccentColors, AppPaths, LayoutMetrics, MonoPalette, Rgb, ThemeMode, UiLanguage,
};
use dictator_dictation::{DotScopeSimulation, DotScopeStage, DotScopeTuning};
use dictator_sandbox::MemoryKind;
use eframe::egui::{self, Color32, CornerRadius, RawInput, Rect, Shape, Vec2};

use dictator_app::app::DictatorApp;
use dictator_app::build_app_icon;
use dictator_app::dot_scope_view::paint_dot_scope;
use dictator_app::fonts;
use dictator_app::icons::{draw_icon, IconKind};
use dictator_app::search::match_feature_titles;
use dictator_app::section::{search_sections, Section};
use dictator_app::state::{AppState, ModalState, ModelTargetSlot};
use dictator_app::svg_path::{
    draw_svg_path, SVG_CLOUDFLARE, SVG_DISCORD, SVG_FIGMA, SVG_GITHUB, SVG_GMAIL, SVG_LINEAR,
    SVG_NOTION, SVG_SUPABASE, SVG_TODOIST, SVG_VERCEL,
};
use dictator_app::theme::MonoTheme;
use dictator_app::widgets;

struct TempAppEnv {
    root: PathBuf,
    paths: AppPaths,
}

impl TempAppEnv {
    fn new(tag: &str) -> Self {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("dictator-ui-acc-{tag}-{ts}"));
        let paths = AppPaths::from_roots(
            root.join("config"),
            root.join("data"),
            root.join("cache"),
        );
        let _ = paths.ensure_dirs();
        Self { root, paths }
    }
}

impl Drop for TempAppEnv {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn channel_lin(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        0.2126 * channel_lin(c.r()) + 0.7152 * channel_lin(c.g()) + 0.0722 * channel_lin(c.b())
    };
    let l1 = lum(a);
    let l2 = lum(b);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

fn run_headless_pass(
    ctx: &egui::Context,
    width: f32,
    height: f32,
    body: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(width, height))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, body);
    out.textures_delta.clear();
    out
}

fn render_frame(
    ctx: &egui::Context,
    app: &mut DictatorApp,
    width: f32,
    height: f32,
) -> egui::FullOutput {
    run_headless_pass(ctx, width, height, |ui| {
        app.render_ui(ui);
    })
}

fn render_settled_frame(
    ctx: &egui::Context,
    app: &mut DictatorApp,
    width: f32,
    height: f32,
) -> egui::FullOutput {
    let _ = render_frame(ctx, app, width, height);
    render_frame(ctx, app, width, height)
}

fn collect_texts_and_bounds(shapes: &[egui::epaint::ClippedShape], out_texts: &mut Vec<String>, bounds: &mut Vec<(Rect, Rect)>, fills: &mut Vec<(Rect, Color32)>) {
    fn walk(
        shape: &Shape,
        clip: Rect,
        out_texts: &mut Vec<String>,
        bounds: &mut Vec<(Rect, Rect)>,
        fills: &mut Vec<(Rect, Color32)>,
    ) {
        match shape {
            Shape::Noop => {}
            Shape::Vec(children) => {
                for ch in children {
                    walk(ch, clip, out_texts, bounds, fills);
                }
            }
            Shape::Text(ts) => {
                out_texts.push(ts.galley.text().to_string());
                let r = shape.visual_bounding_rect().intersect(clip);
                if r.is_positive() {
                    bounds.push((r, clip));
                }
            }
            Shape::Rect(rs) => {
                if rs.fill != Color32::TRANSPARENT {
                    fills.push((rs.rect, rs.fill));
                }
                let r = shape.visual_bounding_rect().intersect(clip);
                if r.is_positive() {
                    bounds.push((r, clip));
                }
            }
            _ => {
                let r = shape.visual_bounding_rect().intersect(clip);
                if r.is_positive() {
                    bounds.push((r, clip));
                }
            }
        }
    }
    for clipped in shapes {
        walk(&clipped.shape, clipped.clip_rect, out_texts, bounds, fills);
    }
}

fn count_primitives(shapes: &[egui::epaint::ClippedShape]) -> usize {
    fn count_shape(shape: &Shape) -> usize {
        match shape {
            Shape::Noop => 0,
            Shape::Vec(v) => v.iter().map(count_shape).sum(),
            _ => 1,
        }
    }
    shapes.iter().map(|cs| count_shape(&cs.shape)).sum()
}

#[test]
fn design_palette_metrics_and_wcag_parity() {
    assert_eq!(MonoPalette::DARK.background, Rgb::from_hex(0x121212));
    assert_eq!(MonoPalette::DARK.list_background, Rgb::from_hex(0x000000));
    assert_eq!(MonoPalette::DARK.card, Rgb::from_hex(0x1f1f1f));
    assert_eq!(MonoPalette::DARK.border, Rgb::from_hex(0x262626));
    assert_eq!(MonoPalette::DARK.text, Rgb::from_hex(0xffffff));
    assert_eq!(MonoPalette::DARK.gray_text, Rgb::from_hex(0x8a8a8a));

    assert_eq!(MonoPalette::LIGHT.background, Rgb::from_hex(0xffffff));
    assert_eq!(MonoPalette::LIGHT.list_background, Rgb::from_hex(0xf3f3f3));
    assert_eq!(MonoPalette::LIGHT.card, Rgb::from_hex(0xefefef));
    assert_eq!(MonoPalette::LIGHT.border, Rgb::from_hex(0xe3e3e3));
    assert_eq!(MonoPalette::LIGHT.text, Rgb::from_hex(0x000000));
    assert_eq!(MonoPalette::LIGHT.gray_text, Rgb::from_hex(0x7a7a7a));
    assert_eq!(MonoPalette::LIGHT.gray_foreground, Rgb::from_hex(0xc8c8c8));

    let light = MonoTheme::from_dark(false);
    assert_eq!(light.bg, Color32::WHITE);
    assert_eq!(light.card, Color32::WHITE);
    assert_eq!(light.sidebar_bg, Color32::from_rgb(243, 243, 245));
    assert_eq!(light.hero_card, Color32::from_rgb(249, 249, 251));
    assert_eq!(light.active_bg, Color32::from_rgb(10, 10, 10));
    assert_eq!(light.active_fg, Color32::WHITE);

    let dark = MonoTheme::from_dark(true);
    assert_eq!(dark.bg, Color32::from_rgb(18, 18, 18));
    assert_eq!(dark.sidebar_bg, Color32::from_rgb(20, 20, 22));
    assert_eq!(dark.card, Color32::from_rgb(28, 28, 30));
    assert_eq!(dark.hero_card, Color32::from_rgb(30, 30, 32));
    assert_eq!(dark.active_bg, Color32::WHITE);
    assert_eq!(dark.active_fg, Color32::BLACK);

    assert_eq!(AccentColors::ACCENT, Rgb(41, 158, 242));
    assert_eq!(AccentColors::VIOLET, Rgb(125, 92, 250));
    assert_eq!(AccentColors::MINT, Rgb(51, 204, 158));
    assert_eq!(AccentColors::AMBER, Rgb(250, 176, 51));
    assert_eq!(AccentColors::ROSE, Rgb(245, 92, 107));

    assert_eq!(LayoutMetrics::WINDOW_WIDTH, 980.0);
    assert_eq!(LayoutMetrics::WINDOW_HEIGHT, 680.0);
    assert_eq!(LayoutMetrics::MIN_WINDOW_WIDTH, 880.0);
    assert_eq!(LayoutMetrics::MIN_WINDOW_HEIGHT, 600.0);
    assert_eq!(LayoutMetrics::SIDEBAR_WIDTH, 220.0);
    assert_eq!(LayoutMetrics::CONTENT_WIDTH, 720.0);
    assert_eq!(LayoutMetrics::ICON_TILE_SIZE, 26.0);
    assert_eq!(LayoutMetrics::ICON_TILE_RADIUS, 7.0);
    assert_eq!(LayoutMetrics::ROW_PADDING, 14.0);
    assert_eq!(LayoutMetrics::ROW_SPACING, 12.0);
    assert_eq!(LayoutMetrics::CARD_RADIUS, 10.0);
    assert_eq!(LayoutMetrics::SIDEBAR_STATUS_HEIGHT, 52.0);
    assert_eq!(LayoutMetrics::content_inset(760.0), 20.0);
    assert_eq!(LayoutMetrics::content_inset(1200.0), 240.0);

    for t in [light, dark] {
        for surface in [t.bg, t.card, t.hero_card, t.sidebar_bg] {
            assert!(contrast(t.text, surface) >= 4.5);
            assert!(contrast(t.muted, surface) >= 4.5);
            assert!(contrast(t.ok, surface) >= 4.5);
            assert!(contrast(t.warn, surface) >= 4.5);
            assert!(contrast(t.danger, surface) >= 4.5);
        }
        assert!(contrast(t.active_fg, t.active_bg) >= 15.0);
        assert!(contrast(t.active_fg, t.switch_on) >= 15.0);
    }
}

#[test]
fn icon_and_svg_brand_accuracy() {
    let icon = build_app_icon();
    assert_eq!(icon.width, 64);
    assert_eq!(icon.height, 64);
    assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * 64 + x) * 4) as usize;
        [icon.rgba[i], icon.rgba[i + 1], icon.rgba[i + 2], icon.rgba[i + 3]]
    };
    assert_eq!(px(0, 0)[3], 0);
    assert_eq!(px(63, 0)[3], 0);
    assert_eq!(px(0, 63)[3], 0);
    assert_eq!(px(63, 63)[3], 0);
    assert_eq!(px(12, 12), [10, 10, 12, 255]);
    let orb_dots = (14..50)
        .flat_map(|y| (14..50).map(move |x| px(x, y)))
        .filter(|p| p[3] == 255 && p[0] >= 160 && p[0] == p[1] && p[1] == p[2])
        .count();
    assert!(orb_dots >= 25, "expected orbital sphere dots in center, found {orb_dots}");

    let all_icons = [
        IconKind::Home, IconKind::Dictation, IconKind::Chat, IconKind::Model,
        IconKind::Computer, IconKind::Plugins, IconKind::Memory, IconKind::Telegram,
        IconKind::System, IconKind::Secrets, IconKind::Privacy, IconKind::Updates,
        IconKind::Activity, IconKind::Search, IconKind::Power, IconKind::Sun,
        IconKind::Tray, IconKind::Theme, IconKind::Chevron, IconKind::Keyboard,
        IconKind::ArrowsLR, IconKind::Wand, IconKind::Bolt, IconKind::Plus,
        IconKind::Sparkle, IconKind::Terminal, IconKind::Disk, IconKind::Check,
        IconKind::KeyChip, IconKind::Gauge, IconKind::Claude, IconKind::OpenAi,
        IconKind::Ollama, IconKind::HuggingFace, IconKind::GitHub, IconKind::Notion,
        IconKind::Linear, IconKind::Figma, IconKind::Discord, IconKind::Vercel,
        IconKind::Supabase, IconKind::Gmail, IconKind::Cloudflare, IconKind::Todoist,
        IconKind::Speko, IconKind::Phone, IconKind::AimL,
    ];

    let ctx = egui::Context::default();
    fonts::install(&ctx);
    for kind in all_icons {
        let out = run_headless_pass(&ctx, 64.0, 64.0, |ui| {
            let rect = Rect::from_min_size(egui::pos2(8.0, 8.0), Vec2::splat(24.0));
            draw_icon(ui.painter(), rect, kind, Color32::BLACK);
        });
        let total = count_primitives(&out.shapes);
        assert!(total >= 1, "IconKind::{kind:?} painted no primitives");
        let mut texts = Vec::new();
        let mut bounds = Vec::new();
        let mut fills = Vec::new();
        collect_texts_and_bounds(&out.shapes, &mut texts, &mut bounds, &mut fills);
        for (r, _) in bounds {
            assert!(
                r.left() >= 6.0 && r.right() <= 34.0 && r.top() >= 6.0 && r.bottom() <= 34.0,
                "IconKind::{kind:?} escaped 24x24 target bounds: {r:?}"
            );
        }
    }

    let svgs = [
        ("github", SVG_GITHUB),
        ("notion", SVG_NOTION),
        ("linear", SVG_LINEAR),
        ("figma", SVG_FIGMA),
        ("discord", SVG_DISCORD),
        ("vercel", SVG_VERCEL),
        ("supabase", SVG_SUPABASE),
        ("gmail", SVG_GMAIL),
        ("cloudflare", SVG_CLOUDFLARE),
        ("todoist", SVG_TODOIST),
    ];
    for (name, path_data) in svgs {
        let out = run_headless_pass(&ctx, 48.0, 48.0, |ui| {
            let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::splat(16.0));
            draw_svg_path(ui.painter(), rect, path_data, Color32::BLACK);
        });
        let total = count_primitives(&out.shapes);
        assert!(total >= 10, "SVG {name} rendered too few scanlines: {total}");
        let mut texts = Vec::new();
        let mut bounds = Vec::new();
        let mut fills = Vec::new();
        collect_texts_and_bounds(&out.shapes, &mut texts, &mut bounds, &mut fills);
        for (r, _) in bounds {
            assert!(
                r.left() >= 9.0 && r.right() <= 27.0 && r.top() >= 9.0 && r.bottom() <= 27.0,
                "SVG {name} overflowed 16x16 bounds: {r:?}"
            );
        }
    }
}

#[test]
fn dot_scope_and_widget_geometry_accuracy() {
    let ctx = egui::Context::default();
    fonts::install(&ctx);
    let theme = MonoTheme::from_dark(true);

    for stage in [
        DotScopeStage::Recording,
        DotScopeStage::Processing,
        DotScopeStage::Done,
        DotScopeStage::Failed,
    ] {
        let mut sim = DotScopeSimulation::new(DotScopeTuning::default());
        sim.stage = stage;
        let out = run_headless_pass(&ctx, 200.0, 80.0, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                paint_dot_scope(ui, theme, &mut sim, 0.016, 0.72);
            });
        });
        let mut texts = Vec::new();
        let mut bounds = Vec::new();
        let mut fills = Vec::new();
        collect_texts_and_bounds(&out.shapes, &mut texts, &mut bounds, &mut fills);
        let circle_count = out
            .shapes
            .iter()
            .filter(|s| matches!(s.shape, Shape::Circle(_)))
            .count();
        assert!(circle_count >= 13, "DotScope ({stage:?}) must render >= 13 dots, got {circle_count}");
    }

    let out = run_headless_pass(&ctx, 400.0, 200.0, |ui| {
        let mut on = true;
        widgets::mono_switch(ui, theme, &mut on, true);
        widgets::icon_tile(ui, theme, IconKind::Home);
        widgets::hero_icon_tile(ui, theme, IconKind::Dictation);
    });
    let has_switch_track = out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Rect(rs) if (rs.rect.width() - 34.0).abs() < 0.5 && (rs.rect.height() - 19.0).abs() < 0.5)
    });
    let has_sidebar_tile = out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Rect(rs) if (rs.rect.width() - 26.0).abs() < 0.5 && (rs.rect.height() - 26.0).abs() < 0.5 && rs.corner_radius == CornerRadius::same(7))
    });
    let has_hero_tile = out.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Rect(rs) if (rs.rect.width() - 42.0).abs() < 0.5 && (rs.rect.height() - 42.0).abs() < 0.5 && rs.corner_radius == CornerRadius::same(10))
    });
    assert!(has_switch_track, "mono_switch must have 34x19 track");
    assert!(has_sidebar_tile, "icon_tile must be 26x26 with radius 7");
    assert!(has_hero_tile, "hero_icon_tile must be 42x42 with radius 10");
}

#[test]
fn sidebar_sections_search_and_l10n_accuracy() {
    let groups = Section::groups();
    assert_eq!(groups.len(), 4);
    assert!(groups[0].0.is_none());
    assert_eq!(groups[0].1, &[Section::Home, Section::Dictation]);
    assert_eq!(groups[1].0, Some(("Агент", "Agent")));
    assert_eq!(
        groups[1].1,
        &[Section::Model, Section::Computer, Section::Plugins, Section::Memory]
    );
    assert_eq!(groups[2].0, Some(("Разрешения", "Permissions")));
    assert_eq!(
        groups[2].1,
        &[Section::Telegram, Section::System, Section::Secrets]
    );
    assert_eq!(groups[3].0, Some(("Другое", "Other")));
    assert_eq!(groups[3].1, &[Section::Updates]);

    let all_sections = [
        Section::Home, Section::Dictation, Section::Model, Section::Computer,
        Section::Plugins, Section::Memory, Section::Telegram, Section::System,
        Section::Secrets, Section::Privacy, Section::Updates, Section::Activity,
        Section::Chat,
    ];
    for sec in all_sections {
        let ru = sec.title(UiLanguage::Ru);
        let en = sec.title(UiLanguage::En);
        assert!(!ru.is_empty());
        assert!(!en.is_empty());
        if sec != Section::Telegram && sec != Section::System {
            assert_ne!(ru, en, "Section::{sec:?} should have localized Ru and En labels");
        }
    }

    for (slug, expected) in [
        ("home", Section::Home),
        ("overview", Section::Home),
        ("dictation", Section::Dictation),
        ("model", Section::Model),
        ("computer", Section::Computer),
        ("plugins", Section::Plugins),
        ("memory", Section::Memory),
        ("telegram", Section::Telegram),
        ("system", Section::System),
        ("mac", Section::System),
        ("linux", Section::System),
        ("windows", Section::System),
        ("secrets", Section::Secrets),
        ("privacy", Section::Privacy),
        ("updates", Section::Updates),
        ("activity", Section::Activity),
        ("chat", Section::Chat),
        ("assistant", Section::Chat),
    ] {
        assert_eq!(Section::from_slug(slug), Some(expected));
    }
    assert!(Section::from_slug("unknown-section").is_none());

    for (query, lang, expected) in [
        ("whisper", UiLanguage::En, Section::Dictation),
        ("голос", UiLanguage::Ru, Section::Dictation),
        ("ollama", UiLanguage::En, Section::Model),
        ("bwrap", UiLanguage::En, Section::Computer),
        ("mcp", UiLanguage::En, Section::Plugins),
        ("sqlite", UiLanguage::En, Section::Memory),
        ("botfather", UiLanguage::En, Section::Telegram),
        ("vault", UiLanguage::En, Section::Secrets),
        ("lockdown", UiLanguage::En, Section::Privacy),
        ("journal", UiLanguage::En, Section::Activity),
        ("chat", UiLanguage::En, Section::Chat),
    ] {
        let res = search_sections(query, lang);
        assert!(
            res.iter().any(|(s, _)| *s == expected),
            "search({query:?}) should find {expected:?}"
        );
    }

    let openai_ru = match_feature_titles("openai", UiLanguage::Ru);
    assert!(openai_ru.iter().any(|t| t.contains("Подключить OpenAI")));
    assert!(openai_ru.iter().any(|t| t.contains("OPENAI_API_KEY")));
    let openai_en = match_feature_titles("openai", UiLanguage::En);
    assert!(openai_en.iter().any(|t| t.contains("Connect OpenAI")));
    assert!(match_feature_titles("тёмная", UiLanguage::Ru).iter().any(|t| t.contains("Тема")));
    assert!(match_feature_titles("dictation alt", UiLanguage::En).len() >= 1);
    assert!(match_feature_titles("nonexistent_feature_xyz", UiLanguage::Ru).is_empty());
}

#[test]
fn all_pages_themes_languages_and_overlays_render_cleanly() {
    let env = TempAppEnv::new("matrix");
    let ctx = egui::Context::default();
    let mut state = AppState::bootstrap_with(env.paths.clone(), false);
    if let Some(store) = &state.memory_store {
        let _ = store.add_memory(MemoryKind::Fact, "Prefers local models", "test");
        let _ = store.add_task("Prepare accuracy report", "today");
        let _ = store.log_activity("accuracy_check", "ok", "seeded test entry");
        state.reload_memories();
        state.reload_activities();
    }
    let _ = std::fs::write(env.paths.data_dir.join("notes.txt"), "accuracy sample content");
    state.refresh_workspace_files();
    state.computer_selected_file = Some(("notes.txt".into(), "accuracy sample content".into()));

    let mut app = DictatorApp::from_state(&ctx, state);
    let pages = [
        (Section::Home, "Dictator", "Dictator"),
        (Section::Dictation, "Диктовка", "Dictation"),
        (Section::Model, "Модель", "Model"),
        (Section::Computer, "Компьютер", "Computer"),
        (Section::Plugins, "Плагины", "Plugins"),
        (Section::Memory, "Память", "Memory"),
        (Section::Telegram, "Telegram", "Telegram"),
        (Section::System, if cfg!(windows) { "Windows" } else { "Linux" }, if cfg!(windows) { "Windows" } else { "Linux" }),
        (Section::Secrets, "Секреты", "Secrets"),
        (Section::Privacy, "Приватность", "Privacy"),
        (Section::Updates, "Обновления", "Updates"),
        (Section::Activity, "Активность", "Activity"),
        (Section::Chat, "Ассистент", "Assistant"),
    ];

    for (dark, mode) in [(false, ThemeMode::Light), (true, ThemeMode::Dark)] {
        let expected_theme = MonoTheme::from_dark(dark);
        for lang in [UiLanguage::Ru, UiLanguage::En] {
            for (sec, anchor_ru, anchor_en) in pages {
                app.state.config.theme = mode;
                app.state.config.language = lang;
                app.state.section = sec;
                let anchor = if lang == UiLanguage::Ru { anchor_ru } else { anchor_en };
                let out = render_frame(&ctx, &mut app, LayoutMetrics::WINDOW_WIDTH, LayoutMetrics::WINDOW_HEIGHT);
                assert!(
                    !ctx.global_style().interaction.selectable_labels,
                    "UI labels must stay non-selectable (no accidental text highlight)"
                );
                let mut texts = Vec::new();
                let mut bounds = Vec::new();
                let mut fills = Vec::new();
                collect_texts_and_bounds(&out.shapes, &mut texts, &mut bounds, &mut fills);

                assert!(
                    texts.iter().any(|t| t.contains(anchor)),
                    "Missing anchor text {anchor:?} on {sec:?} ({lang:?}, dark={dark})"
                );
                let has_sidebar = fills.iter().any(|(r, c)| {
                    *c == expected_theme.sidebar_bg
                        && (r.width() - LayoutMetrics::SIDEBAR_WIDTH).abs() <= 1.0
                        && r.height() >= LayoutMetrics::WINDOW_HEIGHT - 1.0
                });
                assert!(has_sidebar, "Sidebar fill/width mismatch on {sec:?} dark={dark}");
                let has_content_bg = fills.iter().any(|(r, c)| {
                    *c == expected_theme.bg && r.left() >= LayoutMetrics::SIDEBAR_WIDTH - 2.0
                });
                assert!(has_content_bg, "Content bg mismatch on {sec:?} dark={dark}");
                for (r, _clip) in bounds {
                    assert!(
                        r.left() >= -2.0 && r.right() <= LayoutMetrics::WINDOW_WIDTH + 2.0,
                        "Horizontal overflow on {sec:?} ({lang:?}, dark={dark}): {r:?}"
                    );
                }
            }
        }
    }

    for sec in [
        Section::Home, Section::Dictation, Section::Model, Section::Computer,
        Section::Plugins, Section::Memory,
    ] {
        app.state.section = sec;
        let out = render_frame(&ctx, &mut app, LayoutMetrics::MIN_WINDOW_WIDTH, LayoutMetrics::MIN_WINDOW_HEIGHT);
        let mut texts = Vec::new();
        let mut bounds = Vec::new();
        let mut fills = Vec::new();
        collect_texts_and_bounds(&out.shapes, &mut texts, &mut bounds, &mut fills);
        for (r, _) in bounds {
            assert!(
                r.right() <= LayoutMetrics::MIN_WINDOW_WIDTH + 2.0,
                "Horizontal overflow at min size 880x600 on {sec:?}: {r:?}"
            );
        }
    }

    app.state.config.theme = ThemeMode::Light;
    app.state.config.language = UiLanguage::Ru;
    app.state.section = Section::Home;
    app.state.hero_menu_open = true;
    app.state.show_setup_checklist = true;
    app.state.home_tip_idx = Some(0);
    let home_out = render_frame(&ctx, &mut app, 980.0, 680.0);
    let mut home_texts = Vec::new();
    let mut b = Vec::new();
    let mut f = Vec::new();
    collect_texts_and_bounds(&home_out.shapes, &mut home_texts, &mut b, &mut f);
    assert!(home_texts.iter().any(|t| t.contains("О программе")));
    assert!(home_texts.iter().any(|t| t.contains("Подключить Telegram")));
    app.state.hero_menu_open = false;

    app.state.section = Section::Dictation;
    app.state.hotkey_picker_open = false;
    app.state.dictation_more_open = false;
    app.state.config.dictation_toggle_mode = false;
    let dict_compact_out = render_frame(&ctx, &mut app, 980.0, 680.0);
    let mut dict_compact_texts = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&dict_compact_out.shapes, &mut dict_compact_texts, &mut b, &mut f);
    assert!(dict_compact_texts.iter().any(|t| t.contains("Слушаю")), "Dictation HUD pill must fit inside 680px default window");
    let has_compact_hud_pill = f.iter().any(|(_, c)| *c == Color32::from_rgb(15, 15, 17));
    assert!(has_compact_hud_pill, "Dictation HUD dark pill must render in compact view");

    app.state.hotkey_picker_open = true;
    app.state.dictation_more_open = true;
    app.state.config.dictation_toggle_mode = true;
    let dict_out = render_frame(&ctx, &mut app, 980.0, 1100.0);
    let mut dict_texts = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&dict_out.shapes, &mut dict_texts, &mut b, &mut f);
    assert!(dict_texts.iter().any(|t| t.contains("Esc")));
    assert!(dict_texts.iter().any(|t| t.contains("Микрофон")));
    assert!(dict_texts.iter().any(|t| t.contains("Готовность системы вставки")));
    assert!(dict_texts.iter().any(|t| t.contains("Слушаю")));
    let has_hud_pill = f.iter().any(|(_, c)| *c == Color32::from_rgb(15, 15, 17));
    assert!(has_hud_pill, "Dictation HUD dark pill must render");
    app.state.hotkey_picker_open = false;
    app.state.dictation_more_open = false;

    app.state.section = Section::Model;
    app.state.config.provider = "anthropic".into();
    let mod_out = render_frame(&ctx, &mut app, 980.0, 1200.0);
    let mut mod_t = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mod_out.shapes, &mut mod_t, &mut b, &mut f);
    assert!(mod_t.iter().any(|t| t.contains("Свои инструкции") || t.contains("Инструкции") || t.contains("Поведение")));
    assert!(!mod_t.iter().any(|t| t.contains("Отклонён") || t.contains("Rejected")));

    app.state.section = Section::Computer;
    for tab in [0usize, 1, 2] {
        app.state.computer_tab = tab;
        let cmp_out = render_frame(&ctx, &mut app, 980.0, 1100.0);
        let mut ct = Vec::new();
        b.clear();
        f.clear();
        collect_texts_and_bounds(&cmp_out.shapes, &mut ct, &mut b, &mut f);
        match tab {
            0 => assert!(ct.iter().any(|t| t.contains("ls -la"))),
            1 => assert!(ct.iter().any(|t| t.contains("accuracy sample content") || t.contains("notes.txt"))),
            _ => assert!(ct.iter().any(|t| t.contains("accuracy_check") || t.contains("seeded test entry"))),
        }
    }

    app.state.section = Section::Plugins;
    for tab in [0usize, 1, 2] {
        app.state.plugins_tab = tab;
        let p_out = render_frame(&ctx, &mut app, 980.0, 680.0);
        let mut pt = Vec::new();
        b.clear();
        f.clear();
        collect_texts_and_bounds(&p_out.shapes, &mut pt, &mut b, &mut f);
        assert!(pt.iter().any(|t| t.contains("Плагины")));
    }

    app.state.section = Section::Memory;
    app.state.memory_tab = 0;
    let mem0_out = render_frame(&ctx, &mut app, 980.0, 900.0);
    let mut mt0 = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mem0_out.shapes, &mut mt0, &mut b, &mut f);
    assert!(mt0.iter().any(|t| t.contains("Prefers local models")));

    app.state.memory_tab = 2;
    let mem_out = render_frame(&ctx, &mut app, 980.0, 900.0);
    let mut mt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mem_out.shapes, &mut mt, &mut b, &mut f);
    assert!(mt.iter().any(|t| t.contains("Prepare accuracy report")));

    app.state.status_panel_open = true;
    for (w, h) in [(980.0, 680.0), (880.0, 600.0)] {
        let st_out = render_settled_frame(&ctx, &mut app, w, h);
        let mut st = Vec::new();
        b.clear();
        f.clear();
        collect_texts_and_bounds(&st_out.shapes, &mut st, &mut b, &mut f);
        assert!(st.iter().any(|t| t.contains("Выйти")), "status panel missing Выйти at {w}x{h}; texts={st:?}");
        for (r, _) in &b {
            assert!(r.bottom() <= h + 2.0, "status panel overflowed bottom at {w}x{h}: {r:?}");
        }
    }
    app.state.status_panel_open = false;

    app.state.search_query = "openai".into();
    let oa_out = render_frame(&ctx, &mut app, 980.0, 680.0);
    let mut oat = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&oa_out.shapes, &mut oat, &mut b, &mut f);
    assert!(oat.iter().any(|t| t.contains("Поиск по функциям")));
    assert!(oat.iter().any(|t| t.contains("Подключить OpenAI")));
    assert!(oat.iter().any(|t| t.contains("Подключить")));
    assert!(oat.iter().any(|t| t.contains("OPENAI_API_KEY")));
    assert!(oat.iter().any(|t| t == "Главная"), "Sidebar navigation must remain visible during feature search");

    app.state.search_query = "тёмная".into();
    let th_out = render_frame(&ctx, &mut app, 980.0, 680.0);
    let mut tht = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&th_out.shapes, &mut tht, &mut b, &mut f);
    assert!(tht.iter().any(|t| t.contains("Тема оформления")));
    assert!(tht.iter().any(|t| t.contains("Тёмная")));

    app.state.search_query = "telegram".into();
    let sr_out = render_frame(&ctx, &mut app, 980.0, 680.0);
    let mut srt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&sr_out.shapes, &mut srt, &mut b, &mut f);
    assert!(srt.iter().any(|t| t.contains("Telegram-бот")));
    assert!(srt.iter().any(|t| t == "Telegram"));
    app.state.search_query.clear();

    app.state.active_modal = Some(ModalState::About);
    let ab_out = render_settled_frame(&ctx, &mut app, 980.0, 680.0);
    let mut abt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&ab_out.shapes, &mut abt, &mut b, &mut f);
    assert!(abt.iter().any(|t| t.contains(env!("CARGO_PKG_VERSION"))));
    assert!(abt.iter().any(|t| t.contains("Готово")));

    app.state.active_modal = Some(ModalState::ModelPicker {
        slot: ModelTargetSlot::Main,
        filter: String::new(),
    });
    let mp_all = render_settled_frame(&ctx, &mut app, 980.0, 680.0);
    let mut mpt_all = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mp_all.shapes, &mut mpt_all, &mut b, &mut f);
    let modal_box_all = f
        .iter()
        .filter(|(r, c)| *c == Color32::WHITE && r.width() >= 380.0 && r.left() > 220.0)
        .map(|(r, _)| r.height())
        .fold(0.0f32, f32::max);
    assert!(modal_box_all >= 290.0, "ModelPicker unfiltered modal collapsed: height={modal_box_all}");

    app.state.active_modal = Some(ModalState::ModelPicker {
        slot: ModelTargetSlot::Main,
        filter: "qwen".into(),
    });
    let mp_out = render_settled_frame(&ctx, &mut app, 980.0, 680.0);
    let mut mpt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mp_out.shapes, &mut mpt, &mut b, &mut f);
    assert!(mpt.iter().any(|t| t.to_lowercase().contains("qwen")));
    let modal_box = f
        .iter()
        .filter(|(r, c)| *c == Color32::WHITE && r.width() >= 380.0 && r.left() > 220.0)
        .map(|(r, _)| r.height())
        .fold(0.0f32, f32::max);
    assert!(modal_box >= 180.0 && modal_box <= modal_box_all, "ModelPicker filtered height invalid: {modal_box} vs {modal_box_all}");

    for m in [ModalState::ConfirmResetMemory, ModalState::ConfirmDisconnectTelegram] {
        app.state.active_modal = Some(m);
        let mo = render_settled_frame(&ctx, &mut app, 980.0, 680.0);
        assert!(count_primitives(&mo.shapes) > 10);
    }
    app.state.active_modal = None;

    app.state.config.provider = "custom".into();
    app.state.model_show_add = true;
    app.state.section = Section::Model;
    let cm_out = render_frame(&ctx, &mut app, 980.0, 1400.0);
    let mut cmt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&cm_out.shapes, &mut cmt, &mut b, &mut f);
    assert!(cmt.iter().any(|t| t.contains("Responses")));
    assert!(cmt.iter().any(|t| t.contains("Глубина размышлений")));

    app.state.vault_pass_input = zeroize::Zeroizing::new("test-passphrase-123".into());
    app.state.unlock_vault();
    app.state.telegram_reset_diffs = vec!["enabled reset to off".into()];
    app.state.telegram.policy.remember_always("read_files", Some("42".into()), None);
    app.state.section = Section::Telegram;
    let tg_out = render_frame(&ctx, &mut app, 980.0, 1400.0);
    let mut tgt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&tg_out.shapes, &mut tgt, &mut b, &mut f);
    assert!(tgt.iter().any(|t| t.contains("Сброс разрешений")));
    assert!(tgt.iter().any(|t| t.contains("Saved Messages")));
    assert!(tgt.iter().any(|t| t.contains("Разрешено всегда")));

    app.state.plugins_tab = 0;
    app.state.section = Section::Plugins;
    let pl_out = render_frame(&ctx, &mut app, 980.0, 2200.0);
    let mut plt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&pl_out.shapes, &mut plt, &mut b, &mut f);
    assert!(plt.iter().any(|t| t.contains("Speko")));
    assert!(plt.iter().any(|t| t.contains("Bland AI")));
    assert!(plt.iter().any(|t| t.contains("Права локальных инструментов")));

    app.state.config.backend = dictator_core::AgentBackend::Remote;
    app.state.config.ssh_profile = "prod-hermes".into();
    app.state.computer_tab = 0;
    app.state.section = Section::Computer;
    let cp_out = render_frame(&ctx, &mut app, 980.0, 1400.0);
    let mut cpt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&cp_out.shapes, &mut cpt, &mut b, &mut f);
    assert!(cpt.iter().any(|t| t.contains("Remote SSH")));
    assert!(cpt.iter().any(|t| t.contains("Сгенерировать скрипт")));

    app.state.deep_memory_install =
        dictator_app::state::DeepMemoryInstallState::Failed("sqlite disk busy".into());
    app.state.section = Section::Memory;
    let mem_out = render_frame(&ctx, &mut app, 980.0, 1200.0);
    let mut memt = Vec::new();
    b.clear();
    f.clear();
    collect_texts_and_bounds(&mem_out.shapes, &mut memt, &mut b, &mut f);
    assert!(memt.iter().any(|t| t.contains("Повторить")));
}

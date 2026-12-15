use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, CursorIcon, Painter, Pos2, Rect, Sense, Stroke, Vec2};

use crate::svg_path::{
    draw_svg_path, SVG_CLOUDFLARE, SVG_DISCORD, SVG_FIGMA, SVG_GITHUB, SVG_GMAIL, SVG_LINEAR,
    SVG_NOTION, SVG_SUPABASE, SVG_TODOIST, SVG_VERCEL,
};
use crate::theme::MonoTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Dictation,
    Chat,
    Model,
    Computer,
    Plugins,
    Memory,
    Telegram,
    System,
    Secrets,
    Privacy,
    Updates,
    Activity,
    Search,
    Power,
    Sun,
    Tray,
    Theme,
    Chevron,
    Keyboard,
    ArrowsLR,
    Wand,
    Bolt,
    Plus,
    Sparkle,
    Terminal,
    Disk,
    Check,
    KeyChip,
    Gauge,
    Claude,
    OpenAi,
    Ollama,
    HuggingFace,
    GitHub,
    Notion,
    Linear,
    Figma,
    Discord,
    Vercel,
    Supabase,
    Gmail,
    Cloudflare,
    Todoist,
    Speko,
    Phone,
    AimL,
}

pub fn draw_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new((s * 0.17).clamp(1.2, 2.0), color);

    match kind {
        IconKind::Home => {
            let pts = vec![
                pos2(c.x - s * 0.72, c.y - s * 0.04),
                pos2(c.x, c.y - s * 0.70),
                pos2(c.x + s * 0.72, c.y - s * 0.04),
                pos2(c.x + s * 0.54, c.y - s * 0.04),
                pos2(c.x + s * 0.54, c.y + s * 0.66),
                pos2(c.x + s * 0.18, c.y + s * 0.66),
                pos2(c.x + s * 0.18, c.y + s * 0.16),
                pos2(c.x - s * 0.18, c.y + s * 0.16),
                pos2(c.x - s * 0.18, c.y + s * 0.66),
                pos2(c.x - s * 0.54, c.y + s * 0.66),
                pos2(c.x - s * 0.54, c.y - s * 0.04),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Dictation => {
            let bars = [
                (-0.62, 0.24),
                (-0.31, 0.52),
                (0.0, 0.78),
                (0.31, 0.46),
                (0.62, 0.26),
            ];
            let bar_w = (s * 0.14).clamp(1.2, 2.2);
            for (dx, h) in bars {
                let x = c.x + dx * s;
                painter.line_segment(
                    [pos2(x, c.y - h * s), pos2(x, c.y + h * s)],
                    Stroke::new(bar_w, color),
                );
            }
        }
        IconKind::Chat => {
            let box_rect = Rect::from_center_size(pos2(c.x, c.y - s * 0.08), vec2(s * 1.24, s * 0.92));
            painter.rect_stroke(box_rect, CornerRadius::same(3), stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [pos2(c.x - s * 0.28, c.y + s * 0.40), pos2(c.x - s * 0.46, c.y + s * 0.66)],
                stroke,
            );
            for dx in [-0.28, 0.0, 0.28] {
                painter.circle_filled(pos2(c.x + dx * s, c.y - s * 0.08), s * 0.085, color);
            }
        }
        IconKind::Model | IconKind::KeyChip => {
            let body = Rect::from_center_size(c, vec2(s * 0.92, s * 0.92));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            let core = Rect::from_center_size(c, vec2(s * 0.36, s * 0.36));
            painter.rect_stroke(core, CornerRadius::same(1), Stroke::new(1.2, color), egui::StrokeKind::Middle);
            for off in [-0.24, 0.0, 0.24] {
                painter.line_segment([pos2(c.x + off * s, body.top()), pos2(c.x + off * s, c.y - s * 0.74)], stroke);
                painter.line_segment([pos2(c.x + off * s, body.bottom()), pos2(c.x + off * s, c.y + s * 0.74)], stroke);
                painter.line_segment([pos2(body.left(), c.y + off * s), pos2(c.x - s * 0.74, c.y + off * s)], stroke);
                painter.line_segment([pos2(body.right(), c.y + off * s), pos2(c.x + s * 0.74, c.y + off * s)], stroke);
            }
        }
        IconKind::Computer => {
            let scr = Rect::from_center_size(pos2(c.x, c.y - s * 0.14), vec2(s * 1.32, s * 0.90));
            painter.rect_stroke(scr, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment([pos2(c.x, scr.bottom()), pos2(c.x, c.y + s * 0.62)], stroke);
            painter.line_segment([pos2(c.x - s * 0.38, c.y + s * 0.62), pos2(c.x + s * 0.38, c.y + s * 0.62)], stroke);
        }
        IconKind::Plugins => {
            let body = Rect::from_center_size(pos2(c.x - s * 0.08, c.y + s * 0.08), vec2(s * 0.84, s * 0.84));
            painter.rect_filled(body, CornerRadius::same(2), color);
            painter.circle_filled(pos2(body.center().x, body.top() - s * 0.10), s * 0.19, color);
            painter.circle_filled(pos2(body.right() + s * 0.10, body.center().y), s * 0.19, color);
        }
        IconKind::Memory => {
            let thin = Stroke::new((s * 0.15).clamp(1.2, 1.7), color);
            painter.circle_stroke(pos2(c.x - s * 0.21, c.y), s * 0.36, thin);
            painter.circle_stroke(pos2(c.x + s * 0.21, c.y), s * 0.36, thin);
            painter.line_segment([pos2(c.x, c.y - s * 0.32), pos2(c.x, c.y + s * 0.32)], thin);
        }
        IconKind::Telegram => {
            let nose = pos2(c.x + s * 0.72, c.y - s * 0.54);
            let left = pos2(c.x - s * 0.72, c.y - s * 0.02);
            let mid = pos2(c.x - s * 0.10, c.y + s * 0.22);
            let bot = pos2(c.x + s * 0.28, c.y + s * 0.66);
            painter.add(egui::Shape::convex_polygon(vec![left, nose, mid], color, Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(vec![mid, nose, bot], color, Stroke::NONE));
        }
        IconKind::System => {
            let win = Rect::from_center_size(c, vec2(s * 1.32, s * 1.0));
            painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            let bar_y = win.top() + s * 0.32;
            painter.line_segment([pos2(win.left(), bar_y), pos2(win.right(), bar_y)], stroke);
            painter.circle_filled(pos2(win.left() + s * 0.22, win.top() + s * 0.16), s * 0.06, color);
            painter.circle_filled(pos2(win.left() + s * 0.40, win.top() + s * 0.16), s * 0.06, color);
        }
        IconKind::Secrets => {
            let head = pos2(c.x - s * 0.32, c.y);
            painter.circle_stroke(head, s * 0.30, stroke);
            painter.line_segment([pos2(head.x + s * 0.30, c.y), pos2(c.x + s * 0.68, c.y)], stroke);
            painter.line_segment([pos2(c.x + s * 0.42, c.y), pos2(c.x + s * 0.42, c.y + s * 0.26)], stroke);
            painter.line_segment([pos2(c.x + s * 0.64, c.y), pos2(c.x + s * 0.64, c.y + s * 0.26)], stroke);
        }
        IconKind::Privacy => {
            let pts = vec![
                pos2(c.x, c.y - s * 0.68),
                pos2(c.x + s * 0.56, c.y - s * 0.40),
                pos2(c.x + s * 0.46, c.y + s * 0.22),
                pos2(c.x, c.y + s * 0.68),
                pos2(c.x - s * 0.46, c.y + s * 0.22),
                pos2(c.x - s * 0.56, c.y - s * 0.40),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.circle_filled(c, s * 0.14, color);
        }
        IconKind::Updates => {
            painter.circle_stroke(c, s * 0.54, stroke);
            painter.line_segment([pos2(c.x, c.y - s * 0.30), pos2(c.x, c.y + s * 0.28)], stroke);
            painter.line_segment([pos2(c.x - s * 0.22, c.y + s * 0.08), pos2(c.x, c.y + s * 0.30)], stroke);
            painter.line_segment([pos2(c.x + s * 0.22, c.y + s * 0.08), pos2(c.x, c.y + s * 0.30)], stroke);
        }
        IconKind::Activity => {
            let pts = vec![
                pos2(c.x - s * 0.70, c.y),
                pos2(c.x - s * 0.32, c.y),
                pos2(c.x - s * 0.12, c.y - s * 0.52),
                pos2(c.x + s * 0.12, c.y + s * 0.52),
                pos2(c.x + s * 0.32, c.y),
                pos2(c.x + s * 0.70, c.y),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        IconKind::Search => {
            let ring = pos2(c.x - s * 0.14, c.y - s * 0.14);
            painter.circle_stroke(ring, s * 0.40, stroke);
            painter.line_segment(
                [pos2(ring.x + s * 0.28, ring.y + s * 0.28), pos2(c.x + s * 0.60, c.y + s * 0.60)],
                stroke,
            );
        }
        IconKind::Power => {
            let n = 16usize;
            let r = s * 0.52;
            let mut pts = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let a = -0.95 + (i as f32 / n as f32) * (std::f32::consts::TAU - 1.24);
                let ang = a - std::f32::consts::FRAC_PI_2;
                pts.push(pos2(c.x + ang.cos() * r, c.y + ang.sin() * r));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment([pos2(c.x, c.y - s * 0.70), pos2(c.x, c.y - s * 0.08)], stroke);
        }
        IconKind::Tray => {
            let win = Rect::from_center_size(c, vec2(s * 1.28, s * 0.94));
            painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            let bar = Rect::from_center_size(pos2(c.x, win.bottom() - s * 0.22), vec2(s * 0.72, s * 0.14));
            painter.rect_filled(bar, CornerRadius::same(1), color);
        }
        IconKind::Sun => {
            painter.circle_filled(c, s * 0.26, color);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * s * 0.42, c.y + a.sin() * s * 0.42),
                        pos2(c.x + a.cos() * s * 0.66, c.y + a.sin() * s * 0.66),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Gauge => {
            let n = 16usize;
            let r = s * 0.58;
            let start = std::f32::consts::PI * 0.80;
            let span = std::f32::consts::PI * 1.40;
            let mut pts = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let a = start + (i as f32 / n as f32) * span;
                pts.push(pos2(c.x + a.cos() * r, c.y + s * 0.06 + a.sin() * r));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.circle_filled(pos2(c.x, c.y + s * 0.14), s * 0.14, color);
            painter.line_segment(
                [pos2(c.x, c.y + s * 0.14), pos2(c.x + s * 0.36, c.y - s * 0.24)],
                stroke,
            );
        }
        IconKind::Theme => {
            painter.circle_stroke(c, s * 0.54, stroke);
            let pts = vec![
                pos2(c.x, c.y - s * 0.50),
                pos2(c.x + s * 0.38, c.y - s * 0.32),
                pos2(c.x + s * 0.50, c.y),
                pos2(c.x + s * 0.38, c.y + s * 0.32),
                pos2(c.x, c.y + s * 0.50),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Chevron => {
            let pts = vec![
                pos2(c.x - s * 0.22, c.y - s * 0.42),
                pos2(c.x + s * 0.22, c.y),
                pos2(c.x - s * 0.22, c.y + s * 0.42),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        IconKind::Keyboard => {
            let kb = Rect::from_center_size(c, vec2(s * 1.32, s * 0.84));
            painter.rect_stroke(kb, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            for dx in [-0.36, -0.12, 0.12, 0.36] {
                painter.circle_filled(pos2(c.x + dx * s, c.y - s * 0.10), s * 0.06, color);
            }
            painter.line_segment([pos2(c.x - s * 0.34, c.y + s * 0.20), pos2(c.x + s * 0.34, c.y + s * 0.20)], stroke);
        }
        IconKind::ArrowsLR => {
            painter.line_segment([pos2(c.x - s * 0.56, c.y), pos2(c.x + s * 0.56, c.y)], stroke);
            painter.line_segment([pos2(c.x - s * 0.30, c.y - s * 0.26), pos2(c.x - s * 0.56, c.y)], stroke);
            painter.line_segment([pos2(c.x - s * 0.30, c.y + s * 0.26), pos2(c.x - s * 0.56, c.y)], stroke);
            painter.line_segment([pos2(c.x + s * 0.30, c.y - s * 0.26), pos2(c.x + s * 0.56, c.y)], stroke);
            painter.line_segment([pos2(c.x + s * 0.30, c.y + s * 0.26), pos2(c.x + s * 0.56, c.y)], stroke);
        }
        IconKind::Wand => {
            painter.line_segment([pos2(c.x - s * 0.50, c.y + s * 0.50), pos2(c.x + s * 0.40, c.y - s * 0.40)], stroke);
            painter.circle_filled(pos2(c.x + s * 0.44, c.y - s * 0.44), s * 0.14, color);
        }
        IconKind::Bolt => {
            let pts = vec![
                pos2(c.x + s * 0.12, c.y - s * 0.66),
                pos2(c.x - s * 0.40, c.y + s * 0.06),
                pos2(c.x + s * 0.04, c.y + s * 0.06),
                pos2(c.x - s * 0.12, c.y + s * 0.66),
                pos2(c.x + s * 0.40, c.y - s * 0.06),
                pos2(c.x - s * 0.04, c.y - s * 0.06),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Plus => {
            painter.line_segment([pos2(c.x - s * 0.48, c.y), pos2(c.x + s * 0.48, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - s * 0.48), pos2(c.x, c.y + s * 0.48)], stroke);
        }
        IconKind::Sparkle => {
            for ang in [0.0f32, std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_4 * 3.0] {
                let dx = ang.cos() * s * 0.56;
                let dy = ang.sin() * s * 0.56;
                painter.line_segment([pos2(c.x - dx, c.y - dy), pos2(c.x + dx, c.y + dy)], stroke);
            }
        }
        IconKind::Terminal => {
            let box_r = Rect::from_center_size(c, vec2(s * 1.28, s * 0.96));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment([pos2(c.x - s * 0.34, c.y - s * 0.20), pos2(c.x - s * 0.12, c.y)], stroke);
            painter.line_segment([pos2(c.x - s * 0.34, c.y + s * 0.20), pos2(c.x - s * 0.12, c.y)], stroke);
            painter.line_segment([pos2(c.x + s * 0.02, c.y + s * 0.20), pos2(c.x + s * 0.34, c.y + s * 0.20)], stroke);
        }
        IconKind::Disk => {
            let box_r = Rect::from_center_size(c, vec2(s * 1.12, s * 1.12));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment([pos2(box_r.left() + s * 0.12, c.y + s * 0.24), pos2(box_r.right() - s * 0.12, c.y + s * 0.24)], stroke);
            painter.circle_filled(pos2(c.x + s * 0.26, c.y + s * 0.40), s * 0.07, color);
        }
        IconKind::Check => {
            let pts = vec![
                pos2(c.x - s * 0.40, c.y + s * 0.02),
                pos2(c.x - s * 0.10, c.y + s * 0.34),
                pos2(c.x + s * 0.44, c.y - s * 0.30),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        IconKind::Claude => {
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4 + 0.18;
                let inner = s * 0.18;
                let outer = if i % 2 == 0 { s * 0.66 } else { s * 0.48 };
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * inner, c.y + a.sin() * inner),
                        pos2(c.x + a.cos() * outer, c.y + a.sin() * outer),
                    ],
                    stroke,
                );
            }
        }
        IconKind::OpenAi => {
            painter.circle_stroke(c, s * 0.24, stroke);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3;
                let p = pos2(c.x + a.cos() * s * 0.36, c.y + a.sin() * s * 0.36);
                painter.circle_stroke(p, s * 0.22, stroke);
            }
        }
        IconKind::Ollama => {
            let head = Rect::from_center_size(pos2(c.x, c.y + s * 0.14), vec2(s * 0.84, s * 0.80));
            painter.rect_stroke(head, CornerRadius::same(4), stroke, egui::StrokeKind::Middle);
            painter.line_segment([pos2(head.left() + s * 0.12, head.top()), pos2(c.x - s * 0.34, c.y - s * 0.62)], stroke);
            painter.line_segment([pos2(c.x - s * 0.34, c.y - s * 0.62), pos2(c.x - s * 0.10, head.top())], stroke);
            painter.line_segment([pos2(head.right() - s * 0.12, head.top()), pos2(c.x + s * 0.34, c.y - s * 0.62)], stroke);
            painter.line_segment([pos2(c.x + s * 0.34, c.y - s * 0.62), pos2(c.x + s * 0.10, head.top())], stroke);
            painter.circle_filled(pos2(c.x - s * 0.16, c.y + s * 0.08), s * 0.08, color);
            painter.circle_filled(pos2(c.x + s * 0.16, c.y + s * 0.08), s * 0.08, color);
        }
        IconKind::HuggingFace => {
            painter.circle_stroke(c, s * 0.56, stroke);
            painter.circle_filled(pos2(c.x - s * 0.18, c.y - s * 0.12), s * 0.08, color);
            painter.circle_filled(pos2(c.x + s * 0.18, c.y - s * 0.12), s * 0.08, color);
            let smile = vec![
                pos2(c.x - s * 0.22, c.y + s * 0.12),
                pos2(c.x, c.y + s * 0.26),
                pos2(c.x + s * 0.22, c.y + s * 0.12),
            ];
            painter.add(egui::Shape::line(smile, stroke));
        }
        IconKind::GitHub => draw_svg_path(painter, rect.shrink(0.25), SVG_GITHUB, color),
        IconKind::Notion => draw_svg_path(painter, rect.shrink(0.25), SVG_NOTION, color),
        IconKind::Linear => draw_svg_path(painter, rect.shrink(0.25), SVG_LINEAR, color),
        IconKind::Figma => draw_svg_path(painter, rect.shrink(0.25), SVG_FIGMA, color),
        IconKind::Discord => draw_svg_path(painter, rect.shrink(0.25), SVG_DISCORD, color),
        IconKind::Vercel => draw_svg_path(painter, rect.shrink(0.25), SVG_VERCEL, color),
        IconKind::Supabase => draw_svg_path(painter, rect.shrink(0.25), SVG_SUPABASE, color),
        IconKind::Gmail => draw_svg_path(painter, rect.shrink(0.25), SVG_GMAIL, color),
        IconKind::Cloudflare => draw_svg_path(painter, rect.shrink(0.25), SVG_CLOUDFLARE, color),
        IconKind::Todoist => draw_svg_path(painter, rect.shrink(0.25), SVG_TODOIST, color),
        IconKind::Speko => {
            let pattern: [(i32, i32); 9] = [
                (1, 0),
                (2, 0),
                (0, 1),
                (1, 2),
                (2, 2),
                (2, 3),
                (0, 4),
                (1, 4),
                (2, 1),
            ];
            let step = (s * 2.0) / 5.0;
            let x0 = c.x - s * 0.65;
            let y0 = c.y - s * 0.85;
            let cell = step * 0.82;
            for (gx, gy) in pattern {
                if (gx, gy) == (2, 1) {
                    continue;
                }
                let r = Rect::from_min_size(
                    pos2(x0 + gx as f32 * step * 0.88, y0 + gy as f32 * step * 0.88),
                    vec2(cell, cell),
                );
                painter.rect_filled(r, CornerRadius::same(1), color);
            }
        }
        IconKind::Phone => {
            let handset = vec![
                pos2(c.x - s * 0.56, c.y - s * 0.42),
                pos2(c.x - s * 0.24, c.y - s * 0.56),
                pos2(c.x - s * 0.14, c.y - s * 0.18),
                pos2(c.x + s * 0.18, c.y + s * 0.14),
                pos2(c.x + s * 0.56, c.y + s * 0.24),
                pos2(c.x + s * 0.42, c.y + s * 0.56),
                pos2(c.x - s * 0.04, c.y + s * 0.36),
                pos2(c.x - s * 0.36, c.y + s * 0.04),
            ];
            painter.add(egui::Shape::line(handset, stroke));
            painter.circle_filled(pos2(c.x + s * 0.38, c.y - s * 0.38), s * 0.12, color);
        }
        IconKind::AimL => {
            let tri = vec![
                pos2(c.x, c.y - s * 0.68),
                pos2(c.x - s * 0.62, c.y + s * 0.56),
                pos2(c.x + s * 0.62, c.y + s * 0.56),
            ];
            painter.add(egui::Shape::line(tri, stroke));
            painter.line_segment(
                [pos2(c.x - s * 0.32, c.y + s * 0.12), pos2(c.x + s * 0.32, c.y + s * 0.12)],
                stroke,
            );
            painter.circle_filled(pos2(c.x, c.y - s * 0.68), s * 0.12, color);
        }
    }
}

pub fn paint_neural_orb_interactive(
    ui: &mut egui::Ui,
    theme: MonoTheme,
    time: f32,
    active: bool,
    spin_offset: &mut f32,
) -> egui::Response {
    let size = Vec2::splat(78.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.dragged() {
        *spin_offset += resp.drag_delta().x * 0.025 + resp.drag_delta().y * 0.012;
    }
    paint_orb_at(ui, rect, theme, time + *spin_offset, active);
    resp
}

pub fn paint_neural_orb(ui: &mut egui::Ui, theme: MonoTheme, time: f32, active: bool) {
    let size = Vec2::splat(78.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_orb_at(ui, rect, theme, time, active);
}

fn paint_orb_at(ui: &mut egui::Ui, rect: Rect, theme: MonoTheme, time: f32, active: bool) {
    let center = rect.center();
    let max_r = 28.0;
    let count = 210usize;
    let pointer = ui.ctx().pointer_hover_pos();

    for i in 0..count {
        let fi = i as f32;
        let h1 = ((fi * 12.9898).sin() * 43758.547).fract().abs();
        let h2 = ((fi * 78.233).sin() * 19341.123).fract().abs();
        let frac = (fi + 0.5) / count as f32;
        let radial = (frac.powf(0.55) * 0.82 + h1 * 0.24).clamp(0.0, 1.05) * max_r;
        let angle = fi * 2.399_963 + h2 * 0.55 + time * if active { 0.35 } else { 0.06 };
        let wobble = (fi * 1.3 + time * 1.7).sin() * if active { 1.1 } else { 0.35 };
        let mut p = Pos2::new(
            center.x + angle.cos() * (radial + wobble),
            center.y + angle.sin() * (radial - wobble * 0.5),
        );
        if let Some(mouse) = pointer {
            let delta = p - mouse;
            let dist = delta.length();
            if dist < 24.0 && dist > 0.5 {
                p += delta / dist * ((24.0 - dist) * 0.32);
            }
        }
        let edge_fade = (1.0 - (radial / (max_r * 1.1)).powf(1.3)).clamp(0.14, 1.0);
        let dot_r = if i % 9 == 0 {
            1.75
        } else if i % 4 == 0 {
            1.25
        } else if i % 2 == 0 {
            0.90
        } else {
            0.65
        };
        let alpha = (edge_fade * if active { 0.96 } else { 0.58 }).clamp(0.12, 1.0);
        ui.painter().circle_filled(p, dot_r, theme.text.linear_multiply(alpha));
    }
}

use eframe::egui::{pos2, Color32, Painter, Pos2, Rect};

pub fn draw_svg_path(painter: &Painter, rect: Rect, path_data: &str, color: Color32) {
    let subpaths = parse_subpaths(path_data);
    let sx = rect.width() / 24.0;
    let sy = rect.height() / 24.0;
    let ox = rect.left();
    let oy = rect.top();
    let mapped: Vec<Vec<Pos2>> = subpaths
        .into_iter()
        .filter(|p| p.len() >= 3)
        .map(|poly| poly.into_iter().map(|p| pos2(ox + p.x * sx, oy + p.y * sy)).collect())
        .collect();
    if mapped.is_empty() {
        return;
    }

    let step = 0.25f32;
    let half_band = 0.14f32;
    let mut xs: Vec<f32> = Vec::with_capacity(16);
    let mut y = rect.top() + 0.15;
    while y <= rect.bottom() - 0.15 {
        xs.clear();
        for poly in &mapped {
            let n = poly.len();
            for i in 0..n {
                let a = poly[i];
                let b = poly[(i + 1) % n];
                if (a.y > y) != (b.y > y) {
                    let t = (y - a.y) / (b.y - a.y);
                    xs.push(a.x + t * (b.x - a.x));
                }
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.chunks_exact(2) {
            if pair[1] - pair[0] > 0.08 {
                let x0 = pair[0];
                let x1 = pair[1].max(x0 + 0.55);
                painter.rect_filled(
                    Rect::from_min_max(pos2(x0, y - half_band), pos2(x1, y + half_band)),
                    0.0,
                    color,
                );
            }
        }
        y += step;
    }
}

fn parse_subpaths(data: &str) -> Vec<Vec<Pos2>> {
    let bytes = data.as_bytes();
    let mut idx = 0usize;
    let mut subpaths: Vec<Vec<Pos2>> = Vec::new();
    let mut current_poly: Vec<Pos2> = Vec::new();
    let mut cur = pos2(0.0, 0.0);
    let mut start = pos2(0.0, 0.0);
    let mut last_cubic: Option<Pos2> = None;
    let mut last_quad: Option<Pos2> = None;
    let mut cmd: u8 = 0;

    while idx < bytes.len() {
        skip_sep(bytes, &mut idx);
        if idx >= bytes.len() {
            break;
        }
        if bytes[idx].is_ascii_alphabetic() {
            cmd = bytes[idx];
            idx += 1;
        } else if cmd == 0 {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let origin = if rel { cur } else { pos2(0.0, 0.0) };
        match cmd.to_ascii_lowercase() {
            b'm' => {
                let (Some(x), Some(y)) = (next_num(bytes, &mut idx), next_num(bytes, &mut idx)) else {
                    break;
                };
                if current_poly.len() >= 3 {
                    subpaths.push(std::mem::take(&mut current_poly));
                } else {
                    current_poly.clear();
                }
                cur = pos2(origin.x + x, origin.y + y);
                start = cur;
                current_poly.push(cur);
                cmd = if rel { b'l' } else { b'L' };
                last_cubic = None;
                last_quad = None;
            }
            b'l' => {
                let (Some(x), Some(y)) = (next_num(bytes, &mut idx), next_num(bytes, &mut idx)) else {
                    break;
                };
                cur = pos2(origin.x + x, origin.y + y);
                current_poly.push(cur);
                last_cubic = None;
                last_quad = None;
            }
            b'h' => {
                let Some(x) = next_num(bytes, &mut idx) else {
                    break;
                };
                cur = pos2(if rel { cur.x + x } else { x }, cur.y);
                current_poly.push(cur);
                last_cubic = None;
                last_quad = None;
            }
            b'v' => {
                let Some(y) = next_num(bytes, &mut idx) else {
                    break;
                };
                cur = pos2(cur.x, if rel { cur.y + y } else { y });
                current_poly.push(cur);
                last_cubic = None;
                last_quad = None;
            }
            b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                ) else {
                    break;
                };
                let c1 = pos2(origin.x + x1, origin.y + y1);
                let c2 = pos2(origin.x + x2, origin.y + y2);
                let end = pos2(origin.x + x, origin.y + y);
                push_cubic(&mut current_poly, cur, c1, c2, end);
                cur = end;
                last_cubic = Some(c2);
                last_quad = None;
            }
            b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                ) else {
                    break;
                };
                let c1 = last_cubic.map_or(cur, |p| pos2(2.0 * cur.x - p.x, 2.0 * cur.y - p.y));
                let c2 = pos2(origin.x + x2, origin.y + y2);
                let end = pos2(origin.x + x, origin.y + y);
                push_cubic(&mut current_poly, cur, c1, c2, end);
                cur = end;
                last_cubic = Some(c2);
                last_quad = None;
            }
            b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                ) else {
                    break;
                };
                let ctrl = pos2(origin.x + x1, origin.y + y1);
                let end = pos2(origin.x + x, origin.y + y);
                push_quad(&mut current_poly, cur, ctrl, end);
                cur = end;
                last_quad = Some(ctrl);
                last_cubic = None;
            }
            b't' => {
                let (Some(x), Some(y)) = (next_num(bytes, &mut idx), next_num(bytes, &mut idx)) else {
                    break;
                };
                let ctrl = last_quad.map_or(cur, |p| pos2(2.0 * cur.x - p.x, 2.0 * cur.y - p.y));
                let end = pos2(origin.x + x, origin.y + y);
                push_quad(&mut current_poly, cur, ctrl, end);
                cur = end;
                last_quad = Some(ctrl);
                last_cubic = None;
            }
            b'a' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_flag(bytes, &mut idx),
                    next_flag(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                    next_num(bytes, &mut idx),
                ) else {
                    break;
                };
                let end = pos2(origin.x + x, origin.y + y);
                push_arc(&mut current_poly, cur, rx, ry, rot, large, sweep, end);
                cur = end;
                last_cubic = None;
                last_quad = None;
            }
            b'z' => {
                if current_poly.len() >= 3 {
                    subpaths.push(std::mem::take(&mut current_poly));
                } else {
                    current_poly.clear();
                }
                cur = start;
                last_cubic = None;
                last_quad = None;
                cmd = 0;
            }
            _ => break,
        }
    }
    if current_poly.len() >= 3 {
        subpaths.push(current_poly);
    }
    subpaths
}

fn push_cubic(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) {
    for step in 1..=6 {
        let t = step as f32 / 6.0;
        let u = 1.0 - t;
        let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
        let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
        out.push(pos2(x, y));
    }
}

fn push_quad(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2) {
    for step in 1..=5 {
        let t = step as f32 / 5.0;
        let u = 1.0 - t;
        let x = u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x;
        let y = u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y;
        out.push(pos2(x, y));
    }
}

fn skip_sep(bytes: &[u8], idx: &mut usize) {
    while *idx < bytes.len() && (bytes[*idx].is_ascii_whitespace() || bytes[*idx] == b',') {
        *idx += 1;
    }
}

fn next_num(bytes: &[u8], idx: &mut usize) -> Option<f32> {
    skip_sep(bytes, idx);
    if *idx >= bytes.len() {
        return None;
    }
    let start = *idx;
    if bytes[*idx] == b'-' || bytes[*idx] == b'+' {
        *idx += 1;
    }
    let mut seen_dot = false;
    while *idx < bytes.len() {
        let b = bytes[*idx];
        if b.is_ascii_digit() {
            *idx += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            *idx += 1;
        } else {
            break;
        }
    }
    if *idx == start {
        return None;
    }
    std::str::from_utf8(&bytes[start..*idx]).ok()?.parse::<f32>().ok()
}

fn next_flag(bytes: &[u8], idx: &mut usize) -> Option<bool> {
    skip_sep(bytes, idx);
    if *idx >= bytes.len() {
        return None;
    }
    match bytes[*idx] {
        b'0' => {
            *idx += 1;
            Some(false)
        }
        b'1' => {
            *idx += 1;
            Some(true)
        }
        _ => next_num(bytes, idx).map(|v| v != 0.0),
    }
}

fn push_arc(
    out: &mut Vec<Pos2>,
    p0: Pos2,
    rx_in: f32,
    ry_in: f32,
    rot_deg: f32,
    large: bool,
    sweep: bool,
    p1: Pos2,
) {
    if (p0.x - p1.x).abs() < 1e-4 && (p0.y - p1.y).abs() < 1e-4 {
        return;
    }
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-4 || ry < 1e-4 {
        out.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx2 = (p0.x - p1.x) * 0.5;
    let dy2 = (p0.y - p1.y) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let lambda = x1p2 / rx2 + y1p2 / ry2;
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-8);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let factor = sign * (num / den).sqrt();
    let cxp = factor * (rx * y1p / ry);
    let cyp = factor * (-ry * x1p / rx);
    let cx = cos_phi * cxp - sin_phi * cyp + (p0.x + p1.x) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (p0.y + p1.y) * 0.5;

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let vec_angle = |ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let dot = ax * bx + ay * by;
        let len = ((ax * ax + ay * ay) * (bx * bx + by * by)).sqrt().max(1e-8);
        let cos_v = (dot / len).clamp(-1.0, 1.0);
        let ang = cos_v.acos();
        if ax * by - ay * bx < 0.0 { -ang } else { ang }
    };
    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }
    for step in 1..=8 {
        let t = theta1 + dtheta * (step as f32 / 8.0);
        let (st, ct) = t.sin_cos();
        let ex = rx * ct;
        let ey = ry * st;
        out.push(pos2(cos_phi * ex - sin_phi * ey + cx, sin_phi * ex + cos_phi * ey + cy));
    }
}

pub const SVG_GITHUB: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";
pub const SVG_LINEAR: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";
pub const SVG_NOTION: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";
pub const SVG_FIGMA: &str = "M7.9 0.4H11.6V7.8H7.9A3.7 3.7 0 0 1 7.9 0.4ZM12.4 0.4H16.1A3.7 3.7 0 0 1 16.1 7.8H12.4V0.4ZM7.9 8.3H11.6V15.7H7.9A3.7 3.7 0 0 1 7.9 8.3ZM16.1 8.3A3.7 3.7 0 1 1 16.1 15.7A3.7 3.7 0 1 1 16.1 8.3ZM7.9 16.2H11.6V19.9A3.7 3.7 0 1 1 7.9 16.2Z";
pub const SVG_DISCORD: &str = "M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z";
pub const SVG_VERCEL: &str = "m12 1.608 12 20.784H0Z";
pub const SVG_SUPABASE: &str = "M11.9 1.036c-.015-.986-1.26-1.41-1.874-.637L.764 12.05C-.33 13.427.65 15.455 2.409 15.455h9.579l.113 7.51c.014.985 1.259 1.408 1.873.636l9.262-11.653c1.093-1.375.113-3.403-1.645-3.403h-9.642z";
pub const SVG_GMAIL: &str = "M24 5.457v13.909c0 .904-.732 1.636-1.636 1.636h-3.819V11.73L12 16.64l-6.545-4.91v9.273H1.636A1.636 1.636 0 0 1 0 19.366V5.457c0-2.023 2.309-3.178 3.927-1.964L5.455 4.64 12 9.548l6.545-4.91 1.528-1.145C21.69 2.28 24 3.434 24 5.457z";
pub const SVG_TODOIST: &str = "M21 0H3C1.35 0 0 1.35 0 3v3.858s3.854 2.24 4.098 2.38c.31.18.694.177 1.004 0 .26-.147 8.02-4.608 8.136-4.675.279-.161.58-.107.748-.01.164.097.606.348.84.48.232.134.221.502.013.622l-9.712 5.59c-.346.2-.69.204-1.048.002C3.478 10.907.998 9.463 0 8.882v2.02l4.098 2.38c.31.18.694.177 1.004 0 .26-.147 8.02-4.609 8.136-4.676.279-.16.58-.106.748-.008.164.096.606.347.84.48.232.133.221.5.013.62-.208.121-9.288 5.346-9.712 5.59-.346.2-.69.205-1.048.002C3.478 14.951.998 13.506 0 12.926v2.02l4.098 2.38c.31.18.694.177 1.004 0 .26-.147 8.02-4.609 8.136-4.676.279-.16.58-.106.748-.009.164.097.606.348.84.48.232.133.221.502.013.622l-9.712 5.59c-.346.199-.69.204-1.048.001C3.478 18.994.998 17.55 0 16.97V21c0 1.65 1.35 3 3 3h18c1.65 0 3-1.35 3-3V3c0-1.65-1.35-3-3-3z";
pub const SVG_CLOUDFLARE: &str = "M16.5088 16.8447c.1475-.5068.0908-.9707-.1553-1.3154-.2246-.3164-.6045-.499-1.0615-.5205l-8.6592-.1123a.1559.1559 0 0 1-.1333-.0713c-.0283-.042-.0351-.0986-.021-.1553.0278-.084.1123-.1484.2036-.1562l8.7359-.1123c1.0351-.0489 2.1601-.8868 2.5537-1.9136l.499-1.3013c.0215-.0561.0293-.1128.0147-.168-.5625-2.5463-2.835-4.4453-5.5499-4.4453-2.5039 0-4.6284 1.6177-5.3876 3.8614-.4927-.3658-1.1187-.5625-1.794-.499-1.2026.119-2.1665 1.083-2.2861 2.2856-.0283.31-.0069.6128.0635.894C1.5683 13.171 0 14.7754 0 16.752c0 .1748.0142.3515.0352.5273.0141.083.0844.1475.1689.1475h15.9814c.0909 0 .1758-.0645.2032-.1553l.12-.4268z";
pub const SVG_HUGGINGFACE: &str = "M12.025 1.13c-5.77 0-10.449 4.647-10.449 10.378 0 5.731 4.678 10.378 10.449 10.378 5.77 0 10.449-4.647 10.449-10.378 0-5.731-4.678-10.378-10.449-10.378z";

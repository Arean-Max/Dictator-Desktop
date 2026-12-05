use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};

pub fn draw_svg_path(painter: &Painter, rect: Rect, path_data: &str, color: Color32) {
    let subpaths = parse_subpaths(path_data);
    let sx = rect.width() / 24.0;
    let sy = rect.height() / 24.0;
    let ox = rect.left();
    let oy = rect.top();
    for pts in subpaths {
        if pts.len() < 3 {
            continue;
        }
        let mapped: Vec<Pos2> = pts
            .into_iter()
            .map(|p| pos2(ox + p.x * sx, oy + p.y * sy))
            .collect();
        painter.add(Shape::convex_polygon(mapped, color, Stroke::NONE));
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

pub const SVG_GITHUB: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";
pub const SVG_LINEAR: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";
pub const SVG_NOTION: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933z";
pub const SVG_HUGGINGFACE: &str = "M12.025 1.13c-5.77 0-10.449 4.647-10.449 10.378 0 5.731 4.678 10.378 10.449 10.378 5.77 0 10.449-4.647 10.449-10.378 0-5.731-4.678-10.378-10.449-10.378z";

//! SVG 几何/数值解析：2D 仿射变换、颜色、数字、`path d` 子集（曲线采样成折线）。

use cpui::Color;

use super::SvgError;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Copy)]
pub(super) struct Mat {
    pub(super) a: f32,
    pub(super) b: f32,
    pub(super) c: f32,
    pub(super) d: f32,
    pub(super) e: f32,
    pub(super) f: f32,
}

impl Mat {
    pub(super) const IDENTITY: Mat = Mat {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        e: 0.,
        f: 0.,
    };

    pub(super) fn mul(self, other: Mat) -> Mat {
        Mat {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    pub(super) fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    pub(super) fn scale_factor(&self) -> f32 {
        ((self.a * self.a + self.b * self.b + self.c * self.c + self.d * self.d) / 2.0)
            .sqrt()
            .max(0.01)
    }
}

pub(super) fn parse_length(raw: &str) -> Option<f32> {
    let value = raw.trim();
    let value = value
        .strip_suffix("px")
        .or_else(|| value.strip_suffix("pt"))
        .unwrap_or(value)
        .trim();
    value.parse::<f32>().ok().filter(|v| v.is_finite())
}

pub(super) fn parse_numbers(raw: &str) -> Result<Vec<f32>, SvgError> {
    let mut out = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut Vec<f32>| -> Result<(), SvgError> {
        if current.is_empty() {
            return Ok(());
        }
        let value = current
            .parse::<f32>()
            .map_err(|_| SvgError::Invalid(format!("number {current}")))?;
        out.push(value);
        current.clear();
        Ok(())
    };
    for c in raw.chars() {
        if c.is_ascii_digit() || c == '.' {
            current.push(c);
        } else if c == '-' || c == '+' {
            if !current.is_empty() && !current.ends_with('e') && !current.ends_with('E') {
                flush(&mut current, &mut out)?;
            }
            current.push(c);
        } else if (c == 'e' || c == 'E') && !current.is_empty() {
            current.push(c);
        } else {
            flush(&mut current, &mut out)?;
        }
    }
    flush(&mut current, &mut out)?;
    Ok(out)
}

pub(super) fn parse_color(raw: &str) -> Option<Color> {
    let v = raw.trim().to_ascii_lowercase();
    if let Some(hex) = v.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let expand = |c: char| u32::from_str_radix(&format!("{c}{c}"), 16).ok();
                let mut chars = hex.chars();
                let r = expand(chars.next()?)?;
                let g = expand(chars.next()?)?;
                let b = expand(chars.next()?)?;
                Some(Color::hex((r << 16) | (g << 8) | b))
            }
            6 => u32::from_str_radix(hex, 16).ok().map(Color::hex),
            _ => None,
        };
    }
    if let Some(inner) = v.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let nums: Vec<u32> = inner
            .split(',')
            .filter_map(|part| {
                part.trim()
                    .parse::<f32>()
                    .ok()
                    .map(|n| n.clamp(0., 255.) as u32)
            })
            .collect();
        if nums.len() == 3 {
            return Some(Color::hex((nums[0] << 16) | (nums[1] << 8) | nums[2]));
        }
    }
    let hex = match v.as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "blue" => 0x0000ff,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "gray" | "grey" => 0x808080,
        "lightgray" | "lightgrey" => 0xd3d3d3,
        "darkgray" | "darkgrey" => 0xa9a9a9,
        "cyan" => 0x00ffff,
        "magenta" => 0xff00ff,
        "brown" => 0xa52a2a,
        "navy" => 0x000080,
        "teal" => 0x008080,
        _ => return None,
    };
    Some(Color::hex(hex))
}

pub(super) fn transform_of(node: &roxmltree::Node<'_, '_>) -> Result<Option<Mat>, SvgError> {
    let Some(raw) = node.attribute("transform") else {
        return Ok(None);
    };
    let mut mat = Mat::IDENTITY;
    let bytes = raw.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b',') {
            at += 1;
        }
        if at >= bytes.len() {
            break;
        }
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_alphabetic() {
            at += 1;
        }
        let name = &raw[start..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] != b'(' {
            return Err(SvgError::Invalid(format!("transform {name}")));
        }
        let close = raw[at..]
            .find(')')
            .map(|i| at + i)
            .ok_or_else(|| SvgError::Invalid("transform paren".into()))?;
        let args = parse_numbers(&raw[at + 1..close])?;
        at = close + 1;
        let local = match name {
            "translate" => {
                let tx = args.first().copied().unwrap_or(0.0);
                let ty = args.get(1).copied().unwrap_or(0.0);
                Mat {
                    e: tx,
                    f: ty,
                    ..Mat::IDENTITY
                }
            }
            "scale" => {
                let sx = args.first().copied().unwrap_or(1.0);
                let sy = args.get(1).copied().unwrap_or(sx);
                Mat {
                    a: sx,
                    d: sy,
                    ..Mat::IDENTITY
                }
            }
            "rotate" => {
                let deg = args.first().copied().unwrap_or(0.0).to_radians();
                let (cos, sin) = (deg.cos(), deg.sin());
                let rot = Mat {
                    a: cos,
                    b: sin,
                    c: -sin,
                    d: cos,
                    ..Mat::IDENTITY
                };
                if let (Some(cx), Some(cy)) = (args.get(1).copied(), args.get(2).copied()) {
                    let to = Mat {
                        e: cx,
                        f: cy,
                        ..Mat::IDENTITY
                    };
                    let back = Mat {
                        e: -cx,
                        f: -cy,
                        ..Mat::IDENTITY
                    };
                    to.mul(rot).mul(back)
                } else {
                    rot
                }
            }
            "matrix" if args.len() >= 6 => Mat {
                a: args[0],
                b: args[1],
                c: args[2],
                d: args[3],
                e: args[4],
                f: args[5],
            },
            _ => return Err(SvgError::Unsupported(format!("transform {name}"))),
        };
        mat = mat.mul(local);
    }
    Ok(Some(mat))
}

pub(super) fn parse_path(raw: &str, max_points: usize) -> Result<Vec<Vec<(f32, f32)>>, SvgError> {
    let mut tokens = PathTokens::new(raw);
    let mut subpaths: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let mut finished_points = 0usize;
    let (mut x, mut y, mut start_x, mut start_y) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut last_cmd, mut cmd) = (' ', ' ');
    let (mut last_ctrl, mut last_quad) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    while tokens.skip_separators() {
        if tokens.peek_letter() {
            cmd = tokens.read_letter();
        } else if cmd == ' ' {
            return Err(SvgError::Invalid("path command".into()));
        }
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        match upper {
            'M' => {
                if !current.is_empty() {
                    finished_points += current.len();
                    subpaths.push(std::mem::take(&mut current));
                }
                let (mut nx, mut ny) = tokens.pair()?;
                if relative {
                    nx += x;
                    ny += y;
                }
                x = nx;
                y = ny;
                start_x = x;
                start_y = y;
                current.push((x, y));
                last_cmd = 'M';
                cmd = if relative { 'l' } else { 'L' };
            }
            'L' => {
                let (mut nx, mut ny) = tokens.pair()?;
                if relative {
                    nx += x;
                    ny += y;
                }
                x = nx;
                y = ny;
                current.push((x, y));
                last_cmd = 'L';
            }
            'H' => {
                let mut nx = tokens.number()?;
                if relative {
                    nx += x;
                }
                x = nx;
                current.push((x, y));
                last_cmd = 'H';
            }
            'V' => {
                let mut ny = tokens.number()?;
                if relative {
                    ny += y;
                }
                y = ny;
                current.push((x, y));
                last_cmd = 'V';
            }
            'C' => {
                let mut c1 = tokens.pair()?;
                let mut c2 = tokens.pair()?;
                let mut end = tokens.pair()?;
                if relative {
                    c1 = (c1.0 + x, c1.1 + y);
                    c2 = (c2.0 + x, c2.1 + y);
                    end = (end.0 + x, end.1 + y);
                }
                sample_cubic(&mut current, (x, y), c1, c2, end, 16);
                last_ctrl = c2;
                x = end.0;
                y = end.1;
                last_cmd = 'C';
            }
            'S' => {
                let c1 = if matches!(last_cmd, 'C' | 'S') {
                    (2.0 * x - last_ctrl.0, 2.0 * y - last_ctrl.1)
                } else {
                    (x, y)
                };
                let mut c2 = tokens.pair()?;
                let mut end = tokens.pair()?;
                if relative {
                    c2 = (c2.0 + x, c2.1 + y);
                    end = (end.0 + x, end.1 + y);
                }
                sample_cubic(&mut current, (x, y), c1, c2, end, 16);
                last_ctrl = c2;
                x = end.0;
                y = end.1;
                last_cmd = 'S';
            }
            'Q' => {
                let mut c = tokens.pair()?;
                let mut end = tokens.pair()?;
                if relative {
                    c = (c.0 + x, c.1 + y);
                    end = (end.0 + x, end.1 + y);
                }
                sample_quad(&mut current, (x, y), c, end, 12);
                last_quad = c;
                x = end.0;
                y = end.1;
                last_cmd = 'Q';
            }
            'T' => {
                let c = if matches!(last_cmd, 'Q' | 'T') {
                    (2.0 * x - last_quad.0, 2.0 * y - last_quad.1)
                } else {
                    (x, y)
                };
                let mut end = tokens.pair()?;
                if relative {
                    end = (end.0 + x, end.1 + y);
                }
                sample_quad(&mut current, (x, y), c, end, 12);
                last_quad = c;
                x = end.0;
                y = end.1;
                last_cmd = 'T';
            }
            'Z' => {
                if !current.is_empty() {
                    current.push((start_x, start_y));
                }
                x = start_x;
                y = start_y;
                last_cmd = 'Z';
            }
            'A' => {
                let rx = tokens.number()?.abs();
                let ry = tokens.number()?.abs();
                let rotation = tokens.number()?;
                let large_arc = tokens.flag()?;
                let sweep = tokens.flag()?;
                let mut end = tokens.pair()?;
                if relative {
                    end = (end.0 + x, end.1 + y);
                }
                if rx > 0.0 && ry > 0.0 {
                    sample_arc(
                        &mut current,
                        (x, y),
                        end,
                        rx,
                        ry,
                        rotation,
                        large_arc,
                        sweep,
                    );
                } else if end != (x, y) {
                    current.push(end);
                }
                x = end.0;
                y = end.1;
                last_cmd = 'A';
            }
            _ => return Err(SvgError::Invalid(format!("path command {cmd}"))),
        }
        if finished_points + current.len() > max_points {
            return Err(SvgError::Unsupported("path complexity".into()));
        }
    }
    if !current.is_empty() {
        subpaths.push(current);
    }
    Ok(subpaths)
}

fn sample_cubic(
    out: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    steps: usize,
) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
}

fn sample_quad(
    out: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    c: (f32, f32),
    p1: (f32, f32),
    steps: usize,
) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0;
        let y = u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1;
        out.push((x, y));
    }
}

/// 端点参数化椭圆弧 → 中心参数化 → 采样折线（含终点）。
#[allow(clippy::too_many_arguments)]
fn sample_arc(
    out: &mut Vec<(f32, f32)>,
    from: (f32, f32),
    to: (f32, f32),
    mut rx: f32,
    mut ry: f32,
    rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
) {
    if from == to {
        return;
    }
    let phi = rotation_deg.to_radians();
    let (sin_phi, cos_phi) = (phi.sin(), phi.cos());
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let sign = if large_arc != sweep { 1.0 } else { -1.0 };
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coef = if den > 0.0 {
        sign * (num / den).sqrt()
    } else {
        0.0
    };
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_phi * cxp - sin_phi * cyp + (from.0 + to.0) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (from.1 + to.1) / 2.0;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let start = uy.atan2(ux);
    let mut delta = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let steps = ((delta.abs() / (std::f32::consts::PI / 16.0)).ceil() as usize).clamp(2, 128);
    for i in 1..=steps {
        if i == steps {
            out.push(to);
            break;
        }
        let t = start + delta * (i as f32 / steps as f32);
        let (sin_t, cos_t) = (t.sin(), t.cos());
        let x = cos_phi * rx * cos_t - sin_phi * ry * sin_t + cx;
        let y = sin_phi * rx * cos_t + cos_phi * ry * sin_t + cy;
        out.push((x, y));
    }
}

struct PathTokens<'a> {
    chars: &'a [u8],
    at: usize,
    raw: &'a str,
}

impl<'a> PathTokens<'a> {
    fn new(raw: &'a str) -> Self {
        PathTokens {
            chars: raw.as_bytes(),
            at: 0,
            raw,
        }
    }

    fn skip_separators(&mut self) -> bool {
        while self.at < self.chars.len()
            && (self.chars[self.at].is_ascii_whitespace() || self.chars[self.at] == b',')
        {
            self.at += 1;
        }
        self.at < self.chars.len()
    }

    fn peek_letter(&self) -> bool {
        self.at < self.chars.len() && self.chars[self.at].is_ascii_alphabetic()
    }

    fn read_letter(&mut self) -> char {
        let c = self.chars[self.at] as char;
        self.at += 1;
        c
    }

    fn number(&mut self) -> Result<f32, SvgError> {
        self.skip_separators();
        let start = self.at;
        if self.at < self.chars.len()
            && (self.chars[self.at] == b'-' || self.chars[self.at] == b'+')
        {
            self.at += 1;
        }
        let mut has_digit = false;
        while self.at < self.chars.len() && self.chars[self.at].is_ascii_digit() {
            has_digit = true;
            self.at += 1;
        }
        if self.at < self.chars.len() && self.chars[self.at] == b'.' {
            self.at += 1;
            while self.at < self.chars.len() && self.chars[self.at].is_ascii_digit() {
                has_digit = true;
                self.at += 1;
            }
        }
        if !has_digit {
            return Err(SvgError::Invalid("path number".into()));
        }
        self.raw[start..self.at]
            .parse::<f32>()
            .map_err(|_| SvgError::Invalid("path number".into()))
    }

    fn pair(&mut self) -> Result<(f32, f32), SvgError> {
        let x = self.number()?;
        let y = self.number()?;
        Ok((x, y))
    }

    /// 圆弧标志位是单个 `0`/`1`，允许与后续数字无分隔地连写。
    fn flag(&mut self) -> Result<bool, SvgError> {
        self.skip_separators();
        match self.chars.get(self.at) {
            Some(b'0') => {
                self.at += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.at += 1;
                Ok(true)
            }
            _ => Err(SvgError::Invalid("path flag".into())),
        }
    }
}

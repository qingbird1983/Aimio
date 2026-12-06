// ------------------------------------------------------------------ DOM

use gpui_kit::gpui::*;

use super::Item;

pub(super) struct El {
    pub(super) name: String,
    pub(super) class: Vec<String>,
    pub(super) style: Vec<(String, String)>,
    pub(super) attrs: Vec<(String, String)>,
    pub(super) kids: Vec<N>,
}

pub(super) enum N {
    El(El),
    Text(String),
}

impl El {
    pub(super) fn has(&self, c: &str) -> bool {
        self.class.iter().any(|x| x == c)
    }
    pub(super) fn any(&self, cs: &[&str]) -> bool {
        cs.iter().any(|c| self.has(c))
    }
    pub(super) fn style(&self, k: &str) -> Option<&str> {
        self.style
            .iter()
            .rev()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
    pub(super) fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
    pub(super) fn els(&self) -> impl Iterator<Item = &El> {
        self.kids
            .iter()
            .filter_map(|k| if let N::El(e) = k { Some(e) } else { None })
    }
    pub(super) fn find(&self, c: &str) -> Option<&El> {
        if self.has(c) {
            return Some(self);
        }
        self.els().find_map(|e| e.find(c))
    }
}

pub(super) fn parse(html: &str) -> Option<El> {
    use quick_xml::events::{BytesStart, Event};
    let mut reader = quick_xml::Reader::from_str(html);
    reader.config_mut().trim_text(false);
    let new_el = |e: &BytesStart| -> El {
        let mut el = El {
            name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
            class: vec![],
            style: vec![],
            attrs: vec![],
            kids: vec![],
        };
        for a in e.attributes().flatten() {
            let k = String::from_utf8_lossy(a.key.as_ref()).into_owned();
            let v = a
                .unescape_value()
                .map(|v| v.into_owned())
                .unwrap_or_default();
            match k.as_str() {
                // katex-rs prefixes generic class names (`katex-base`, ...).
                "class" => {
                    el.class = v
                        .split_whitespace()
                        .map(|c| match c.strip_prefix("katex-") {
                            Some(r) if !matches!(r, "html" | "display" | "mathml" | "version") => {
                                r.to_string()
                            }
                            _ => c.to_string(),
                        })
                        .collect()
                }
                "style" => {
                    el.style = v
                        .split(';')
                        .filter_map(|d| d.split_once(':'))
                        .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
                        .collect()
                }
                _ => el.attrs.push((k, v)),
            }
        }
        el
    };
    let mut stack = vec![El {
        name: "#root".into(),
        class: vec![],
        style: vec![],
        attrs: vec![],
        kids: vec![],
    }];
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => stack.push(new_el(&e)),
            Event::Empty(e) => {
                let el = new_el(&e);
                stack.last_mut()?.kids.push(N::El(el));
            }
            Event::End(_) => {
                let el = stack.pop()?;
                stack.last_mut()?.kids.push(N::El(el));
            }
            Event::Text(t) => {
                let s = t.unescape().ok()?.into_owned();
                stack.last_mut()?.kids.push(N::Text(s));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return None;
    }
    stack.pop()
}

// --------------------------------------------------------------- layout

#[derive(Default)]
pub(super) struct Bx {
    /// Outer (margin-box) width.
    pub(super) w: f32,
    /// Extent above / below the baseline.
    pub(super) h: f32,
    pub(super) d: f32,
    pub(super) items: Vec<Item>,
    /// Creates a line box in its container (text or an atomic inline).
    pub(super) lines: bool,
    /// Depends on the containing block width (`width: 100%`).
    pub(super) pct: bool,
}

impl Bx {
    pub(super) fn append(&mut self, mut b: Bx) {
        for it in &mut b.items {
            it.shift(self.w, 0.);
        }
        self.items.append(&mut b.items);
        self.w += b.w;
        self.h = self.h.max(b.h);
        self.d = self.d.max(b.d);
        self.lines |= b.lines;
        self.pct |= b.pct;
    }
}

#[derive(Clone)]
pub(super) struct Ctx {
    pub(super) fs: f32,
    pub(super) family: &'static str,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) color: Hsla,
    /// Inherited text-align: 0 left, .5 center, 1 right.
    pub(super) align: f32,
    /// Containing block width, once known.
    pub(super) cb: Option<f32>,
}

/// (classes, family, bold, italic) in katex.css order.
#[allow(clippy::type_complexity)]
pub(super) const FONT_RULES: &[(&[&str], Option<&str>, Option<bool>, Option<bool>)] = &[
    (&["textbf"], None, Some(true), None),
    (&["textit"], None, None, Some(true)),
    (&["textrm"], Some("KaTeX_Main"), None, None),
    (&["textsf"], Some("KaTeX_SansSerif"), None, None),
    (&["texttt"], Some("KaTeX_Typewriter"), None, None),
    (&["mathnormal"], Some("KaTeX_Math"), None, Some(true)),
    (&["mathit"], Some("KaTeX_Main"), None, Some(true)),
    (&["mathrm"], None, None, Some(false)),
    (&["mathbf"], Some("KaTeX_Main"), Some(true), None),
    (&["boldsymbol"], Some("KaTeX_Math"), Some(true), Some(true)),
    (
        &["amsrm", "mathbb", "textbb"],
        Some("KaTeX_AMS"),
        None,
        None,
    ),
    (&["mathcal"], Some("KaTeX_Caligraphic"), None, None),
    (&["mathfrak", "textfrak"], Some("KaTeX_Fraktur"), None, None),
    (
        &["mathboldfrak", "textboldfrak"],
        Some("KaTeX_Fraktur"),
        Some(true),
        None,
    ),
    (&["mathtt"], Some("KaTeX_Typewriter"), None, None),
    (&["mathscr", "textscr"], Some("KaTeX_Script"), None, None),
    (&["mathsf", "textsf"], Some("KaTeX_SansSerif"), None, None),
    (
        &["mathboldsf", "textboldsf"],
        Some("KaTeX_SansSerif"),
        Some(true),
        None,
    ),
    (
        &["mathsfit", "mathitsf", "textitsf"],
        Some("KaTeX_SansSerif"),
        None,
        Some(true),
    ),
    (&["mainrm"], Some("KaTeX_Main"), None, Some(false)),
];

pub(super) const INLINE_BLOCK: &[&str] = &[
    "base",
    "strut",
    "mspace",
    "nulldelimiter",
    "frac-line",
    "rule",
    "overline-line",
    "underline-line",
    "hline",
    "hdashline",
    "fix",
    "vertical-separator",
    "arraycolsep",
    "cd-vert-arrow",
    "overlay",
    "stretchy",
    "vbox",
    "hbox",
    "thinbox",
];

pub(super) const FULL_WIDTH: &[&str] = &[
    "frac-line",
    "overline-line",
    "underline-line",
    "hline",
    "hdashline",
    "stretchy",
    "hide-tail",
    "hbox",
];

pub(super) const ABS: &[&str] = &[
    "halfarrow-left",
    "halfarrow-right",
    "brace-left",
    "brace-center",
    "brace-right",
];

pub(super) fn len(v: &str, fs: f32, cb: Option<f32>) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("em") {
        n.parse::<f32>().ok().map(|n| n * fs)
    } else if let Some(n) = v.strip_suffix("px") {
        n.parse().ok()
    } else if let Some(n) = v.strip_suffix('%') {
        Some(n.parse::<f32>().ok()? / 100. * cb?)
    } else {
        v.parse().ok()
    }
}

/// Expand a 1–4 value box shorthand into [top, right, bottom, left].
pub(super) fn sides(v: &str) -> [&str; 4] {
    let p: Vec<&str> = v.split_whitespace().collect();
    match p.len() {
        1 => [p[0]; 4],
        2 => [p[0], p[1], p[0], p[1]],
        3 => [p[0], p[1], p[2], p[1]],
        4 => [p[0], p[1], p[2], p[3]],
        _ => ["0"; 4],
    }
}

/// Chrome rounds border widths down to whole device pixels (min 1).
pub(super) fn snap(w: f32) -> f32 {
    if w <= 0. {
        0.
    } else {
        (w * 2.).floor().max(1.) / 2.
    }
}

pub(super) fn css_color(v: &str) -> Option<Hsla> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        let n = u32::from_str_radix(h, 16).ok()?;
        let rgb = match h.len() {
            3 => ((n >> 8 & 0xf) * 0x11) << 16 | ((n >> 4 & 0xf) * 0x11) << 8 | ((n & 0xf) * 0x11),
            6 => n,
            _ => return None,
        };
        return Some(rgb_u32(rgb));
    }
    let rgb = match v.to_ascii_lowercase().as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "blue" => 0x0000ff,
        "yellow" => 0xffff00,
        "cyan" | "aqua" => 0x00ffff,
        "magenta" | "fuchsia" => 0xff00ff,
        "gray" | "grey" => 0x808080,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "brown" => 0xa52a2a,
        "pink" => 0xffc0cb,
        "lime" => 0x00ff00,
        "navy" => 0x000080,
        "teal" => 0x008080,
        "olive" => 0x808000,
        "maroon" => 0x800000,
        "silver" => 0xc0c0c0,
        "gold" => 0xffd700,
        "violet" => 0xee82ee,
        _ => return None,
    };
    Some(rgb_u32(rgb))
}

/// A colour the formula names (`\color{navy}`).
pub(super) fn rgb_u32(n: u32) -> Hsla {
    rgb(n).into()
}

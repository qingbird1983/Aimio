//! LaTeX equations. katex-rs builds KaTeX's HTML for the source, a small
//! emulation of katex.css (0.16) lays that tree out — glyph runs in the
//! bundled KaTeX fonts, rules from borders, and KaTeX's SVG paths — and the
//! result is painted with GPUI. Every equation renders at a fixed 18px with
//! `\displaystyle` prepended.
//!
//! Ported from quiet-md `src/editor/math.rs` (MIT, Copyright (c) 2026 s1dashu),
//! adapted to Aimio's document theme and asset source.

mod dom;
mod engine;
mod engine_paint;

use gpui_kit::gpui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{LazyLock, Mutex};

use dom::parse;
use engine::Engine;

const SIZES: [f32; 11] = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.2, 1.44, 1.728, 2.074, 2.488];

/// Asset path prefix for the SVG pieces generated during layout.
const SVG_PREFIX: &str = "katex-svg/";

/// Register the KaTeX fonts (MIT, bundled under assets/fonts/katex).
pub fn load_fonts(cx: &App) {
    let fonts: Vec<_> = crate::boot::katex_fonts()
        .iter()
        .map(|(_, bytes)| std::borrow::Cow::Borrowed(*bytes))
        .collect();
    if fonts.is_empty() {
        return;
    }
    let _ = cx.text_system().add_fonts(fonts);
}

const MAX_SVG_CACHE: usize = 2000;

static SVGS: LazyLock<Mutex<HashMap<String, Vec<u8>>>> = LazyLock::new(Default::default);

pub fn svg_asset(path: &str) -> Option<Vec<u8>> {
    SVGS.lock().ok()?.get(path).cloned()
}

pub(super) fn register_svg(markup: String) -> SharedString {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    markup.hash(&mut h);
    let key = format!("{SVG_PREFIX}{:016x}.svg", h.finish());
    if let Ok(mut m) = SVGS.lock() {
        if m.len() >= MAX_SVG_CACHE && !m.contains_key(&key) {
            m.clear();
        }
        m.entry(key.clone()).or_insert_with(|| markup.into_bytes());
    }
    key.into()
}

#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
pub(super) enum Item {
    Text {
        x: f32,
        y: f32,
        line: ShapedLine,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Hsla,
    },
    Svg {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        path: SharedString,
        color: Hsla,
    },
}

impl Item {
    pub(super) fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Item::Text { x, y, .. } | Item::Rect { x, y, .. } | Item::Svg { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
        }
    }
}

/// A laid-out equation. Coordinates are px with the origin at the left end
/// of the first line's baseline.
pub struct Math {
    pub width: f32,
    pub ascent: f32,
    pub depth: f32,
    pub(super) items: Vec<Item>,
    /// `\tag{..}` of a display equation, right-aligned in the row.
    #[allow(dead_code)]
    pub tag: Option<Box<Math>>,
}

impl Math {
    pub fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        for it in &self.items {
            match it {
                Item::Text { x, y, line } => {
                    let lh = line.ascent + line.descent;
                    let _ = line.paint(
                        point(origin.x + px(*x), origin.y + px(*y) - line.ascent),
                        lh,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                Item::Rect { x, y, w, h, color } => {
                    // a rule (a fraction's bar, 0.04em: under a pixel) lies on whole device pixels, at least one:
                    // a quad fills only the pixels whose centres it covers, so a thinner one or one between two
                    // rows vanished, by where the equation sat (`\frac{N}{2}` with no bar, `\frac{n}{2}` with one)
                    let s = window.scale_factor();
                    let (x0, x1) = on_pixels(f32::from(origin.x) + x, *w, s);
                    let (y0, y1) = on_pixels(f32::from(origin.y) + y, *h, s);
                    window.paint_quad(fill(
                        Bounds::new(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0))),
                        *color,
                    ));
                }
                Item::Svg {
                    x,
                    y,
                    w,
                    h,
                    path,
                    color,
                } => {
                    let b = Bounds::new(
                        point(origin.x + px(*x), origin.y + px(*y)),
                        size(px(*w), px(*h)),
                    );
                    let _ = window.paint_svg(
                        b,
                        path.clone(),
                        None,
                        TransformationMatrix::unit(),
                        *color,
                        cx,
                    );
                }
            }
        }
    }
}

/// `[at, at + len)` in px moved onto device pixels (`scale` of them to a px): its edges rounded to
/// the nearest, at least one pixel long, as browsers lay borders.
pub(super) fn on_pixels(at: f32, len: f32, scale: f32) -> (f32, f32) {
    let a = (at * scale).round();
    let b = ((at + len) * scale).round().max(a + 1.);
    (a / scale, b / scale)
}

type Key = (String, bool, u32, u32, u32);

thread_local! {
    static CTX: katex::KatexContext = katex::KatexContext::default();
    static CACHE: RefCell<HashMap<Key, Option<Rc<Math>>>> = RefCell::new(HashMap::new());
}

/// Lay out `src` at `font_px`; `None` when KaTeX rejects it (无效公式).
/// Equation numbers count up from `eqno + 1` (`counter-reset: katexEqnNo eqno`).
pub fn layout(
    src: &str,
    display: bool,
    font_px: f32,
    color: Hsla,
    eqno: u32,
    window: &Window,
) -> Option<Rc<Math>> {
    let key = (
        src.to_string(),
        display,
        font_px.to_bits(),
        u32::from(Rgba::from(color)),
        eqno,
    );
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return hit;
    }
    let math = render_html(src, display).and_then(|html| {
        let root = parse(&html)?;
        let mut eng = Engine {
            ts: window.text_system(),
            eqno,
        };
        Some(Rc::new(eng.root(&root, display, font_px, color)))
    });
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 2000 {
            c.clear();
        }
        c.insert(key, math.clone());
    });
    math
}

fn render_html(src: &str, display: bool) -> Option<String> {
    let settings = katex::types::Settings {
        display_mode: display,
        output: katex::types::OutputFormat::Html,
        throw_on_error: true,
        ..Default::default()
    };
    let expr = format!("\\displaystyle {}", src.trim());
    CTX.with(|ctx| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            katex::core::render_to_string(ctx, &expr, &settings)
        }))
        .ok()?
        .ok()
    })
}

/// 行内公式：把公式基线对到正文基线，行高保持正文行高（不把行撑开）。
pub fn inline_view(math: Rc<Math>, line_height: f32, baseline: f32) -> impl IntoElement {
    let width = px(math.width);
    let height = px(line_height);
    let dy = baseline;
    div().w(width).h(height).flex_none().child(
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                math.paint(point(bounds.origin.x, bounds.origin.y + px(dy)), window, cx);
            },
        )
        .w(width)
        .h(height),
    )
}

pub fn view(math: Rc<Math>) -> impl IntoElement {
    let width = px(math.width);
    let height = px(math.ascent + math.depth);
    div().w(width).h(height).flex_none().child(
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| math.paint(bounds.origin, window, cx),
        )
        .w(width)
        .h(height),
    )
}

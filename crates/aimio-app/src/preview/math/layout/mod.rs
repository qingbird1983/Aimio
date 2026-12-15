//! 公式盒子布局：把 [`crate::preview::math::tex`] 解析出的树排成一块（宽、基线上方高、
//! 基线下方深与要画的项）。
//!
//! Adapted from plinth-typeset/src/math.rs (Apache-2.0, see licenses/plinth/).
//! 适配：度量改走 cpui `FontSystem`（[`MathMetrics`]），绘制项换成 cpui 友好的
//! [`MathItem`]（文字 / 填充矩形 / 线段），字体族映射到随包 KaTeX 字体栈。

mod accent;
mod scripts;
mod support;
#[cfg(test)]
mod tests;

use cpui::{Color, FontKind, FontSystem, Metrics, Rect};

use super::tex::{Class, Font, Node, parse};
use crate::preview::fonts::{
    MATH_BOLD, MATH_BOLD_ITALIC, MATH_DOUBLE_STRUCK, MATH_FRAKTUR, MATH_ITALIC, MATH_MAIN,
    MATH_SCRIPT, MATH_TYPEWRITER,
};

/// 括号用放大的字绘制时的最大放大倍数（无量纲，相对于字的自然高度）。
const GLYPH_STRETCH: f32 = 2.2;

/// 公式字号的放大系数（无量纲）：数学字体的字面比界面字体小，放大后小写字母高度与正文接近。
const SCALE: f32 = 1.1;

/// 排好的一块公式：项的坐标以左端、基线为原点（y 向下）。
#[derive(Clone, Debug, Default)]
pub(crate) struct MathBox {
    /// 宽度（逻辑像素）。
    pub(crate) w: f32,
    /// 基线上方多高。
    pub(crate) asc: f32,
    /// 基线下方多深。
    pub(crate) desc: f32,
    /// 要画的项，坐标以左端、基线为原点。
    pub(crate) items: Vec<MathItem>,
}

/// 一段线段（逻辑像素）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
}

impl Line {
    fn moved(self, dx: f32, dy: f32) -> Line {
        Line {
            x0: self.x0 + dx,
            y0: self.y0 + dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }
}

/// 要画的一项；坐标以左端、基线为原点。
#[derive(Clone, Debug)]
pub(crate) enum MathItem {
    Text {
        x: f32,
        baseline: f32,
        text: String,
        font: FontKind,
        size: f32,
        color: Color,
    },
    Fill {
        rect: Rect,
        color: Color,
        radius: f32,
    },
    Strokes {
        strokes: Vec<Line>,
        width: f32,
        color: Color,
    },
}

impl MathItem {
    pub(crate) fn strokes(strokes: Vec<Line>, width: f32, color: Color) -> MathItem {
        MathItem::Strokes {
            strokes,
            width,
            color,
        }
    }

    fn moved(&self, dx: f32, dy: f32) -> MathItem {
        match self {
            MathItem::Text {
                x,
                baseline,
                text,
                font,
                size,
                color,
            } => MathItem::Text {
                x: x + dx,
                baseline: baseline + dy,
                text: text.clone(),
                font: *font,
                size: *size,
                color: *color,
            },
            MathItem::Fill {
                rect,
                color,
                radius,
            } => MathItem::Fill {
                rect: Rect::new(rect.x + dx, rect.y + dy, rect.w, rect.h),
                color: *color,
                radius: *radius,
            },
            MathItem::Strokes {
                strokes,
                width,
                color,
            } => MathItem::Strokes {
                strokes: strokes.iter().map(|line| line.moved(dx, dy)).collect(),
                width: *width,
                color: *color,
            },
        }
    }
}

impl MathBox {
    /// 把 `other` 放到 `(x, y)`（它的基线左端），并撑大自己。
    fn put(&mut self, other: MathBox, x: f32, y: f32) {
        self.asc = self.asc.max(other.asc - y);
        self.desc = self.desc.max(other.desc + y);
        self.w = self.w.max(x + other.w);
        self.items
            .extend(other.items.iter().map(|item| item.moved(x, y)));
    }
}

/// 公式字体度量（封装 cpui `FontSystem`）：宽度与墨迹上下界估算。
#[derive(Clone, Copy)]
pub(super) struct MathMetrics<'a> {
    system: &'a FontSystem,
}

impl<'a> MathMetrics<'a> {
    pub(super) fn new(system: &'a FontSystem) -> Self {
        MathMetrics { system }
    }

    pub(super) fn metrics(&self, kind: FontKind, size: f32) -> Metrics {
        self.system.metrics(cpui::Font::new(kind, size))
    }

    pub(super) fn measure(&self, kind: FontKind, size: f32, text: &str) -> f32 {
        self.system.measure(cpui::Font::new(kind, size), text)
    }

    /// 字符 `c` 在基线上下的大致墨迹范围 `(上, 下)`（逻辑像素，均为正）。
    ///
    /// cpui 不暴露字形轮廓 bbox；按字符类别从字体整体度量估算，供分式/根号/上下标定位与
    /// 括号高度使用（验收时以截图目测校准）。
    pub(super) fn ink(&self, kind: FontKind, size: f32, c: char) -> (f32, f32) {
        if c.is_whitespace() {
            return (0.0, 0.0);
        }
        let m = self.metrics(kind, size);
        let desc = |factor: f32| (m.descent * factor).min(size * 0.32).max(0.0);
        match c {
            'a'..='z' => {
                let bottom = matches!(c, 'g' | 'j' | 'p' | 'q' | 'y') as u8 as f32 * desc(0.9);
                (m.x_height, bottom)
            }
            'A'..='Z' | '0'..='9' => (m.cap_height, 0.0),
            '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/' | '\\' | '⟨' | '⟩' | '⌊' | '⌋' | '⌈'
            | '⌉' | '‖' | '∫' | '∮' | '√' => (m.ascent * 0.92, desc(1.2)),
            '∑' | '∏' | '∐' | '⋃' | '⋂' | '⋁' | '⋀' => (m.ascent * 0.85, desc(1.0)),
            '−' | '+' | '=' | '∞' | '→' | '←' | '⇒' | '≤' | '≥' | '≠' | '±' | '×' | '÷' | '⋅'
            | '∈' | '⊂' | '⊆' | '∼' | '≈' | '≡' => (m.cap_height, 0.0),
            ',' | '.' | ';' | ':' | '_' => (m.x_height.min(m.cap_height * 0.4), desc(0.8)),
            _ => {
                if c.is_uppercase() {
                    (m.cap_height, 0.0)
                } else if c.is_lowercase() {
                    (m.x_height, desc(0.4))
                } else {
                    (m.cap_height * 0.9, desc(0.4))
                }
            }
        }
    }
}

/// 公式里的大小层级（TeX 的 display、text、script、scriptscript）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    Display,
    Text,
    Script,
    Tiny,
}

impl Level {
    fn scale(self) -> f32 {
        match self {
            Level::Display | Level::Text => 1.0,
            Level::Script => 0.7,
            Level::Tiny => 0.5,
        }
    }

    /// 上下标用的层级。
    fn script(self) -> Level {
        match self {
            Level::Display | Level::Text => Level::Script,
            _ => Level::Tiny,
        }
    }

    /// 分子、分母用的层级。
    fn frac(self) -> Level {
        match self {
            Level::Display => Level::Text,
            Level::Text => Level::Script,
            _ => Level::Tiny,
        }
    }
}

/// 排一个节点时继承的条件：大小层级和文字颜色。
#[derive(Clone, Copy)]
pub(super) struct Env {
    pub(super) level: Level,
    pub(super) color: Color,
}

/// 排好的一个节点和它左右两端算作什么类别（定和旁边留多宽）。
pub(super) struct Laid {
    pub(super) b: MathBox,
    pub(super) class: Class,
}

impl Laid {
    fn new(b: MathBox, class: Class) -> Laid {
        Laid { b, class }
    }
}

/// 解析并排版公式 `tex`：正文字号 `size`，`display` 为真时单独成行（大运算符更大、
/// 上下限放正上下方）；解析/子集失败返回 `None`。
pub(crate) fn layout(
    tex: &str,
    display: bool,
    size: f32,
    color: Color,
    system: &FontSystem,
) -> Option<MathBox> {
    let node = parse(tex).ok()?;
    let level = if display { Level::Display } else { Level::Text };
    let mut m = Math {
        metrics: MathMetrics::new(system),
        size: size * SCALE,
    };
    Some(m.node(&node, Env { level, color }).b)
}

/// `tex` 的字体变体 → 随包 KaTeX 字体栈。
pub(super) fn math_font(font: Font) -> FontKind {
    match font {
        Font::Italic => MATH_ITALIC,
        Font::Roman => MATH_MAIN,
        Font::Bold => MATH_BOLD,
        Font::BoldItalic => MATH_BOLD_ITALIC,
        Font::Mono => MATH_TYPEWRITER,
        Font::DoubleStruck => MATH_DOUBLE_STRUCK,
        Font::Calligraphic => MATH_SCRIPT,
        Font::Fraktur => MATH_FRAKTUR,
        // `\text` 与 `\mathsf` 用系统 UI 字体（含中文）。
        Font::Text | Font::SansSerif => FontKind::Ui,
    }
}

pub(super) struct Math<'a> {
    pub(super) metrics: MathMetrics<'a>,
    /// 正文层级的字号（逻辑像素，已乘 [`SCALE`]）。
    pub(super) size: f32,
}

impl Math<'_> {
    /// 当前层级的字号（逻辑像素）。
    pub(super) fn size(&self, level: Level) -> f32 {
        self.size * level.scale()
    }

    /// 数学轴（分数线、减号）在基线上方多高（逻辑像素）：字号的 0.25 倍。
    pub(super) fn axis(&self, level: Level) -> f32 {
        self.size(level) * 0.25
    }

    /// 分数线、根号的粗细：字号的 0.045 倍，至少 0.8。
    pub(super) fn rule(&self, level: Level) -> f32 {
        (self.size(level) * 0.045).max(0.8)
    }

    /// 排一个节点。
    pub(super) fn node(&mut self, node: &Node, env: Env) -> Laid {
        match node {
            Node::Sym(text, class, font) => Laid::new(self.glyphs(text, *font, env), *class),
            Node::Row(nodes) => Laid::new(self.hlist(nodes, env, false), Class::Ord),
            Node::Frac(num, den, bar, force) => self.frac(num, den, *bar, *force, env),
            Node::Sqrt(index, body) => self.sqrt(index.as_deref(), body, env),
            Node::Scripts(base, sup, sub) => {
                self.scripts(base, sup.as_deref(), sub.as_deref(), env)
            }
            Node::Op(text, big, _) => self.op(text, *big, env),
            Node::Fenced(left, body, right) => {
                let body = self.node(body, env).b;
                let target = self.fence_height(&body, env.level);
                let left = self.delimiter(left, target, env);
                let right = self.delimiter(right, target, env);
                let mut out = MathBox::default();
                let (lw, bw) = (left.w, body.w);
                out.put(left, 0.0, 0.0);
                out.put(body, lw, 0.0);
                out.put(right, lw + bw, 0.0);
                Laid::new(out, Class::Ord)
            }
            Node::Big(delim, level, class) => {
                let target = self.size(env.level) * [1.2, 1.8, 2.4, 3.0][*level as usize - 1];
                Laid::new(self.delimiter(delim, target, env), *class)
            }
            Node::Accent(accent, body) => self.accent(*accent, body, env),
            Node::Stack(base, over, under) => {
                let base = self.node(base, env).b;
                let s = self.size(env.level);
                Laid::new(
                    self.limits(base, over.as_deref(), under.as_deref(), s * 0.1, env),
                    Class::Ord,
                )
            }
            Node::ExtensibleArrow(arrow, over, under) => {
                self.extensible_arrow(*arrow, over, under.as_deref(), env)
            }
            Node::Space(n) => {
                // `\!` 记成 0：往回退一点。
                let mu = if *n == 0 { -3.0 } else { f32::from(*n) };
                let b = MathBox {
                    w: self.size(env.level) * mu / 18.0,
                    ..MathBox::default()
                };
                Laid::new(b, Class::Ord)
            }
            Node::Grid(grid) => Laid::new(self.grid(grid, env), Class::Ord),
            Node::Style(display, body) => {
                let level = match (display, env.level) {
                    (true, _) => Level::Display,
                    (false, Level::Display) => Level::Text,
                    (false, level) => level,
                };
                self.node(body, Env { level, ..env })
            }
            Node::Color(name, body) => {
                let color = support::named_color(name).unwrap_or(env.color);
                self.node(body, Env { color, ..env })
            }
            Node::Class(class, body) => Laid::new(self.node(body, env).b, *class),
            Node::Boxed(body) => {
                let b = self.node(body, env).b;
                let s = self.size(env.level);
                let (pad, t) = (s * 0.25, self.rule(env.level));
                let (w, top, bottom) = (b.w + pad * 2.0, -(b.asc + pad), b.desc + pad);
                let mut out = MathBox::default();
                out.put(b, pad, 0.0);
                out.items.push(MathItem::strokes(
                    support::polyline(&[
                        (0.0, top),
                        (w, top),
                        (w, bottom),
                        (0.0, bottom),
                        (0.0, top),
                    ]),
                    t,
                    env.color,
                ));
                out.asc = -top + t;
                out.desc = bottom + t;
                Laid::new(out, Class::Ord)
            }
            Node::Phantom(body) => {
                let mut b = self.node(body, env).b;
                b.items.clear();
                Laid::new(b, Class::Ord)
            }
            Node::Error(text) => Laid::new(self.glyphs(text, Font::Text, env), Class::Ord),
        }
    }

    /// 一串字：量宽度和墨迹的高低，成一项文字。
    pub(super) fn glyphs(&mut self, text: &str, font: Font, env: Env) -> MathBox {
        let size = self.size(env.level);
        let kind = math_font(font);
        let w = self.metrics.measure(kind, size, text);
        let (mut asc, mut desc) = (0f32, 0f32);
        for c in text.chars() {
            let (top, bottom) = self.metrics.ink(kind, size, c);
            asc = asc.max(top);
            desc = desc.max(bottom);
        }
        let item = MathItem::Text {
            x: 0.0,
            baseline: 0.0,
            text: text.to_owned(),
            font: kind,
            size,
            color: env.color,
        };
        MathBox {
            w,
            asc,
            desc,
            items: vec![item],
        }
    }

    /// 横着排一串，按类别留空（TeX 规则：关系两边宽、运算两边中、大运算符旁窄；
    /// 上下标里只留窄的）。
    pub(super) fn hlist(&mut self, nodes: &[Node], env: Env, lead: bool) -> MathBox {
        let mut laid: Vec<Laid> = nodes.iter().map(|n| self.node(n, env)).collect();
        // 前面没有东西、跟在运算或括号后面的「+」「−」是正负号，不是二元运算。
        for i in 0..laid.len() {
            if laid[i].class != Class::Bin {
                continue;
            }
            let prev = if i == 0 {
                (!lead).then_some(Class::Bin)
            } else {
                Some(laid[i - 1].class)
            };
            let next = laid.get(i + 1).map(|l| l.class);
            let unary = prev.is_some_and(|p| {
                matches!(
                    p,
                    Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct
                )
            });
            if unary || next.is_none_or(|n| matches!(n, Class::Rel | Class::Close | Class::Punct)) {
                laid[i].class = Class::Ord;
            }
        }
        let script = matches!(env.level, Level::Script | Level::Tiny);
        let mu = self.size(env.level) / 18.0;
        let mut out = MathBox::default();
        let mut x = 0.0;
        let mut prev = lead.then_some(Class::Ord);
        for item in laid {
            if let Some(p) = prev {
                x += support::spacing(p, item.class, script) * mu;
            }
            prev = Some(item.class);
            let w = item.b.w;
            out.put(item.b, x, 0.0);
            x += w;
        }
        out.w = out.w.max(x);
        out
    }

    /// 排运算符 `text`；`big` 为真时按层级放大（`\sum`、`\int` 这类大运算符）。
    fn op(&mut self, text: &str, big: bool, env: Env) -> Laid {
        if !big {
            return Laid::new(self.glyphs(text, Font::Roman, env), Class::Op);
        }
        let integral = matches!(text, "∫" | "∬" | "∭" | "∮" | "∯");
        let factor = match (env.level == Level::Display, integral) {
            (true, true) => 2.0,
            (true, false) => 1.45,
            (false, true) => 1.2,
            (false, false) => 1.05,
        };
        let s = self.size(env.level);
        let mut b = self.glyphs(text, Font::Roman, env);
        // 换成大字号，墨迹的中间对着数学轴。
        if let Some(MathItem::Text { size, .. }) = b.items.first_mut() {
            *size = s * factor;
        }
        let kind = math_font(Font::Roman);
        let w = self.metrics.measure(kind, s * factor, text);
        let (mut asc, mut desc) = (0f32, 0f32);
        for c in text.chars() {
            let (top, bottom) = self.metrics.ink(kind, s * factor, c);
            asc = asc.max(top);
            desc = desc.max(bottom);
        }
        let dy = (asc - desc) / 2.0 - self.axis(env.level);
        let mut out = MathBox::default();
        out.put(
            MathBox {
                w,
                asc,
                desc,
                items: std::mem::take(&mut b.items),
            },
            0.0,
            dy,
        );
        out.w = w + if integral { s * 0.1 } else { 0.0 };
        Laid::new(out, Class::Op)
    }
}

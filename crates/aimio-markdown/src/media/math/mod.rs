//! 公式引擎（Phase-18 从 app `preview/math` 迁入）：自研/适配 TeX 子集解析 + 盒子布局 + 布局缓存。
//!
//! 解析/排版适配自 plinth（Apache-2.0，见 `tex/`、`layout/` 文件头声明）；字体为随包 KaTeX 字体
//! （SIL OFL 1.1，见 `assets/fonts/katex/OFL.txt`），经 `TextEngine` 的 `FontRole::Math*` 角色选择。
//! 零 UI/零 cpui：颜色/矩形用 `scene` 自有类型，度量走 `TextEngine`。

mod layout;
mod tex;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::ports::TextEngine;
use crate::scene::{Color, FontRole, FontSpec, Point, Rect, VectorAsset, VectorItem};

pub use layout::{Line, MathBox, MathItem};

/// 公式盒 → 通用 `VectorAsset`（坐标换算到资产左上；基线为 `baseline`）。
pub fn to_vector_asset(math: &MathBox) -> VectorAsset {
    let dy = math.asc;
    let mut ops = Vec::with_capacity(math.items.len());
    for item in &math.items {
        match item {
            MathItem::Text {
                x,
                baseline,
                text,
                font,
                size,
                color,
            } => ops.push(VectorItem::Text {
                x: *x,
                baseline: baseline + dy,
                text: text.clone(),
                font: FontSpec::new(*font, *size),
                color: *color,
            }),
            MathItem::Fill {
                rect,
                color,
                radius,
            } => ops.push(VectorItem::Fill {
                rect: Rect::new(rect.x, rect.y + dy, rect.width, rect.height),
                radius: *radius,
                color: *color,
            }),
            MathItem::Strokes {
                strokes,
                width,
                color,
            } => ops.push(VectorItem::Lines {
                lines: strokes
                    .iter()
                    .map(|line| {
                        (
                            Point::new(line.x0, line.y0 + dy),
                            Point::new(line.x1, line.y1 + dy),
                        )
                    })
                    .collect(),
                width: *width,
                color: *color,
            }),
        }
    }
    VectorAsset {
        width: math.w,
        height: math.asc + math.desc,
        baseline: math.asc,
        ops,
    }
}

/// 公式布局缓存上限（条）。
const CACHE_LIMIT: usize = 128;

type CacheKey = (u64, bool, u32, [u32; 4]);

/// 解析并排版公式（`display` 为块级单行；失败返回 `None`，调用方回退源码）。
pub fn layout(
    source: &str,
    display: bool,
    size: f32,
    color: Color,
    engine: &dyn TextEngine,
) -> Option<MathBox> {
    layout::layout(source, display, size, color, engine)
}

/// 公式字体角色（供绘制适配器把 `MathItem::Text.font` 映射到 KaTeX 字体栈）。
pub fn math_font_role(font: MathFont) -> FontRole {
    match font {
        MathFont::Italic => FontRole::MathItalic,
        MathFont::Roman => FontRole::MathMain,
        MathFont::Bold => FontRole::MathBold,
        MathFont::BoldItalic => FontRole::MathBoldItalic,
        MathFont::Mono => FontRole::MathTypewriter,
        MathFont::DoubleStruck => FontRole::MathDoubleStruck,
        MathFont::Calligraphic => FontRole::MathScript,
        MathFont::Fraktur => FontRole::MathFraktur,
        MathFont::Text | MathFont::SansSerif => FontRole::Body,
    }
}

/// 公式字体变体（与 `tex::Font` 同义，公开给绘制/测试方）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MathFont {
    Italic,
    Roman,
    Bold,
    BoldItalic,
    Mono,
    Text,
    DoubleStruck,
    Calligraphic,
    Fraktur,
    SansSerif,
}

/// 公式布局缓存（按源码 + 显示模式 + 字号 + 颜色；失败结果 `None` 也缓存）。
#[derive(Default)]
pub struct MathCache {
    entries: Vec<(CacheKey, Option<Rc<MathBox>>)>,
}

impl MathCache {
    fn key(source: &str, display: bool, size: f32, color: Color) -> CacheKey {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        (
            hasher.finish(),
            display,
            size.to_bits(),
            [
                color.r.to_bits(),
                color.g.to_bits(),
                color.b.to_bits(),
                color.a.to_bits(),
            ],
        )
    }

    /// 取布局结果：命中时把条目挪到队尾（LRU），返回 `None` 表示未缓存。
    fn lookup(&mut self, key: &CacheKey) -> Option<Option<Rc<MathBox>>> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index);
        let value = entry.1.clone();
        self.entries.push(entry);
        Some(value)
    }

    fn store(&mut self, key: CacheKey, value: Option<Rc<MathBox>>) {
        if self.entries.len() >= CACHE_LIMIT {
            self.entries.remove(0);
        }
        self.entries.push((key, value));
    }

    /// 布局（缓存命中直接返回同一 `Rc`；失败返回 `None` 并缓存）。
    pub fn layout(
        &mut self,
        source: &str,
        display: bool,
        size: f32,
        color: Color,
        engine: &dyn TextEngine,
    ) -> Option<Rc<MathBox>> {
        let key = Self::key(source, display, size, color);
        if let Some(hit) = self.lookup(&key) {
            return hit;
        }
        let value = layout::layout(source, display, size, color, engine).map(Rc::new);
        self.store(key, value.clone());
        value
    }

    /// 清空缓存（宽度/缩放 reset 用）。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::FontMetrics;

    struct TestEngine;
    impl TextEngine for TestEngine {
        fn measure(&self, text: &str, font: &crate::scene::FontSpec) -> f32 {
            text.chars()
                .map(|c| {
                    if c == ' ' {
                        0.28 * font.size
                    } else if c.is_ascii() {
                        0.55 * font.size
                    } else {
                        0.9 * font.size
                    }
                })
                .sum()
        }

        fn metrics(&self, font: &crate::scene::FontSpec) -> FontMetrics {
            let size = font.size;
            FontMetrics {
                ascent: size * 0.8,
                descent: size * 0.2,
                line_gap: 0.0,
                x_height: size * 0.5,
                cap_height: size * 0.7,
                cell: size * 0.6,
            }
        }
    }

    fn color() -> Color {
        Color::hex(0x1f2329)
    }

    #[test]
    fn layout_builds_box_with_baseline_and_items() {
        let out = layout("\\frac{a}{b}", true, 18., color(), &TestEngine).expect("frac");
        let single = layout("a", true, 18., color(), &TestEngine).expect("a");
        assert!(out.asc + out.desc > single.asc + single.desc);
        assert!(out.w > 0.0);
        assert!(!out.items.is_empty());
    }

    #[test]
    fn scripts_and_delimiters_are_handled() {
        let plain = layout("x", false, 16., color(), &TestEngine).expect("x");
        let scripts = layout("x_i^2", false, 16., color(), &TestEngine).expect("scripts");
        assert!(scripts.w > plain.w);
        let fenced = layout(
            "\\left( \\frac{a}{b} \\right)",
            true,
            18.,
            color(),
            &TestEngine,
        )
        .expect("fenced");
        let plain_fence = layout("( )", true, 18., color(), &TestEngine).expect("plain fence");
        assert!(fenced.asc + fenced.desc > plain_fence.asc + plain_fence.desc);
    }

    #[test]
    fn unknown_command_and_empty_source_fail() {
        assert!(layout("\\unknowncommand{x}", true, 18., color(), &TestEngine).is_none());
        assert!(layout("   ", true, 18., color(), &TestEngine).is_none());
    }

    #[test]
    fn cache_hits_and_caches_failures() {
        let mut cache = MathCache::default();
        let first = cache
            .layout("x^2", false, 16., color(), &TestEngine)
            .expect("ok");
        let second = cache
            .layout("x^2", false, 16., color(), &TestEngine)
            .expect("ok");
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(cache.len(), 1);
        let failed = cache.layout("\\foo", false, 16., color(), &TestEngine);
        assert!(failed.is_none());
        assert_eq!(cache.len(), 2);
        let failed_again = cache.layout("\\foo", false, 16., color(), &TestEngine);
        assert!(failed_again.is_none());
        assert_eq!(cache.len(), 2, "failure cached");
    }
}

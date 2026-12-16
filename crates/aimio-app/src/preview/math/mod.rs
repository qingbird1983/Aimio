//! 公式环节（Phase-3 W2）：自研 TeX 子集解析 + 盒子布局 → cpui canvas 绘制。
//!
//! - 块级：居中显示；解析/子集失败回退纯源码卡片（`code::render_fallback`）。
//! - 行内：`inline.rs` 自绘行内混排（不撑行高），失败回退原文。
//! - 布局缓存 [`MathCache`]：键 = 源码 + 显示模式 + 字号 + 颜色；挂在 `App` 上经
//!   `CodeCtx.math` 传入渲染链。
//! - 解析/排版适配自 plinth（Apache-2.0，见 `tex/`、`layout/` 文件头声明）；字体为随包
//!   KaTeX 字体（SIL OFL 1.1，见 `assets/fonts/katex/OFL.txt`）。

pub(crate) mod inline;
mod layout;
mod paint;
mod tex;

use std::rc::Rc;

use aimio_md::{Node, NodeKind};
use cpui::{Color, FontSystem};

use crate::preview::code;
use crate::preview::document_theme::ReadingStyle;

pub(crate) use layout::MathBox;

/// 公式布局缓存上限（条）。
const CACHE_LIMIT: usize = 128;

type CacheKey = (String, bool, u32, [u32; 4]);

/// 公式布局缓存（按源码 + 显示模式 + 字号 + 颜色；失败结果 `None` 也缓存）。
#[derive(Default)]
pub(crate) struct MathCache {
    entries: Vec<(CacheKey, Option<Rc<MathBox>>)>,
}

impl MathCache {
    fn key(source: &str, display: bool, size: f32, color: Color) -> CacheKey {
        (
            source.to_owned(),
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
    pub(crate) fn layout(
        &mut self,
        source: &str,
        display: bool,
        size: f32,
        color: Color,
        system: &FontSystem,
    ) -> Option<Rc<MathBox>> {
        let key = Self::key(source, display, size, color);
        if let Some(hit) = self.lookup(&key) {
            return hit;
        }
        let value = layout::layout(source, display, size, color, system).map(Rc::new);
        self.store(key, value.clone());
        value
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

/// 段落/标题子树是否含行内公式（含公式时走自绘行内排版器）。
pub(crate) fn has_inline_math(node: &Node) -> bool {
    node.children()
        .iter()
        .any(|child| matches!(child.kind(), NodeKind::InlineMath { .. }) || has_inline_math(child))
}

/// 块级公式：居中绘制；失败回退纯源码卡片。
pub(crate) fn render_block(
    ui: &mut cpui::Ui<'_>,
    value: &str,
    colors: &ReadingStyle,
    cache: &mut MathCache,
) {
    let spec = colors.typo.math;
    let Some(math) = cache.layout(
        value,
        true,
        spec.display_size,
        colors.text,
        ui.font_system(),
    ) else {
        code::render_fallback(ui, value, colors);
        return;
    };
    let width = math.w.ceil().max(1.0);
    let height = math.asc + math.desc + spec.pad_y * 2.0;
    let baseline = spec.pad_y + math.asc;
    let system = ui.font_system().clone();
    ui.column().w_fill().items_center().children(|ui| {
        let canvas = ui.canvas(width, height);
        let canvas = if colors.still {
            canvas.pointer_events_none()
        } else {
            canvas
        };
        canvas
            .aria_label(format!("formula: {value}"))
            .paint(move |p| {
                paint::draw(p, &math, 0.0, baseline, &system);
            });
    });
}

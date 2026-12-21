//! Mermaid 环节（Phase-3 W3）：自研 flowchart / sequenceDiagram / pie 子集。
//!
//! 解析适配 plinth-markdown（Apache-2.0，文件头声明保留）；布局参考 plinth-typeset
//! `diagram` 思路自研；直接画在 cpui `canvas`（文字/矩形/多边形/线段）。
//! 布局结果按「源码 + 亮暗 + 可用宽度 + 页面底色」缓存（LRU 64，失败也缓存）；
//! 失败显示本地化错误原因 + 源码卡片。

mod class;
mod er;
mod flow;
mod graph;
mod layout;
mod paint;
mod parse;
mod pie;
mod sequence;
mod state;
#[cfg(test)]
mod tests;

use aimio_i18n::t;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use cpui::{Color, Ui};

use crate::preview::code;
use crate::preview::document_theme::ReadingStyle;
use parse::MermaidError;

/// 图表布局缓存上限（条）。
const CACHE_LIMIT: usize = 64;

type CacheKey = (u64, bool, u32, [u32; 4], u32);

struct Entry {
    key: CacheKey,
    result: Result<Rc<layout::DiagramLayout>, MermaidError>,
}

pub(crate) use layout::DiagramLayout;

/// Mermaid 布局缓存（挂在 `App` 上经 `CodeCtx.mermaid` 传递）。
#[derive(Default)]
pub(crate) struct MermaidCache {
    entries: Vec<Entry>,
}

impl MermaidCache {
    fn key(source: &str, dark: bool, width: f32, background: Color, font_size: f32) -> CacheKey {
        // 源码进 u64 哈希键（同 HtmlCache 口径）：String 键每帧 lookup 都整段拷贝
        // 一次，64KB 图源即每帧 64KB 分配（审计 16 备忘）。
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        (
            hasher.finish(),
            dark,
            width.ceil().clamp(0.0, 1_000_000.0) as u32,
            [
                background.r.to_bits(),
                background.g.to_bits(),
                background.b.to_bits(),
                background.a.to_bits(),
            ],
            font_size.to_bits(),
        )
    }

    fn lookup(
        &mut self,
        key: &CacheKey,
    ) -> Option<Result<Rc<layout::DiagramLayout>, MermaidError>> {
        let index = self.entries.iter().position(|entry| &entry.key == key)?;
        let entry = self.entries.remove(index);
        let result = entry.result.clone();
        self.entries.push(entry);
        Some(result)
    }

    pub(crate) fn layout(
        &mut self,
        source: &str,
        colors: &ReadingStyle,
        available: f32,
        background: Color,
        system: &cpui::FontSystem,
    ) -> Result<Rc<layout::DiagramLayout>, MermaidError> {
        let key = Self::key(
            source,
            colors.is_dark,
            available,
            background,
            colors.typo.diagram.font_size,
        );
        if let Some(hit) = self.lookup(&key) {
            return hit;
        }
        let result = parse::parse(source).map(|diagram| {
            Rc::new(layout::layout(
                &diagram, colors, available, background, system,
            ))
        });
        if self.entries.len() >= CACHE_LIMIT {
            self.entries.remove(0);
        }
        self.entries.push(Entry {
            key,
            result: result.clone(),
        });
        result
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// 编辑页预览用：取图表布局（失败返回 `None`，错误缓存仍生效）。
#[allow(dead_code)]
pub(crate) fn layout_preview(
    cache: &mut MermaidCache,
    source: &str,
    colors: &ReadingStyle,
    available: f32,
    background: Color,
    system: &cpui::FontSystem,
) -> Option<Rc<DiagramLayout>> {
    cache
        .layout(source, colors, available, background, system)
        .ok()
}

/// 编辑页预览用：把布局画到外部画布的 `(origin_x, origin_y)` 原点。
pub(crate) fn draw_layout_at(
    painter: &mut cpui::Painter<'_>,
    layout: &DiagramLayout,
    origin_x: f32,
    origin_y: f32,
    system: &cpui::FontSystem,
) {
    paint::draw_at(painter, layout, origin_x, origin_y, system);
}

/// 渲染 `mermaid` 代码块：成功为居中 canvas，失败为错误提示 + 源码回退。
pub(crate) fn render_block(
    ui: &mut Ui<'_>,
    source: &str,
    colors: &ReadingStyle,
    cache: &mut MermaidCache,
) {
    let available = ui.available_width().max(1.0);
    let background = ui.theme().background;
    let system = ui.font_system().clone();
    match cache.layout(source, colors, available, background, &system) {
        Ok(layout) => {
            let (width, height) = layout.canvas_size();
            // aria 文案截断（审计 16 备忘）：辅助文案不需要整段源码每帧拷贝。
            let label = format!(
                "mermaid: {}",
                crate::preview::md_inline::quoted_head(source)
            );
            let pad = 18. * colors.typo.body.size / 16.;
            ui.column()
                .w_fill()
                .items_center()
                .pt(pad)
                .pb(pad)
                .children(|ui| {
                    let canvas = ui.canvas(width, height);
                    let canvas = if colors.still {
                        canvas.pointer_events_none()
                    } else {
                        canvas
                    };
                    canvas
                        .aria_label(label)
                        .paint(move |p| paint::draw(p, &layout, &system));
                });
        }
        Err(error) => {
            let message = error_message(&error);
            ui.column()
                .w_fill()
                .gap(6. * colors.typo.body.size / 16.)
                .children(|ui| {
                    ui.text(format!("⚠ {message}")).text_color(colors.caption);
                    code::render_fallback(ui, source, colors);
                });
        }
    }
}

pub(crate) fn error_message(error: &MermaidError) -> String {
    match error {
        MermaidError::Empty => {
            t!("preview-mermaid-parse-failed", reason = "empty source").to_string()
        }
        MermaidError::TooLong => {
            t!("preview-mermaid-parse-failed", reason = "source too long").to_string()
        }
        MermaidError::UnsupportedDiagram(kind) => {
            t!("preview-mermaid-unsupported-diagram", kind = kind).to_string()
        }
        MermaidError::ParseFailed(reason) => {
            t!("preview-mermaid-parse-failed", reason = reason).to_string()
        }
        MermaidError::TooManyEdges => t!("preview-mermaid-too-many-edges").to_string(),
        MermaidError::TooManyNodes => {
            t!("preview-mermaid-parse-failed", reason = "too many nodes").to_string()
        }
    }
}

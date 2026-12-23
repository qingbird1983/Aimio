//! 图表引擎（Phase-18）：Mermaid 解析 + 布局 + 布局缓存（零 UI/零 cpui）。
//!
//! 解析/布局适配自 plinth（Apache-2.0 旧快照，见文件头声明），保留原文件头与
//! `licenses/plinth/` 声明；坐标/颜色为自有类型，文本度量走 `TextEngine`。

pub mod parse;

mod class;
mod er;
mod flow;
mod graph;
mod layout;
mod pie;
mod sequence;
mod state;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::ports::{Localizer, TextEngine};
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

pub use layout::{DiagramLayout, DrawItem, TextBlock, layout as layout_parsed};

/// 图表布局缓存上限（条）。
const CACHE_LIMIT: usize = 64;

/// 布局坐标矩形（核心自有；与 `scene::Rect` 同数据，字段名沿用布局代码 `w/h`）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

pub use parse::MermaidError;

use crate::scene::{FontRole, FontSpec, Point, Rect as SceneRect, VectorAsset, VectorItem};

/// 图表布局 → 通用 `VectorAsset`（按布局 `scale` 缩放全部坐标/线宽/字号到画布尺寸）。
pub fn to_vector_asset(layout: &DiagramLayout, engine: &dyn TextEngine) -> VectorAsset {
    let s = layout.scale;
    let (width, height) = layout.canvas_size();
    let mut ops = Vec::with_capacity(layout.items.len());
    for item in &layout.items {
        match item {
            DrawItem::Fill {
                rect,
                radius,
                color,
            } => ops.push(VectorItem::Fill {
                rect: SceneRect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s),
                radius: radius * s,
                color: *color,
            }),
            DrawItem::Outline {
                rect,
                radius,
                width,
                color,
            } => ops.push(VectorItem::Outline {
                rect: SceneRect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s),
                radius: radius * s,
                width: (width * s).max(0.5),
                color: *color,
            }),
            DrawItem::Polygon { points, color } => ops.push(VectorItem::Polygon {
                points: points
                    .iter()
                    .map(|point| Point::new(point.0 * s, point.1 * s))
                    .collect(),
                color: *color,
            }),
            DrawItem::Lines {
                lines,
                width,
                color,
            } => ops.push(VectorItem::Lines {
                lines: lines
                    .iter()
                    .map(|&(a, b)| (Point::new(a.0 * s, a.1 * s), Point::new(b.0 * s, b.1 * s)))
                    .collect(),
                width: (width * s).max(0.5),
                color: *color,
            }),
            DrawItem::Polyline {
                points,
                radius,
                width,
                color,
                dash,
            } => ops.push(VectorItem::Polyline {
                points: points
                    .iter()
                    .map(|point| Point::new(point.0 * s, point.1 * s))
                    .collect(),
                radius: radius * s,
                width: (width * s).max(0.5),
                color: *color,
                dash: dash.map(|(d, g)| (d * s, g * s)),
            }),
            DrawItem::Text {
                x,
                baseline,
                text,
                size,
                color,
                bold,
                background,
            } => {
                let size = (size * s).max(1.0);
                let font = FontSpec {
                    role: FontRole::Body,
                    size,
                    weight: if *bold { 700 } else { 400 },
                    italic: false,
                    monospace: false,
                    tabular_nums: false,
                };
                let left = x * s;
                let baseline = baseline * s;
                if let Some(bg) = background {
                    let metrics = engine.metrics(&font);
                    let text_width = engine.measure(text, &font);
                    let pad_x = 4.0 * s;
                    let top = baseline - metrics.ascent;
                    ops.push(VectorItem::Fill {
                        rect: SceneRect::new(
                            left - pad_x,
                            top - 1.0 * s,
                            text_width + pad_x * 2.0,
                            metrics.ascent + metrics.descent + 2.0 * s,
                        ),
                        radius: 3.0 * s,
                        color: *bg,
                    });
                }
                ops.push(VectorItem::Text {
                    x: left,
                    baseline,
                    text: text.clone(),
                    font,
                    color: *color,
                });
            }
        }
    }
    VectorAsset {
        width,
        height,
        baseline: 0.0,
        ops,
    }
}

type CacheKey = (u64, bool, u32, [u32; 4], u32);

struct Entry {
    key: CacheKey,
    result: Result<Rc<DiagramLayout>, MermaidError>,
}

/// Mermaid 布局缓存（键 = 源码 + 亮暗 + 可用宽度 + 背景色 + 字号；失败也缓存）。
#[derive(Default)]
pub struct DiagramCache {
    entries: Vec<Entry>,
}

impl DiagramCache {
    fn key(source: &str, dark: bool, width: f32, background: Color, font_size: f32) -> CacheKey {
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

    fn lookup(&mut self, key: &CacheKey) -> Option<Result<Rc<DiagramLayout>, MermaidError>> {
        let index = self.entries.iter().position(|entry| &entry.key == key)?;
        let entry = self.entries.remove(index);
        let result = entry.result.clone();
        self.entries.push(entry);
        Some(result)
    }

    /// 排版（缓存命中返回同一 `Rc`；解析/布局失败也缓存）。
    pub fn layout(
        &mut self,
        source: &str,
        style: &DiagramStyle,
        available: f32,
        background: Color,
        engine: &dyn TextEngine,
    ) -> Result<Rc<DiagramLayout>, MermaidError> {
        let key = Self::key(
            source,
            style.is_dark,
            available,
            background,
            style.typo.diagram.font_size,
        );
        if let Some(hit) = self.lookup(&key) {
            return hit;
        }
        let result = parse::parse(source).map(|diagram| {
            Rc::new(layout::layout(
                &diagram, style, available, background, engine,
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

/// 把解析/布局错误映射为本地化文案（与旧 app `preview-mermaid-*` 文案键兼容）。
pub fn error_message(error: &MermaidError, localizer: &dyn Localizer) -> String {
    match error {
        MermaidError::Empty => localizer.text_with("preview-mermaid-parse-failed", "empty source"),
        MermaidError::TooLong => {
            localizer.text_with("preview-mermaid-parse-failed", "source too long")
        }
        MermaidError::UnsupportedDiagram(kind) => {
            localizer.text_with("preview-mermaid-unsupported-diagram", kind)
        }
        MermaidError::ParseFailed(reason) => {
            localizer.text_with("preview-mermaid-parse-failed", reason)
        }
        MermaidError::TooManyEdges => localizer.text("preview-mermaid-too-many-edges"),
        MermaidError::TooManyNodes => {
            localizer.text_with("preview-mermaid-parse-failed", "too many nodes")
        }
    }
}

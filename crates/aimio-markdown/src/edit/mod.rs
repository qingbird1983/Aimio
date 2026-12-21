//! 编辑显示态排版（Phase-12 M4b）：`RichDoc` 编辑叶投影、叶级几何/绘制项、表格与源码框、
//! 光标/命中/选区几何查询。零 UI/零 cpui；测量/媒体/文案只经端口。
//!
//! 编辑页（`aimio-app::richtext`）只保留交互覆盖层：展示拓扑、排版几何、绘制项均由本模块产出；
//! 阅读/翻译/缩略图继续走 `typeset`/`scene`/`query`。

pub mod boxes;
mod cache;
mod code;
pub mod display;
mod display_walk;
pub mod estimate;
pub mod geometry;
pub mod image;
pub mod inline;
mod inline_query;
mod items;
pub mod layout;
mod markup;
pub mod scene;
mod scene_items;
mod stamp;
mod table;

use std::path::Path;

use crate::document::BlockId;
use crate::ports::{Localizer, MediaProvider, TextEngine};
use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;
use crate::typeset::style::RenderStyle;

pub use crate::typeset::types::MarkVisibility;
pub use boxes::{CalloutBox, QuoteBar, TableBox};
pub use cache::EditLayout;
pub use display::{
    DisplayBlock, DisplayKind, Marker, MarkupPiece, SourceKind, TableCellMeta, callout_meta,
    collect_display, stamp,
};
pub use estimate::HEAVY_DOC_BYTES;
pub use image::{
    ImageCaption, ImageGeometry, ImageLayoutKind, ImageVisual, LayoutImage, image_radius,
    resolve_visual,
};
pub use inline::{
    Line, OBJECT_PAD, StyleSpan, first_span_index, hit_line, line_for_offset, measure_range,
    object_label, spans_in_range,
};
pub use layout::{BlockLayout, CachedLayout, base_layout, base_x, blank_layout};

/// 编辑排版输入环境（端口 + 列几何；零 UI）。
pub struct EditEnv<'a> {
    pub style: &'a RenderStyle,
    pub engine: &'a dyn TextEngine,
    pub media: &'a dyn MediaProvider,
    pub localizer: &'a dyn Localizer,
    /// 正文列左（canvas x 偏移；绘制项坐标以正文列左为 x=0，场景构建时平移）。
    pub col_x: f32,
    /// 正文列宽。
    pub width: f32,
    pub scale_factor: f32,
    pub base_path: Option<&'a Path>,
    /// 源码标记显隐（默认隐藏；仅编辑页设置开关打开时为 `Shown`）。
    pub mark_visibility: MarkVisibility,
}

impl EditEnv<'_> {
    pub(crate) fn typo(&self) -> &Typography {
        &self.style.typo
    }

    pub(crate) fn colors(&self) -> &DocumentColors {
        &self.style.colors
    }
}

pub(crate) fn code_copied(copied_code: Option<(BlockId, u64)>, now_ms: u64, id: BlockId) -> bool {
    copied_code.is_some_and(|(block, until)| block == id && now_ms < until)
}

//! 编辑页几何适配：app 状态（`RichEditorState`）→ 核心 `edit::geometry`（零自算逻辑）。
//! cpui 字体度量闭包在此转译为适配器，交互覆盖层保持原有 cpui 调用形态。

use std::ops::Range;

use aimio_markdown::edit::geometry as core;
use aimio_markdown::scene::FontSpec as CoreFont;
use aimio_markdown::typeset::TextEngineExt;
use aimio_richtext::{BlockId, DocPos};
use cpui::{Font, FontSystem};

use super::RichEditorState;
use super::layout::BlockLayout;

#[allow(unused_imports)]
pub(crate) use aimio_markdown::edit::geometry::task_box;

fn measure_core<'a>(measure: &'a dyn Fn(Font, &str) -> f32) -> impl Fn(CoreFont, &str) -> f32 + 'a {
    move |font: CoreFont, text: &str| measure(crate::md_base::cpui_font(&font), text)
}

fn view(state: &RichEditorState) -> core::EditView<'_> {
    core::EditView {
        blocks: &state.layout.blocks,
        cache: &state.layout.cache,
        ys: &state.layout.ys,
        tables: &state.layout.tables,
        col_x: state.col_x,
    }
}

#[allow(unused_imports)]
pub(crate) fn find_display_block(state: &RichEditorState, pos: &DocPos) -> Option<usize> {
    core::find_display_block(&state.layout.blocks, pos)
}

pub(crate) fn caret_geom_in_block(
    col_x: f32,
    origin_y: f32,
    layout: &BlockLayout,
    block: &aimio_markdown::edit::DisplayBlock,
    offset: usize,
    measure: &dyn Fn(Font, &str) -> f32,
) -> (f32, f32, f32) {
    let measure = measure_core(measure);
    core::caret_geom_in_block(col_x, origin_y, layout, block, offset, &measure)
}

/// 模型偏移所在行的模型字节范围（Home/End 行首行尾；标记不进入模型范围）。
pub(crate) fn line_model_range(
    block: &aimio_markdown::edit::DisplayBlock,
    layout: &BlockLayout,
    offset: usize,
) -> Range<usize> {
    core::line_model_range(block, layout, offset)
}

/// 模型偏移所在整行的展示右缘 x（含行首标记与对齐偏移）。
pub(crate) fn line_width_for_offset(
    block: &aimio_markdown::edit::DisplayBlock,
    layout: &BlockLayout,
    offset: usize,
    measure: &dyn Fn(CoreFont, &str) -> f32,
) -> Option<f32> {
    core::line_width_for_offset(block, layout, offset, measure)
}

/// 某展示行内按 x 命中 → 模型字节偏移。
pub(crate) fn hit_line_in_block(
    block: &aimio_markdown::edit::DisplayBlock,
    layout: &BlockLayout,
    line_index: usize,
    local_x: f32,
    measure: &dyn Fn(CoreFont, &str) -> f32,
) -> usize {
    core::hit_line_in_block(block, layout, line_index, local_x, measure)
}

/// 模型偏移处的展示字体（光标/IME 用）。
pub(crate) fn font_at_model(
    block: &aimio_markdown::edit::DisplayBlock,
    layout: &BlockLayout,
    offset: usize,
    fallback: CoreFont,
) -> CoreFont {
    core::font_at_model(block, layout, offset, fallback)
}

/// 当前光标几何（内容坐标）；布局缓存过期（编辑后同帧）时返回 `None` 等下一帧。
pub(crate) fn caret_geom_state(
    state: &RichEditorState,
    pos: &DocPos,
    measure: &dyn Fn(Font, &str) -> f32,
) -> Option<(f32, f32, f32)> {
    let measure = measure_core(measure);
    core::caret_geom_state(view(state), pos, &measure)
}

/// 命中任务框的任务列表项块 id（内容坐标；外扩 2px 便于点击）。
pub(crate) fn task_item_at(
    state: &RichEditorState,
    indent: f32,
    body_size: f32,
    x: f32,
    y: f32,
) -> Option<BlockId> {
    core::task_item_at(view(state), indent, body_size, x, y)
}

/// 内容坐标（canvas 局部，原点 = 内容顶）→ 文档位置。
pub(crate) fn hit_pos(state: &RichEditorState, fonts: &FontSystem, x: f32, y: f32) -> DocPos {
    let engine = crate::md_base::CpuiText(fonts);
    let measure = |font: CoreFont, text: &str| engine.width(font, text);
    core::hit_pos(view(state), &measure, x, y)
}

/// 某展示项与当前选区的交集（字节范围）；不在选区/不可编辑 → `None`。
pub(crate) fn block_selection(state: &RichEditorState, index: usize) -> Option<Range<usize>> {
    let editor = state.editor.as_ref()?;
    core::block_selection(&state.layout.blocks, &editor.doc, &editor.selection, index)
}

/// 当前光标所在表格单元格元信息：(表格块自身 id, row, col, cols)。
pub(crate) fn current_table_cell(
    state: &RichEditorState,
    pos: &DocPos,
) -> Option<(BlockId, usize, usize, usize)> {
    core::current_table_cell(&state.layout.blocks, pos)
}

/// cpui 字体的 `own_baseline` 偏移与 x-height（与核心 `inline::font_box` 同口径）。
pub(crate) fn cpui_font_box(fonts: &FontSystem, font: Font) -> (f32, f32) {
    let metrics = fonts.metrics(font);
    let own = if metrics.cap_height > 0.0 {
        (metrics.ascent + metrics.descent + metrics.cap_height) / 2.0
    } else {
        metrics.ascent
    };
    (own, metrics.x_height)
}

/// 文本行盒内按 `>Painter::text` 同口径的顶坐标。
pub(crate) fn line_text_top(fonts: &FontSystem, font: Font, line_top: f32, line_h: f32) -> f32 {
    let metrics = fonts.metrics(font);
    let baseline = if metrics.cap_height > 0.0 {
        (line_h + metrics.cap_height) / 2.0
    } else {
        (line_h - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent
    };
    line_top + baseline - cpui_font_box(fonts, font).0
}

//! 编辑页 chrome 命中与行内对象几何：代码卡语言 pill/复制按钮、callout 头、frontmatter
//! 展开/折叠、行内对象胶囊矩形与点击/选区命中（W4）。

use std::collections::HashSet;

use aimio_richtext::{BlockId, DocPos, InlineObject, PlacePath};
use cpui::{Font, FontSystem, Rect};

use crate::app::App;

use super::RichEditorState;
use super::display::{DisplayKind, SourceKind};
use super::layout::{self, object_label};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CodeChrome {
    Language(BlockId),
    Copy(BlockId),
}

fn hit_rect(origin_x: f32, origin_y: f32, rect: Rect, x: f32, y: f32) -> bool {
    x >= origin_x + rect.x
        && x <= origin_x + rect.x + rect.w
        && y >= origin_y + rect.y
        && y <= origin_y + rect.y + rect.h
}

/// 代码块标题栏语言 pill / 复制按钮命中（内容坐标；优先于落光标）。
pub(crate) fn code_chrome_at(state: &RichEditorState, x: f32, y: f32) -> Option<CodeChrome> {
    for (index, block) in state.blocks.iter().enumerate() {
        if block.kind != DisplayKind::Code {
            continue;
        }
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let layout = &cached.layout;
        let origin_x = state.col_x + layout.card_x;
        if let Some(copy) = layout.chrome_copy
            && hit_rect(origin_x, origin_y, copy, x, y)
        {
            return Some(CodeChrome::Copy(block.own_id));
        }
        if let Some(pill) = layout.chrome_pill
            && hit_rect(origin_x, origin_y, pill, x, y)
        {
            return Some(CodeChrome::Language(block.own_id));
        }
    }
    None
}

/// 点击 callout 卡片头（图标 + 标题行）命中其块自身 id。
pub(crate) fn callout_head_at(state: &RichEditorState, x: f32, y: f32) -> Option<BlockId> {
    if x < state.col_x || x > state.col_x + state.col_w {
        return None;
    }
    for (index, block) in state.blocks.iter().enumerate() {
        if block.kind != DisplayKind::CalloutHead {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let height = state
            .cache
            .get(&block.key)
            .map_or(0.0, |cached| cached.layout.height.max(16.0));
        if y >= origin_y && y <= origin_y + height {
            return Some(block.own_id);
        }
    }
    None
}

/// frontmatter 摘要行（展开）或展开源码框的折叠按钮命中。
pub(crate) fn frontmatter_toggle_at(state: &RichEditorState, x: f32, y: f32) -> Option<BlockId> {
    for (index, block) in state.blocks.iter().enumerate() {
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        match block.kind {
            DisplayKind::Frontmatter => {
                let height = cached.layout.height.max(16.0);
                if x >= state.col_x
                    && x <= state.col_x + state.col_w
                    && y >= origin_y
                    && y <= origin_y + height
                {
                    return Some(block.id);
                }
            }
            DisplayKind::Source(SourceKind::Frontmatter) => {
                if let Some(fold) = cached.layout.chrome_fold
                    && hit_rect(state.col_x + cached.layout.card_x, origin_y, fold, x, y)
                {
                    return Some(block.id);
                }
            }
            _ => {}
        }
    }
    None
}

/// 切换 frontmatter 展开态（仅 UI 态；重建展示项并保持已展开集合）。
pub(crate) fn toggle_frontmatter(app: &mut App, id: BlockId) {
    let state = &mut app.rich_editor;
    let mut expanded: HashSet<BlockId> = std::mem::take(&mut state.expanded_frontmatter);
    if !expanded.remove(&id) {
        expanded.insert(id);
    }
    state.expanded_frontmatter = expanded;
    state.rebuild();
}

/// 行内可编辑对象的可见标签与胶囊宽度（与 `paint_inline` 同一口径）。
fn object_rect_in_layout(
    state: &RichEditorState,
    origin_y: f32,
    cached: &layout::BlockLayout,
    block_text: &str,
    fonts: &FontSystem,
    span: &layout::StyleSpan,
) -> Option<Rect> {
    let object = span.object.as_ref()?;
    if object.is_break() {
        return None;
    }
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let (_, line) = layout::line_for_offset(&cached.lines, span.range.start);
    let leading = layout::measure_range(
        &measure,
        &cached.spans,
        block_text,
        line.range.start..span.range.start.min(line.range.end),
    );
    let label = span
        .object_text
        .clone()
        .unwrap_or_else(|| object_label(object));
    let width = measure(span.font, &label) + layout::OBJECT_PAD;
    let x = state.col_x + cached.text_x + line.x + leading;
    let y = origin_y + cached.top_pad + line.top + 1.0;
    Some(Rect::new(x, y, width, (cached.line_h - 2.0).max(1.0)))
}

/// 行内对象胶囊的几何矩形（内容坐标）；`pos.offset` 须落在对象 run 起点。
pub(crate) fn object_rect_state(
    state: &RichEditorState,
    pos: &DocPos,
    fonts: &FontSystem,
) -> Option<(f32, f32, f32, f32)> {
    let index = super::geometry::find_display_block(state, pos)?;
    let block = state.blocks.get(index)?;
    let cached = state.cache.get(&block.key)?;
    if cached.rev != block.rev {
        return None;
    }
    let origin_y = *state.ys.get(index)?;
    let span = cached.layout.spans.iter().find(|span| {
        span.object.as_ref().is_some_and(editable_object) && span.range.start == pos.offset
    })?;
    let rect = object_rect_in_layout(state, origin_y, &cached.layout, &block.text, fonts, span)?;
    let table_off = if block.table.is_some() {
        state
            .tables
            .get(&block.own_id)
            .map_or(0.0, |table| table.offset_x)
    } else {
        0.0
    };
    Some((rect.x - table_off, rect.y, rect.w, rect.h))
}

fn editable_object(object: &InlineObject) -> bool {
    matches!(
        object,
        InlineObject::Math(_) | InlineObject::Image { .. } | InlineObject::ImageRef { .. }
    )
}

/// 点击行内公式/图片/引用图胶囊命中（内容坐标）→ `(对象 run 起点, 对象)`。
pub(crate) fn object_at_point(
    state: &RichEditorState,
    fonts: &FontSystem,
    x: f32,
    y: f32,
) -> Option<(DocPos, InlineObject)> {
    for (index, block) in state.blocks.iter().enumerate() {
        if !block.editable {
            continue;
        }
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let layout = &cached.layout;
        if y < origin_y || y > origin_y + layout.height {
            continue;
        }
        let table_off = if block.table.is_some() {
            state
                .tables
                .get(&block.own_id)
                .map_or(0.0, |table| table.offset_x)
        } else {
            0.0
        };
        for span in &layout.spans {
            let Some(object) = span
                .object
                .as_ref()
                .filter(|object| editable_object(object))
            else {
                continue;
            };
            let Some(rect) =
                object_rect_in_layout(state, origin_y, layout, &block.text, fonts, span)
            else {
                continue;
            };
            let rect = Rect::new(rect.x - table_off, rect.y, rect.w, rect.h);
            if x >= rect.x && x <= rect.x + rect.w && y >= rect.y && y <= rect.y + rect.h {
                return Some((
                    DocPos {
                        block: block.id,
                        path: block.path.clone(),
                        offset: span.range.start,
                    },
                    object.clone(),
                ));
            }
        }
    }
    None
}

/// 选区恰覆盖单个行内对象（方向键选到 U+FFFC 或鼠标拖选整个对象）→ 对象起点与对象。
pub(crate) fn selected_object(app: &App) -> Option<(DocPos, InlineObject)> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    if editor.selection.is_empty() {
        return None;
    }
    let (start, end) = editor.doc.ordered_selection(&editor.selection);
    if start.block != end.block || start.path != end.path {
        return None;
    }
    let index = super::geometry::find_display_block(state, &start)?;
    let block = state.blocks.get(index)?;
    if !block.editable || block.kind.is_source() {
        return None;
    }
    let run = block.runs.iter().find(|run| {
        run.marks.inline.is_some() && run.range.start == start.offset && run.range.end == end.offset
    })?;
    let object = run.marks.inline.clone()?;
    if !editable_object(&object) {
        return None;
    }
    Some((start, object))
}

/// `PlacePath` 仅 `Text` 时对象位置（行内对象不在表格单元格路径，仍按通用路径）。
pub(crate) fn inline_pos(block: BlockId, path: PlacePath, offset: usize) -> DocPos {
    DocPos {
        block,
        path,
        offset,
    }
}

//! 分栏滚动同步（Phase-23 E）：编辑器 ↔ 右栏按**源码字节区间/块锚点**对应，
//! 不再用整篇百分比进度。右栏始终是同一预览几何，移动时只设置
//! `viewport.pending_anchor`，由同一锚点换算得到滚动偏移。

use aimio_markdown::document::{BlockId, RichDoc};
use cpui::{Response, Ui};

use crate::app::{App, Layout};
use crate::editor::layout::PAD_TOP;
use crate::md_base::LaidDoc;

/// 两侧顶层源码字节位置差异在此以内视为未移动（浮点/映射取整误差）。
const EPS_BYTES: f32 = 0.5;

#[derive(Default)]
pub(crate) struct ScrollSyncAnchor {
    editor: Option<f32>,
    right: Option<f32>,
}

impl ScrollSyncAnchor {
    /// 以指定源码字节位置作为两侧同步起点（进入分栏时用，避免首帧互相拖拽）。
    pub(crate) fn at(byte: f32) -> Self {
        Self {
            editor: Some(byte),
            right: Some(byte),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum SyncStep {
    None,
    /// 编辑器主导：右栏按该源码字节位置换算锚点。
    ToRight {
        byte: f32,
    },
    /// 右栏主导：编辑器滚到该源码字节所在行。
    ToEditor {
        byte: f32,
    },
}

fn moved(now: Option<f32>, then: Option<f32>) -> bool {
    match (now, then) {
        (Some(now), Some(then)) => (now - then).abs() > EPS_BYTES,
        (Some(_), None) => true,
        _ => false,
    }
}

/// 纯决策：两侧同动时编辑器优先（右栏常因窗口变化重排，不应反向拖编辑器）。
pub(crate) fn sync_step(
    editor: Option<f32>,
    right: Option<f32>,
    anchor: &mut ScrollSyncAnchor,
) -> SyncStep {
    let editor_moved = moved(editor, anchor.editor);
    let right_moved = moved(right, anchor.right);
    match (editor_moved, right_moved) {
        (true, _) => {
            let byte = editor.unwrap_or(0.0).max(0.0);
            anchor.editor = Some(byte);
            anchor.right = Some(byte);
            SyncStep::ToRight { byte }
        }
        (false, true) => {
            let byte = right.unwrap_or(0.0).max(0.0);
            anchor.editor = Some(byte);
            anchor.right = Some(byte);
            SyncStep::ToEditor { byte }
        }
        _ => {
            anchor.editor = editor;
            anchor.right = right;
            SyncStep::None
        }
    }
}

/// 源码编辑器视口顶部的源码字节（含折行内的小数比例）。
pub(crate) fn editor_top_byte(app: &App, ui: &Ui<'_>, scroll: &Response) -> Option<f32> {
    let layout = app.source_editor.layout.as_ref()?;
    if layout.lines.is_empty() {
        return Some(0.0);
    }
    let offset = ui.scroll_offset(scroll);
    let row_f = ((offset - PAD_TOP).max(0.0) / layout.line_h.max(1.0)).max(0.0);
    let row = (row_f.floor() as usize).min(layout.lines.len() - 1);
    let line = &layout.lines[row];
    let len = line.end.saturating_sub(line.start) as f32;
    Some(line.start as f32 + (row_f - row as f32) * len)
}

/// 源码编辑器上一帧滚动偏移对应的视口顶源码字节。
pub(crate) fn source_byte_at_offset(app: &App) -> Option<f32> {
    let layout = app.source_editor.layout.as_ref()?;
    if layout.lines.is_empty() {
        return Some(0.0);
    }
    let row_f = ((app.source_scroll_offset - PAD_TOP).max(0.0) / layout.line_h.max(1.0)).max(0.0);
    let row = (row_f.floor() as usize).min(layout.lines.len() - 1);
    let line = &layout.lines[row];
    let len = line.end.saturating_sub(line.start) as f32;
    Some(line.start as f32 + (row_f - row as f32) * len)
}

/// 源码字节 → 源码编辑器滚动偏移（把该字节所在视觉行顶对齐视口顶）。
pub(crate) fn editor_offset_for_byte(app: &App, byte: f32) -> Option<f32> {
    let layout = app.source_editor.layout.as_ref()?;
    if layout.lines.is_empty() {
        return Some(0.0);
    }
    let pos = byte.max(0.0) as usize;
    let row = layout.row_of(pos);
    Some(PAD_TOP + row as f32 * layout.line_h)
}

/// 源码字节 → 右栏视口锚点 `(BlockId, 块内偏移)`（按顶层块源码范围比例换算）。
pub(crate) fn byte_to_anchor(doc: &RichDoc, laid: &LaidDoc, byte: f32) -> Option<(BlockId, f32)> {
    if doc.blocks.is_empty() || laid.blocks.is_empty() {
        return None;
    }
    let byte = byte.max(0.0);
    let mut chosen: Option<usize> = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        let range = &block.source;
        if range.start == range.end {
            continue;
        }
        if (range.start as f32) <= byte && byte < range.end as f32 {
            chosen = Some(index);
            break;
        }
        if range.start as f32 > byte {
            chosen = Some(index);
            break;
        }
    }
    let chosen = chosen.or_else(|| doc.blocks.len().checked_sub(1))?;
    // 跳过预览/编辑不占几何的块（如仅 Definition 被折叠）到最近可见块。
    let laid_index = (chosen..doc.blocks.len())
        .find_map(|source| laid.sources.iter().position(|&s| s == source))
        .or_else(|| {
            (0..chosen)
                .rev()
                .find_map(|source| laid.sources.iter().position(|&s| s == source))
        })?;
    let block = laid.blocks.get(laid_index)?;
    let source = doc.blocks.get(chosen)?;
    let len = source.source.len() as f32;
    let ratio = if len > 0.0 {
        ((byte - source.source.start as f32) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((block.id, ratio * block.height.max(0.0)))
}

/// 右栏视口锚点 → 对应源码字节位置。
pub(crate) fn anchor_to_byte(doc: &RichDoc, laid: &LaidDoc, anchor: (BlockId, f32)) -> Option<f32> {
    let (id, within) = anchor;
    let index = laid.blocks.iter().position(|block| block.id == id)?;
    let block = laid.blocks.get(index)?;
    let source_index = laid.sources.get(index).copied().unwrap_or(index);
    let source = doc.blocks.get(source_index)?;
    if source.source.is_empty() {
        return Some(source.source.start as f32);
    }
    let ratio = if block.height > 0.0 {
        (within / block.height).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(source.source.start as f32 + ratio * source.source.len() as f32)
}

/// 当前右栏（预览或译文）的活文档与排版几何。
pub(crate) fn right_view(app: &App) -> Option<(&RichDoc, &LaidDoc)> {
    if app.translation_on {
        let laid = app.translate_base.last_layout()?;
        let doc = app
            .translation_projection
            .as_ref()
            .or_else(|| app.rich_editor.editor.as_ref().map(|editor| &editor.doc))?;
        Some((doc, laid))
    } else {
        let doc = &app.rich_editor.editor.as_ref()?.doc;
        Some((doc, app.base_reading.last_layout()?))
    }
}

/// 一帧同步：只在分栏、开关打开、且没有目录跳转动画时工作。
pub(crate) fn tick(app: &mut App, ui: &mut Ui<'_>) {
    if app.layout != Layout::Split {
        app.scroll_sync_anchor = ScrollSyncAnchor::default();
        return;
    }
    if !app.config.scroll_sync_enabled() || app.scroll_jump.is_some() {
        return;
    }
    let Some(editor) = app.editor_response else {
        return;
    };
    let editor_byte = editor_top_byte(app, ui, &editor);
    let right_byte = right_view(app).and_then(|(doc, laid)| {
        app.viewport
            .anchor
            .and_then(|a| anchor_to_byte(doc, laid, a))
    });
    let step = sync_step(editor_byte, right_byte, &mut app.scroll_sync_anchor);
    match step {
        SyncStep::None => {}
        SyncStep::ToRight { byte } => {
            let anchor = right_view(app).and_then(|(doc, laid)| byte_to_anchor(doc, laid, byte));
            if let Some(anchor) = anchor {
                app.scroll_jump = None;
                app.viewport.pending_anchor = Some(anchor);
            }
        }
        SyncStep::ToEditor { byte } => {
            if let Some(offset) = editor_offset_for_byte(app, byte) {
                ui.set_scroll_offset(&editor, offset);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_movement_produces_no_step() {
        let mut anchor = ScrollSyncAnchor::default();
        assert_eq!(
            sync_step(Some(30.0), Some(30.0), &mut anchor),
            SyncStep::ToRight { byte: 30.0 }
        );
        assert_eq!(
            sync_step(Some(30.0), Some(30.0), &mut anchor),
            SyncStep::None
        );
    }

    #[test]
    fn editor_scroll_drags_the_right_side() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(20.0), Some(20.0), &mut anchor);
        assert_eq!(
            sync_step(Some(80.0), Some(20.0), &mut anchor),
            SyncStep::ToRight { byte: 80.0 }
        );
        assert_eq!(
            sync_step(Some(80.0), Some(80.0), &mut anchor),
            SyncStep::None
        );
    }

    #[test]
    fn right_scroll_drags_the_editor() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(20.0), Some(20.0), &mut anchor);
        assert_eq!(
            sync_step(Some(20.0), Some(70.0), &mut anchor),
            SyncStep::ToEditor { byte: 70.0 }
        );
        assert_eq!(
            sync_step(Some(70.0), Some(70.0), &mut anchor),
            SyncStep::None
        );
    }

    #[test]
    fn editor_wins_when_both_move_and_tiny_jiggles_are_ignored() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(20.0), Some(20.0), &mut anchor);
        assert_eq!(
            sync_step(Some(90.0), Some(10.0), &mut anchor),
            SyncStep::ToRight { byte: 90.0 }
        );
        assert_eq!(
            sync_step(Some(90.1), Some(90.1), &mut anchor),
            SyncStep::None
        );
    }
}

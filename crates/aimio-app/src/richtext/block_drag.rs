//! 顶层块拖拽排序（Phase-20 M4）：手柄按住移动超阈值进入拖动 → 块间水平落点指示线 +
//! 边缘自动滚动 → 松开走核心 `move_block_to` 重排（一步撤销）；Esc/右键/失焦取消无文档变更。
//! 几何只消费基座 `LaidDoc` 顶层块顶/块高与窗口坐标；指示线 widget id 固定（P-059）。

use aimio_i18n::t;
use aimio_markdown::document::BlockId;
use cpui::accesskit::Role;
use cpui::{Color, CursorIcon, Key, Place, Rect, Response, Style, Ui};

use crate::app::App;
use crate::md_base::LaidDoc;

use super::command;

/// 指针按下后移动超过该距离（逻辑像素）才进入拖动，否则松开仍是点击手柄。
const DRAG_THRESHOLD: f32 = 5.0;
/// 指针距滚动视口上下边缘该距离内触发按帧自动滚动。
const EDGE_SCROLL_ZONE: f32 = 28.0;
const EDGE_SCROLL_STEP: f32 = 12.0;
const DROP_LINE_HEIGHT: f32 = 2.0;

/// 一次手柄按住手势（未过阈值为候选，过阈值进入拖动）。
pub(crate) struct DragState {
    pub(crate) block: BlockId,
    pub(crate) start: (f32, f32),
    pub(crate) active: bool,
}

/// 本帧拖拽结果对其它覆盖层的抑制标记。
#[derive(Default)]
pub(crate) struct DragPoll {
    /// 抑制块菜单打开（拖拽中/刚结束拖拽/点击语义被拖拽接管）。
    pub(crate) inhibit_menu: bool,
    /// 抑制右键菜单打开（拖拽中右键取消的按下帧）。
    pub(crate) inhibit_context: bool,
}

fn drop_slot(
    doc_len: usize,
    laid: &LaidDoc,
    canvas_rect: Rect,
    pointer: (f32, f32),
) -> Option<usize> {
    if doc_len == 0 || laid.blocks.is_empty() {
        return None;
    }
    let local_y = pointer.1 - canvas_rect.y;
    for (index, block) in laid.blocks.iter().enumerate() {
        let top = *laid.tops.get(index)?;
        if local_y < top + block.height * 0.5 {
            let source = *laid.sources.get(index)?;
            return Some(source.min(doc_len));
        }
    }
    let source = *laid.sources.last()?;
    Some((source + 1).min(doc_len))
}

/// 插槽 `slot`（第 `slot` 块之前，`0..=len`）→ 移除源块后的最终下标（两者可相等 = 原位）。
fn slot_to_target(source: usize, slot: usize) -> usize {
    if slot > source { slot - 1 } else { slot }
}

/// 插槽处水平指示线的窗口 y（可见块顶部上方，或可见尾块底部下方）。
fn drop_line_y(doc_len: usize, laid: &LaidDoc, canvas_rect: Rect, slot: usize) -> Option<f32> {
    let idx = laid
        .sources
        .partition_point(|&source| source < slot.min(doc_len));
    if let Some(top) = laid.tops.get(idx) {
        return Some(canvas_rect.y + top - 1.0);
    }
    let last = laid.blocks.len().checked_sub(1)?;
    let top = *laid.tops.get(last)?;
    let height = laid.blocks.get(last)?.height;
    Some(canvas_rect.y + top + height + 1.0)
}

fn auto_scroll(ui: &mut Ui<'_>, pointer: (f32, f32), scroll_rect: Rect, scroll: &Response) {
    let delta = if pointer.1 < scroll_rect.y + EDGE_SCROLL_ZONE {
        -EDGE_SCROLL_STEP
    } else if pointer.1 > scroll_rect.bottom() - EDGE_SCROLL_ZONE {
        EDGE_SCROLL_STEP
    } else {
        return;
    };
    let offset = ui.scroll_offset(scroll);
    let max = ui
        .scroll_metrics(scroll)
        .map_or(offset, |metrics| metrics.max_offset());
    let next = (offset + delta).clamp(0.0, max);
    if (next - offset).abs() > 0.5 {
        ui.set_scroll_offset(scroll, next);
        ui.request_repaint();
    }
}

fn draw_line(ui: &mut Ui<'_>, x: f32, width: f32, y: f32, color: Color) {
    let width = width.max(1.0);
    ui.key(("richtext-block-drop-line-scope",), |ui| {
        ui.overlay(Place::At(x, y))
            .style(Style::row().w(width).h(DROP_LINE_HEIGHT))
            .children(|ui| {
                ui.key(("richtext-block-drop-line",), |ui| {
                    let label = t!("richtext-block-drop-target");
                    let _ = ui
                        .canvas(width, DROP_LINE_HEIGHT)
                        .pointer_events_none()
                        .aria_role(Role::Image)
                        .aria_label(label)
                        .paint(|p| {
                            p.rect(Rect::new(0.0, 0.0, width, DROP_LINE_HEIGHT), color);
                        });
                });
            });
    });
}

/// 每帧推进手柄按住/拖拽手势；`handle`/`block` 仅在手柄按钮渲染出来时传入（用于开始候选）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn poll(
    app: &mut App,
    ui: &mut Ui<'_>,
    handle: Option<&Response>,
    canvas_rect: Rect,
    laid: &LaidDoc,
    scroll_rect: Rect,
    scroll: &Response,
    block: Option<BlockId>,
) -> DragPoll {
    let mut poll = DragPoll::default();
    let pointer = ui.pointer();
    if app.rich_editor.block_handle.drag.is_none() {
        // 仅按下事件帧开始候选：取消后按住不放的后续帧（`pressed()` 仍为真）不得再次进入拖拽。
        if let (Some(handle), Some(block), Some(pt)) = (handle, block, pointer)
            && ui.input().pressed
            && handle.pressed()
        {
            ui.grab(handle);
            app.rich_editor.block_handle.drag = Some(DragState {
                block,
                start: pt,
                active: false,
            });
        }
        return poll;
    }
    let mut drag = app
        .rich_editor
        .block_handle
        .drag
        .take()
        .expect("drag state checked above");
    if let Some(handle) = handle {
        ui.grab(handle);
    }

    // 取消：Esc / 右键 / 输入取消 / 指针丢失；无文档变更，不弹菜单。
    let secondary = ui.input().secondary;
    if ui.take_key(Key::Escape) || secondary || ui.input().cancel || pointer.is_none() {
        poll.inhibit_menu = true;
        poll.inhibit_context = secondary;
        app.rich_editor.refocus = true;
        ui.request_repaint();
        return poll;
    }

    // 释放或按住结束：进入过拖动则按最后指针落点重排，否则是普通点击（交回菜单）。
    if ui.input().released || !ui.input().down {
        if drag.active {
            poll.inhibit_menu = true;
            if let Some(pt) = pointer {
                let doc_len = app
                    .rich_editor
                    .editor
                    .as_ref()
                    .map_or(0, |editor| editor.doc.blocks.len());
                let source = app
                    .rich_editor
                    .editor
                    .as_ref()
                    .and_then(|editor| editor.doc.top_index(drag.block));
                if let (Some(source), Some(slot)) =
                    (source, drop_slot(doc_len, laid, canvas_rect, pt))
                {
                    let target = slot_to_target(source, slot);
                    if target != source && target < doc_len {
                        command::run_move_block_to(app, drag.block, target);
                    }
                }
            }
            app.rich_editor.refocus = true;
            ui.request_repaint();
        }
        return poll;
    }

    let Some(pt) = pointer else {
        return poll;
    };
    if !drag.active && (pt.0 - drag.start.0).hypot(pt.1 - drag.start.1) >= DRAG_THRESHOLD {
        drag.active = true;
        app.rich_editor.block_handle.menu = None;
    }
    if drag.active {
        poll.inhibit_menu = true;
        auto_scroll(ui, pt, scroll_rect, scroll);
        let doc_len = app
            .rich_editor
            .editor
            .as_ref()
            .map_or(0, |editor| editor.doc.blocks.len());
        let source = app
            .rich_editor
            .editor
            .as_ref()
            .and_then(|editor| editor.doc.top_index(drag.block));
        let mut line_y = None;
        if let (Some(source), Some(slot)) = (source, drop_slot(doc_len, laid, canvas_rect, pt)) {
            let target = slot_to_target(source, slot);
            if target != source {
                line_y = drop_line_y(doc_len, laid, canvas_rect, slot);
            }
        }
        if let Some(y) = line_y {
            let color = ui.theme().accent;
            draw_line(ui, canvas_rect.x, app.rich_editor.col_w, y, color);
        }
        ui.set_cursor(CursorIcon::Grabbing);
        ui.request_repaint();
    } else {
        poll.inhibit_menu = true;
    }
    app.rich_editor.block_handle.drag = Some(drag);
    poll
}

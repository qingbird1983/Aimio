//! 顶层块手柄与块菜单（Phase-20 M3）：悬停或光标所在顶层块在正文列左缘外侧显示手柄，
//! 点击打开菜单（上移/下移/复制 Markdown/删除块）；几何只消费基座 `LaidDoc` 块顶与块高，
//! 动作统一走命令层模型事务（`Structure` 一步撤销）。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, BlockMove, can_move_block};
use aimio_markdown::query;
use aimio_markdown::scene::Point;
use cpui::accesskit::Role;
use cpui::{Align, CursorIcon, IconName, Key, Place, Rect, Response, Style, Ui};

use crate::app::App;
use crate::md_base::LaidDoc;
use crate::ui::menu_system::{self, Item};
use crate::ui::tokens::{ICON_MD, ICON_SM};

use super::{block_drag, command};

const HANDLE_BOX: f32 = 24.0;
const HANDLE_GAP: f32 = 6.0;
const HANDLE_INSET: f32 = 2.0;
/// cpui 浮层离窗口边缘的最小留白（`FLOAT_GAP`）：手柄最左落点不能小于它。
const OVERLAY_GAP: f32 = 4.0;
const HANDLE_CONTENT_GAP: f32 = 2.0;

/// 手柄交互态（挂在 `RichEditorState`，随切文档重置）。
#[derive(Default)]
pub(crate) struct BlockHandleState {
    /// 指针在正文内悬停的顶层块（移到手柄上时保持）。
    pub(crate) hover: Option<BlockId>,
    /// 菜单打开期间锚定的块（固定手柄位置与菜单目标）。
    pub(crate) menu: Option<BlockId>,
    /// 上一帧手柄按钮的窗口矩形（指针移向手柄时保持显示）。
    pub(crate) rect: Option<Rect>,
    /// 上一帧菜单是否打开（关闭后回焦画布）。
    pub(crate) was_open: bool,
    /// 手柄按住/拖拽排序手势（Phase-20 M4）。
    pub(crate) drag: Option<block_drag::DragState>,
}

#[derive(Clone, Copy)]
enum BlockAction {
    Move(BlockMove),
    CopyMarkdown,
    Delete,
}

fn hovered_block(
    app: &App,
    laid: &LaidDoc,
    canvas_rect: Rect,
    pointer: (f32, f32),
) -> Option<BlockId> {
    let editor = app.rich_editor.editor.as_ref()?;
    let local = Point::new(pointer.0 - canvas_rect.x, pointer.1 - canvas_rect.y);
    let index = query::block_at(laid, local)?;
    let source = *laid.sources.get(index)?;
    editor.doc.blocks.get(source).map(|block| block.id)
}

fn caret_block(app: &App) -> Option<BlockId> {
    let editor = app.rich_editor.editor.as_ref()?;
    let index = editor.doc.top_index(editor.doc_selection().caret.block)?;
    editor.doc.blocks.get(index).map(|block| block.id)
}

/// 手柄窗口矩形：正文列左缘外侧 gutter；窄窗/窄列贴留白左缘并收窄盒宽，
/// 始终不覆盖正文列首字符也不压到侧栏。
fn handle_rect(
    canvas_rect: Rect,
    lead_left: f32,
    laid: &LaidDoc,
    visible: usize,
    scroll_rect: Rect,
) -> Option<Rect> {
    let top = *laid.tops.get(visible)?;
    let height = laid.blocks.get(visible)?.height;
    let view_top = canvas_rect.y + top;
    let view_bottom = view_top + height;
    if view_bottom <= scroll_rect.y || view_top >= scroll_rect.bottom() {
        return None;
    }
    let x = (canvas_rect.x - HANDLE_BOX - HANDLE_GAP)
        .max(lead_left)
        .max(OVERLAY_GAP);
    let box_size = (canvas_rect.x - HANDLE_CONTENT_GAP - x).clamp(1.0, HANDLE_BOX);
    let min_y = scroll_rect.y + HANDLE_INSET;
    let max_y = (scroll_rect.bottom() - box_size - HANDLE_INSET).max(min_y);
    let y = view_top.clamp(min_y, max_y);
    Some(Rect::new(x, y, box_size, box_size))
}

/// 自绘手柄按钮（24 圆气泡；窄窗收窄时同步收窄）：图标默认浅灰、悬停/聚焦前景，
/// Role::Button / Enter·Space 激活 / tooltip（对齐 `ui::buttons` 自绘按钮契约）。
fn handle_button(ui: &mut Ui<'_>, size: f32, icon_size: f32, label: &str) -> Response {
    let theme = ui.theme();
    let radius = size / 2.0;
    let response = ui
        .canvas(size, size)
        .focusable()
        .keys(&[Key::Enter, Key::Space])
        .rounded(radius)
        .aria_role(Role::Button)
        .aria_label(label)
        .paint(|p| {
            let hovered = p.response().hovered();
            let pressed = p.response().pressed();
            let focused = p.response().focused();
            if hovered || pressed {
                let bg = theme.foreground.alpha(if pressed { 0.10 } else { 0.06 });
                p.rounded(Rect::new(0.0, 0.0, size, size), radius, bg);
            }
            let color = if hovered || pressed || focused {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            let pad = (size - icon_size) / 2.0;
            crate::ui::icons::paint(
                p,
                IconName::GripVertical,
                Rect::new(pad, pad, icon_size, icon_size),
                color,
                1.0,
            );
        });
    if response.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        ui.tooltip(&response, label);
    }
    response
}

/// 在编辑 canvas 之后渲染手柄按钮与块菜单（窗口坐标叠加；菜单/浮层随后绘制）；
/// 返回拖拽对本帧其它覆盖层的抑制标记。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    laid: &LaidDoc,
    scroll_rect: Rect,
    scroll: &Response,
) -> block_drag::DragPoll {
    let canvas_rect = canvas.rect();
    let pointer = ui.pointer();
    let in_canvas = pointer.is_some_and(|pt| {
        pt.0 >= canvas_rect.x
            && pt.0 <= canvas_rect.right()
            && pt.1 >= canvas_rect.y
            && pt.1 <= canvas_rect.bottom()
            && pt.1 >= scroll_rect.y
            && pt.1 <= scroll_rect.bottom()
    });
    // 正文列左侧留白（gutter，含手柄与列左之间的缝隙）：指针从正文移向手柄经过此处时保持
    // 当前悬停块，避免手柄在够到之前消失或跳走。
    let lead_left = (canvas_rect.x - app.rich_editor.col_x).max(0.0);
    let in_gutter = pointer.is_some_and(|pt| {
        pt.0 >= lead_left
            && pt.0 < canvas_rect.x
            && pt.1 >= scroll_rect.y
            && pt.1 <= scroll_rect.bottom()
    });
    let hover = if in_canvas {
        pointer.and_then(|pt| hovered_block(app, laid, canvas_rect, pt))
    } else if in_gutter {
        app.rich_editor.block_handle.hover
    } else {
        None
    };
    app.rich_editor.block_handle.hover = hover;

    let state_menu = app.rich_editor.block_handle.menu;
    let drag_block = app
        .rich_editor
        .block_handle
        .drag
        .as_ref()
        .filter(|drag| drag.active)
        .map(|drag| drag.block);
    let focused = app.rich_editor.focused;
    let active = drag_block
        .or(state_menu)
        .or(hover)
        .or_else(|| focused.then(|| caret_block(app)).flatten());
    let Some(block) = active else {
        app.rich_editor.block_handle.rect = None;
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    };
    let Some(editor) = app.rich_editor.editor.as_ref() else {
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    };
    let Some(top) = editor.doc.top_index(block) else {
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    };
    // 窗口化可见块的源索引递增：二分定位，避免大文档每帧线性扫描。
    let visible = laid.sources.partition_point(|&source| source < top);
    if laid.sources.get(visible) != Some(&top) {
        app.rich_editor.block_handle.rect = None;
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    }
    let Some(rect) = handle_rect(canvas_rect, lead_left, laid, visible, scroll_rect) else {
        app.rich_editor.block_handle.rect = None;
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    };
    app.rich_editor.block_handle.rect = Some(rect);

    let label = t!("richtext-block-handle");
    let box_size = rect.w;
    let icon_size = if box_size >= 22.0 { ICON_MD } else { ICON_SM };
    let mut handle_response: Option<Response> = None;
    ui.key(("richtext-block-handle-scope",), |ui| {
        ui.overlay(Place::At(rect.x, rect.y))
            .style(Style::row().w(box_size).h(box_size))
            .children(|ui| {
                // 固定按钮 id（同一时刻只有一只手柄）：滚动/悬停切换块时不变，避免触发
                // cpui 帧内稳定性重建（大文档每帧重排会被 ×2）。
                ui.key(("richtext-block-handle",), |ui| {
                    handle_response = Some(handle_button(ui, box_size, icon_size, label));
                });
            });
    });
    let Some(handle_response) = handle_response else {
        return block_drag::poll(app, ui, None, canvas_rect, laid, scroll_rect, scroll, None);
    };

    // 手柄按住/拖动排序（Phase-20 M4）：先推进手势再决定是否处理菜单点击。
    let poll = block_drag::poll(
        app,
        ui,
        Some(&handle_response),
        canvas_rect,
        laid,
        scroll_rect,
        scroll,
        Some(block),
    );

    let (can_up, can_down) = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| {
            (
                can_move_block(&editor.doc, block, BlockMove::Up),
                can_move_block(&editor.doc, block, BlockMove::Down),
            )
        })
        .unwrap_or((false, false));
    let up_hint = crate::shell::shortcuts::hint(&app.config, "block-move-up")
        .map(|shortcut| shortcut.to_string());
    let down_hint = crate::shell::shortcuts::hint(&app.config, "block-move-down")
        .map(|shortcut| shortcut.to_string());
    let copy_hint = crate::shell::shortcuts::hint(&app.config, "block-copy-markdown")
        .map(|shortcut| shortcut.to_string());
    let delete_hint = crate::shell::shortcuts::hint(&app.config, "block-delete")
        .map(|shortcut| shortcut.to_string());
    let was_open = app.rich_editor.block_handle.was_open;
    // 菜单未打开且手柄未激活时跳过菜单系统（大文档滚动每帧不触发布局回退）。
    let activated = crate::ui::components::activated(ui, &handle_response);
    let chosen = if !poll.inhibit_menu && (state_menu.is_some() || was_open || activated) {
        menu_system::dropdown(
            ui,
            &mut app.menu,
            &handle_response,
            Align::Start,
            |builder| {
                builder.item(
                    Item::new(crate::shell::shortcuts::label("block-move-up"))
                        .icon(IconName::ArrowUp)
                        .shortcut_if(up_hint)
                        .disabled(!can_up),
                    BlockAction::Move(BlockMove::Up),
                );
                builder.item(
                    Item::new(crate::shell::shortcuts::label("block-move-down"))
                        .icon(IconName::ArrowDown)
                        .shortcut_if(down_hint)
                        .disabled(!can_down),
                    BlockAction::Move(BlockMove::Down),
                );
                builder.separator();
                builder.item(
                    Item::new(crate::shell::shortcuts::label("block-copy-markdown"))
                        .icon(IconName::Copy)
                        .shortcut_if(copy_hint),
                    BlockAction::CopyMarkdown,
                );
                builder.item(
                    Item::new(crate::shell::shortcuts::label("block-delete"))
                        .icon(IconName::Trash)
                        .shortcut_if(delete_hint)
                        .danger(),
                    BlockAction::Delete,
                );
            },
        )
    } else {
        None
    };
    let now_open = app.menu.is_open_on(&handle_response);
    if now_open {
        app.rich_editor.block_handle.menu = Some(block);
    } else if state_menu.is_some() || was_open {
        app.rich_editor.block_handle.menu = None;
        app.rich_editor.refocus = true;
        ui.request_repaint();
    }
    app.rich_editor.block_handle.was_open = now_open;

    if let Some(action) = chosen {
        match action {
            BlockAction::Move(dir) => {
                command::run_move_block(app, block, dir);
            }
            BlockAction::CopyMarkdown => {
                command::run_copy_block_markdown(app, ui, block);
            }
            BlockAction::Delete => {
                command::run_delete_block(app, block);
            }
        }
        app.rich_editor.refocus = true;
        ui.request_repaint();
    }
    poll
}

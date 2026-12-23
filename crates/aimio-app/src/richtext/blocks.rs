//! 编辑页块级交互层（M2a）：交互态（UiState）维护与 `Scene.hits` 消费。
//! 代码卡/表格/源码框的按钮与横滚区全部来自基座 `Scene.hits`（`Action`/`ScrollRegion`），
//! 本模块只渲染透明可访问按钮/滚动代理并转发到模型事务，不自算块几何。

use std::time::Duration;

use aimio_markdown::document::{BlockId, BlockKind};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Place, Style, Ui};

use crate::app::App;
use crate::md_base::UiState;

use super::RichEditorState;
use super::command::{after_edit, toast_unsupported, with_editor};

pub(crate) const COPY_FEEDBACK: Duration = Duration::from_millis(1500);

/// 清理过期的复制反馈；返回最近到期时刻（需 `request_repaint_after`）。
pub(crate) fn expire_copied(state: &mut RichEditorState, now: Duration) -> Option<Duration> {
    let mut wake: Option<Duration> = None;
    state.copied.retain(|_, until| {
        if *until > now {
            wake = Some(wake.map_or(*until, |current| current.min(*until)));
            true
        } else {
            false
        }
    });
    wake
}

/// 用上一帧排版与画布原点更新悬停块（仅代码/表格）；变化返回 true。
pub(crate) fn refresh_hover(state: &mut RichEditorState, pointer: Option<(f32, f32)>) -> bool {
    let next = match (&state.laid, state.last_origin, pointer) {
        (Some(laid), Some(origin), Some(pointer)) => state.editor.as_ref().and_then(|editor| {
            query::interactive_block_at(
                laid,
                &editor.doc,
                Point::new(pointer.0 - origin.0, pointer.1 - origin.1),
                state.col_w,
            )
        }),
        _ => None,
    };
    if next != state.hover {
        state.hover = next;
        true
    } else {
        false
    }
}

/// 本帧交互态（传给基座排版与场景生成）。
pub(crate) fn ui_state(state: &RichEditorState, now: Duration) -> UiState {
    let mut ui = UiState::default();
    for &id in &state.unwrapped {
        ui.block_mut(id).code_unwrapped = true;
    }
    for &id in &state.frontmatter_open {
        ui.block_mut(id).frontmatter_open = true;
    }
    if let Some(id) = state.hover {
        ui.block_mut(id).hovered = true;
    }
    if let Some((id, kind)) = state.action_hover {
        ui.block_mut(id).hover_action = Some(kind);
    }
    for (&id, &until) in &state.copied {
        if until > now {
            ui.block_mut(id).copied = true;
        }
    }
    for (&id, &x) in &state.scroll_x {
        if x != 0 {
            ui.block_mut(id).scroll_x = x;
        }
    }
    ui
}

/// 指针是否落在块级操作按钮上（点击不落光标/不选词）。
pub(crate) fn point_on_action(scene: &Scene, point: Point) -> bool {
    scene
        .hits
        .iter()
        .any(|hit| matches!(hit.payload, HitPayload::Action { .. }) && hit.rect.contains(point))
}

fn apply_action(
    app: &mut App,
    ui: &mut Ui<'_>,
    kind: ActionKind,
    scope: BlockId,
    payload: String,
    now: Duration,
) {
    match kind {
        ActionKind::CodeWrap => {
            if !app.rich_editor.unwrapped.remove(&scope) {
                app.rich_editor.unwrapped.insert(scope);
            }
        }
        ActionKind::CodeCopy | ActionKind::TableCopy => {
            ui.copy_text(payload);
            app.rich_editor.copied.insert(scope, now + COPY_FEEDBACK);
            ui.request_repaint_after(COPY_FEEDBACK);
        }
        ActionKind::CodeLanguage => {
            let value = app
                .rich_editor
                .editor
                .as_ref()
                .and_then(|editor| editor.doc.find_block(scope))
                .and_then(|block| match &block.kind {
                    BlockKind::CodeBlock { lang } => Some(lang.clone().unwrap_or_default()),
                    _ => None,
                })
                .unwrap_or_default();
            super::lang_bar::open(app, scope, value);
        }
        ActionKind::FrontmatterToggle => {
            if !app.rich_editor.frontmatter_open.remove(&scope) {
                app.rich_editor.frontmatter_open.insert(scope);
            }
        }
        ActionKind::CalloutEdit => {
            super::callout_bar::open(app, scope);
        }
    }
    ui.request_repaint();
}

/// 在编辑 canvas 之后渲染基座操作按钮与横向滚动代理（窗口坐标叠加；菜单/浮层随后绘制）。
pub(crate) fn render_hits(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &cpui::Response,
    scene: &Scene,
    scroll_rect: cpui::Rect,
) {
    let now = ui.elapsed();
    let canvas_rect = canvas.rect();
    let previous_hover = app.rich_editor.action_hover;
    let mut next_hover: Option<(BlockId, ActionKind)> = None;
    let mut pending: Option<(ActionKind, BlockId, String)> = None;
    let mut focus_back = false;
    let mut scroll_updates: Vec<(BlockId, i32)> = Vec::new();

    for hit in &scene.hits {
        let rect = hit.rect;
        match &hit.payload {
            HitPayload::Action {
                kind,
                scope,
                payload,
            } => {
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let w = rect.width.max(1.0);
                let h = rect.height.max(1.0);
                // 只渲染完全落在编辑滚动视口内的操作按钮（避免浮在顶栏/侧栏上）。
                if x < scroll_rect.x
                    || y < scroll_rect.y
                    || x + w > scroll_rect.right() + 0.5
                    || y + h > scroll_rect.bottom() + 0.5
                {
                    continue;
                }
                let name = hit
                    .a11y
                    .and_then(|index| scene.a11y.get(index))
                    .map(|node| node.name.clone())
                    .unwrap_or_default();
                let mut clicked = false;
                let mut hovered = false;
                let mut pressed = false;
                ui.overlay(Place::At(x, y))
                    .style(Style::row().w(w).h(h))
                    .children(|ui| {
                        let aria = name.clone();
                        let resp = ui
                            .canvas(w, h)
                            .aria_role(Role::Button)
                            .aria_label(aria)
                            .paint(|_| {});
                        if resp.hovered() {
                            hovered = true;
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if resp.pressed() {
                            pressed = true;
                        }
                        if resp.clicked()
                            || (resp.focused()
                                && (ui.key_pressed_on(&resp, Key::Enter)
                                    || ui.key_pressed_on(&resp, Key::Space)))
                        {
                            clicked = true;
                        }
                        ui.tooltip(&resp, name.as_str());
                    });
                if hovered {
                    next_hover = Some((*scope, *kind));
                }
                if pressed {
                    focus_back = true;
                }
                if clicked {
                    pending = Some((*kind, *scope, payload.clone()));
                }
            }
            HitPayload::ScrollRegion {
                scope, content_w, ..
            } => {
                // 宽表/不折行代码横滚：横向滚轮或 Shift+纵向滚轮（不叠加拦截单元格点击的代理容器）。
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let inside = ui.pointer().is_some_and(|(px, py)| {
                    px >= x
                        && px <= x + rect.width
                        && py >= y
                        && py <= y + rect.height
                        && py >= scroll_rect.y
                        && py <= scroll_rect.bottom()
                });
                if !inside {
                    continue;
                }
                let delta = {
                    let input = ui.input();
                    if input.scroll_x != 0.0 {
                        input.scroll_x
                    } else if input.shift {
                        input.scroll
                    } else {
                        0.0
                    }
                };
                if delta == 0.0 {
                    continue;
                }
                let current = app.rich_editor.scroll_x.get(scope).copied().unwrap_or(0);
                let max = (content_w - rect.width).max(0.0);
                let next = (current as f32 + delta).clamp(0.0, max).round() as i32;
                if next != current {
                    scroll_updates.push((*scope, next));
                }
            }
            _ => {}
        }
    }
    for (scope, next) in scroll_updates {
        app.rich_editor.scroll_x.insert(scope, next);
        ui.request_repaint();
    }
    if app.rich_editor.action_hover != next_hover {
        app.rich_editor.action_hover = next_hover;
    }
    if app.rich_editor.action_hover != previous_hover {
        ui.request_repaint();
    }
    let opens_panel = matches!(
        pending.as_ref().map(|(kind, _, _)| *kind),
        Some(ActionKind::CodeLanguage | ActionKind::CalloutEdit)
    );
    if focus_back && !opens_panel {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    if let Some((kind, scope, payload)) = pending {
        apply_action(app, ui, kind, scope, payload, now);
        if opens_panel {
            // 顶部条/浮层由面板自己接管焦点，不能把焦点抢回画布。
        } else {
            ui.focus(canvas);
            app.rich_editor.refocus = true;
        }
    }
}

/// 右键上下文缓存：表格单元格（禁用态/执行走核心 `TableContext::can`/`edit_table`）
/// 与 callout 顶层块（头面板入口）。
pub(crate) fn open_context(app: &mut App) {
    let (table, callout) = match app.rich_editor.editor.as_ref() {
        Some(editor) => (
            aimio_markdown::document::table_context(&editor.doc, &editor.selection.caret),
            callout_block(&editor.doc, &editor.selection.caret),
        ),
        None => (None, None),
    };
    app.rich_editor.menu_table = table;
    app.rich_editor.menu_callout = callout;
}

fn callout_block(
    doc: &aimio_markdown::document::RichDoc,
    pos: &aimio_markdown::document::DocPos,
) -> Option<BlockId> {
    let block = doc.find_block(pos.block)?;
    matches!(
        block.kind,
        aimio_markdown::document::BlockKind::Blockquote { callout: Some(_) }
    )
    .then_some(block.id)
}

/// 执行表格结构/对齐菜单命令（一步撤销）。
pub(crate) fn run_table_edit(
    app: &mut App,
    ctx: aimio_markdown::document::TableContext,
    op: aimio_markdown::document::TableEdit,
) -> bool {
    let ok = with_editor(app, |editor| {
        editor.edit_table(ctx.block, ctx.row, ctx.col, op).is_ok()
    });
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

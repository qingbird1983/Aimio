//! 编辑页块级交互层（M2a）：交互态（UiState）维护与 `Scene.hits` 消费。
//! 代码卡/表格/源码框的按钮与横滚区全部来自基座 `Scene.hits`（`Action`/`ScrollRegion`），
//! 本模块只渲染透明可访问按钮/滚动代理并转发到模型事务，不自算块几何。

use std::collections::HashMap;
use std::time::Duration;

use aimio_markdown::document::{BlockId, BlockKind, DocPos, PlacePath};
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

/// 可折叠源码卡的媒体模型块（公式 / Mermaid / 独占图片）。
pub(crate) fn is_media_source_kind(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::MathBlock { .. } | BlockKind::Image { .. })
        || matches!(
            kind,
            BlockKind::CodeBlock { lang }
                if lang
                    .as_deref()
                    .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
        )
}

pub(crate) fn is_media_source_block(
    doc: &aimio_markdown::document::RichDoc,
    block: BlockId,
) -> bool {
    doc.find_block(block)
        .is_some_and(|block| is_media_source_kind(&block.kind))
}

/// 可折叠源码卡的块：媒体块（公式/图表/独占图片）+ HTML 属性块（块级源码）。
fn is_source_fold_block(doc: &aimio_markdown::document::RichDoc, block: BlockId) -> bool {
    doc.find_block(block).is_some_and(|block| {
        is_media_source_kind(&block.kind) || matches!(block.kind, BlockKind::HtmlBlock { .. })
    })
}

/// 每帧驱动全页唯一的源码卡展开进度（0..1000）：切换新块不共存，显式关闭保留渐退动画。
pub(crate) fn media_reveals(ui: &mut Ui<'_>, state: &mut RichEditorState) -> HashMap<BlockId, u16> {
    let fold_ids: Vec<BlockId> = state
        .editor
        .as_ref()
        .map(|editor| {
            editor
                .doc
                .blocks
                .iter()
                .filter(|block| {
                    is_media_source_kind(&block.kind)
                        || matches!(block.kind, BlockKind::HtmlBlock { .. })
                })
                .map(|block| block.id)
                .collect()
        })
        .unwrap_or_default();
    state.source_open = state.source_open.filter(|id| fold_ids.contains(id));
    state.source_fading = state
        .source_fading
        .filter(|id| fold_ids.contains(id) && Some(*id) != state.source_open);
    state
        .source_media
        .retain(|id, _| Some(*id) == state.source_open || Some(*id) == state.source_fading);
    let mut reveals = HashMap::new();
    let Some(active) = state.source_open.or(state.source_fading) else {
        return reveals;
    };
    let open = state.source_open.is_some();
    // 单一全页 key：切换目标保持展开进度，旧卡当帧消失（不两卡并存）。
    let progress = crate::ui::motion::fold(ui, "media-source", open);
    let reveal = (progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
    if reveal > 0 {
        reveals.insert(active, reveal);
    } else if !open {
        state.source_fading = None;
        state.source_media.remove(&active);
    }
    reveals
}

/// 键盘导航进入折叠媒体块时自动展开源码卡。
pub(crate) fn open_media_source_if_folded(app: &mut App, block: BlockId) {
    let open = app.rich_editor.editor.as_ref().is_some_and(|editor| {
        is_media_source_block(&editor.doc, block) && app.rich_editor.source_open != Some(block)
    });
    if open {
        app.rich_editor.source_fading = None;
        app.rich_editor.source_open = Some(block);
        app.rich_editor.source_media.retain(|id, _| *id == block);
        app.rich_editor.source_media.insert(block, Some(0));
    }
}

/// Esc 优先收起光标所在媒体块的源码卡并回焦；处理则返回 true。
pub(crate) fn escape_close_source(app: &mut App) -> bool {
    let source_block = app.rich_editor.editor.as_ref().and_then(|editor| {
        let block = editor.selection.caret.block;
        (app.rich_editor.source_open == Some(block) && is_source_fold_block(&editor.doc, block))
            .then_some(block)
    });
    let Some(block) = source_block else {
        return false;
    };
    close_source(app, block);
    app.rich_editor.refocus = true;
    true
}

/// 用上一帧排版与画布原点更新悬停块（媒体块按媒体序号；代码/表格整块）；变化返回 true。
pub(crate) fn refresh_hover(state: &mut RichEditorState, pointer: Option<(f32, f32)>) -> bool {
    let (next, next_media) = match (&state.laid, state.last_origin, pointer) {
        (Some(laid), Some(origin), Some(pointer)) => state
            .editor
            .as_ref()
            .map(|editor| {
                let point = Point::new(pointer.0 - origin.0, pointer.1 - origin.1);
                if let Some((id, media)) =
                    query::media_hover_at(laid, &editor.doc, point, state.col_w)
                {
                    (Some(id), Some(media))
                } else {
                    (
                        query::interactive_block_at_editing(laid, &editor.doc, point, state.col_w),
                        None,
                    )
                }
            })
            .unwrap_or((None, None)),
        _ => (None, None),
    };
    if next != state.hover || next_media != state.hover_media {
        // 媒体悬停只对编辑态布局生效；代码/表格保持旧口径。
        state.hover = next;
        state.hover_media = next_media;
        true
    } else {
        false
    }
}

/// 本帧交互态（传给基座排版与场景生成）。
pub(crate) fn ui_state(
    state: &RichEditorState,
    now: Duration,
    reveals: &HashMap<BlockId, u16>,
) -> UiState {
    let mut ui = UiState::default();
    for &id in &state.unwrapped {
        ui.block_mut(id).code_unwrapped = true;
    }
    for &id in &state.frontmatter_open {
        ui.block_mut(id).frontmatter_open = true;
    }
    if let Some(id) = state.hover {
        if let Some(media) = state.hover_media {
            // 媒体悬停走瞬时通道（不进排版缓存键，场景/覆盖层即时消费）。
            ui.media_hover = Some((id, media));
        } else {
            // 代码块 / 表格块悬停同样瞬时消费，不触发布局重排。
            ui.block_hover = Some(id);
        }
    }
    if let Some((id, kind)) = state.action_hover {
        match kind {
            ActionKind::MediaZoom | ActionKind::MediaSourceToggle | ActionKind::MediaLinkEdit => {
                ui.media_action_hover = Some((id, kind));
            }
            _ => ui.block_hover_action = Some((id, kind)),
        }
    }
    for (&id, &until) in &state.copied {
        if until > now {
            ui.block_mut(id).copied = true;
        }
    }
    let active_source = state
        .focused
        .then(|| {
            state
                .editor
                .as_ref()
                .map(|editor| editor.selection.caret.block)
        })
        .flatten();
    let editable_doc = state.editor.as_ref().map(|editor| &editor.doc);
    for (&id, &reveal) in reveals {
        if reveal > 0 {
            let target = state.source_media.get(&id).copied().flatten();
            let editable =
                editable_doc.is_some_and(|doc| super::source_card_editable(doc, id, target));
            let block = ui.block_mut(id);
            block.source_reveal = reveal;
            block.source_media = target;
            block.source_active = reveal >= 1000 && editable && active_source == Some(id);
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
    scene.hits.iter().any(|hit| {
        matches!(
            hit.payload,
            HitPayload::Action { .. } | HitPayload::ImageLinkEdit { .. }
        ) && hit.rect.contains(point)
    })
}

fn caret_in_block(app: &App, block: BlockId) -> bool {
    app.rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| editor.selection.caret.block == block)
}

pub(crate) fn close_source(app: &mut App, block: BlockId) {
    if app.rich_editor.source_open == Some(block) {
        app.rich_editor.source_open = None;
        app.rich_editor.source_fading = Some(block);
    }
    if caret_in_block(app, block) {
        let target = app.rich_editor.editor.as_ref().and_then(|editor| {
            app.rich_editor
                .laid
                .as_ref()
                .and_then(|laid| query::caret::leave_media_block(laid, &editor.doc, block))
        });
        if let (Some(target), Some(editor)) = (target, app.rich_editor.editor.as_mut()) {
            editor.select_caret(target);
        }
    }
    app.rich_editor.preferred_x = None;
}

/// 点击源码按钮：同目标再点收起；不同目标/块立即切换（全页只保留一个源码框，不共存）。
fn toggle_source(app: &mut App, block: BlockId, target: Option<u32>) {
    let same = app.rich_editor.source_open == Some(block)
        && app.rich_editor.source_media.get(&block).copied().flatten() == target;
    if same {
        close_source(app, block);
        return;
    }
    app.rich_editor.source_fading = None;
    app.rich_editor.source_open = Some(block);
    app.rich_editor.source_media.retain(|id, _| *id == block);
    app.rich_editor.source_media.insert(block, target);
    // 所有源码卡都可编辑：光标落到目标源码起点（HTML `<img>` 标签卡映射到整块 raw 的标签偏移）。
    let offset = app
        .rich_editor
        .laid
        .as_ref()
        .and_then(|laid| laid.blocks.iter().find(|item| item.id == block))
        .map_or(0, |item| match target {
            Some(index) => item
                .media
                .get(index as usize)
                .map_or(0, |slot| slot.source_offset),
            None => 0,
        });
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.select_caret(DocPos {
            block,
            path: PlacePath::Text,
            offset,
        });
    }
    app.rich_editor.preferred_x = None;
}

fn apply_action(
    app: &mut App,
    ui: &mut Ui<'_>,
    scene: &Scene,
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
        ActionKind::CodeCopy | ActionKind::TableCopy | ActionKind::MediaSourceCopy => {
            ui.copy_text(payload);
            app.rich_editor.copied.insert(scope, now + COPY_FEEDBACK);
            ui.request_repaint_after(COPY_FEEDBACK);
        }
        ActionKind::MediaSourceToggle => {
            let target = payload.parse::<u32>().ok();
            toggle_source(app, scope, target);
        }
        ActionKind::MediaSourceClose => close_source(app, scope),
        ActionKind::MediaZoom => {
            let index = payload.parse::<u32>().unwrap_or(0);
            crate::preview::lightbox::open_media_zoom(app, scene, scope, index);
        }
        ActionKind::MediaLinkEdit => {}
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
    let mut pending_link: Option<(DocPos, u32, String, String, cpui::Rect)> = None;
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
                ui.overlay(Place::At(x, y))
                    .style(Style::row().w(w).h(h))
                    .children(|ui| {
                        let aria = name.clone();
                        let resp = ui
                            .canvas(w, h)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label(aria)
                            .paint(|_| {});
                        if resp.hovered() {
                            hovered = true;
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if crate::ui::components::activated(ui, &resp) {
                            clicked = true;
                        }
                        ui.tooltip(&resp, name.as_str());
                    });
                if hovered {
                    next_hover = Some((*scope, *kind));
                }
                if clicked {
                    pending = Some((*kind, *scope, payload.clone()));
                }
            }
            HitPayload::ImageLinkEdit {
                pos,
                index,
                name,
                url,
            } => {
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let w = rect.width.max(1.0);
                let h = rect.height.max(1.0);
                if x < scroll_rect.x
                    || y < scroll_rect.y
                    || x + w > scroll_rect.right() + 0.5
                    || y + h > scroll_rect.bottom() + 0.5
                {
                    continue;
                }
                let label = hit
                    .a11y
                    .and_then(|index| scene.a11y.get(index))
                    .map(|node| node.name.clone())
                    .unwrap_or_default();
                let mut clicked = false;
                let mut hovered = false;
                ui.overlay(Place::At(x, y))
                    .style(Style::row().w(w).h(h))
                    .children(|ui| {
                        let aria = label.clone();
                        let resp = ui
                            .canvas(w, h)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label(aria)
                            .paint(|_| {});
                        if resp.hovered() {
                            hovered = true;
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if crate::ui::components::activated(ui, &resp) {
                            clicked = true;
                        }
                        ui.tooltip(&resp, label.as_str());
                    });
                if hovered {
                    next_hover = Some((pos.block, ActionKind::MediaLinkEdit));
                }
                if clicked {
                    pending_link = Some((
                        pos.clone(),
                        *index,
                        name.clone(),
                        url.clone(),
                        cpui::Rect::new(x, y, w, h),
                    ));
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
        Some(
            ActionKind::CodeLanguage
                | ActionKind::CalloutEdit
                | ActionKind::MediaZoom
                | ActionKind::MediaLinkEdit
        )
    );
    if let Some((pos, index, name, url, rect)) = pending_link {
        super::media_link::open(app, pos, index, name, url, rect);
    }
    if let Some((kind, scope, payload)) = pending {
        apply_action(app, ui, scene, kind, scope, payload, now);
        if !opens_panel {
            // 点击生效后才回焦（按下时不切焦点，避免滚动视口被回焦拉到顶部）。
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

//! 编辑页块级交互层（M2a）：交互态（UiState）维护与 `Scene.hits` 消费。
//! 代码卡/表格/源码框的按钮与横滚区全部来自基座 `Scene.hits`（`Action`/`ScrollRegion`），
//! 本模块只渲染透明可访问按钮/滚动代理并转发到模型事务，不自算块几何。

use std::collections::HashMap;
use std::time::Duration;

use aimio_markdown::document::{BlockId, BlockKind, DocPos, PlacePath};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use cpui::Ui;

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

/// 可折叠源码卡的媒体模型块（Mermaid / 独占图片；块公式改走公式浮层，无源码卡）。
pub(crate) fn is_media_source_kind(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Image { .. })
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

/// 可折叠源码卡的块：媒体块（公式/图表/独占图片）+ HTML 属性块 + 行内徽标/图片所在段落与表格。
fn is_source_fold_kind(kind: &BlockKind) -> bool {
    is_media_source_kind(kind)
        || matches!(
            kind,
            BlockKind::HtmlBlock { .. } | BlockKind::Paragraph | BlockKind::Table { .. }
        )
}

/// 源码卡媒体目标仍存在：HTML 块按 raw 中现存 `<img>` 序号，其它媒体按上一帧排版槽数。
fn source_target_valid(state: &RichEditorState, block: BlockId, target: u32) -> bool {
    let Some(editor) = state.editor.as_ref() else {
        return true;
    };
    let Some(source_block) = editor.doc.find_block(block) else {
        return false;
    };
    if let BlockKind::HtmlBlock { raw } = &source_block.kind {
        return aimio_markdown::document::html_image_tag_at(raw, target as usize).is_some();
    }
    state
        .laid
        .as_ref()
        .and_then(|laid| laid.blocks.iter().find(|item| item.id == block))
        .is_none_or(|laid_block| (target as usize) < laid_block.media.len())
}

/// 每帧驱动全页唯一的源码卡展开进度（0..1000）：切换新块不共存，显式关闭保留渐退动画。
pub(crate) fn media_reveals(
    ui: &mut Ui<'_>,
    state: &mut RichEditorState,
    display: &mut aimio_markdown::typeset::SourceDisplay,
) -> HashMap<BlockId, u16> {
    let fold_ids: Vec<BlockId> = state
        .editor
        .as_ref()
        .map(|editor| {
            editor
                .doc
                .blocks
                .iter()
                .filter(|block| is_source_fold_kind(&block.kind))
                .map(|block| block.id)
                .collect()
        })
        .unwrap_or_default();
    let previous_open = state.source_open;
    state.source_open = state.source_open.filter(|id| fold_ids.contains(id));
    if let Some(id) = previous_open
        && state.source_open != Some(id)
        && display.expanded == Some(id)
    {
        display.collapse();
    }
    state.source_fading = state
        .source_fading
        .filter(|id| fold_ids.contains(id) && Some(*id) != state.source_open);
    // 删除 HTML raw 内 `<img>` / 删掉行内媒体后，越界的 `source_media` 目标要清掉并结束展开，
    // 否则 `source_open` 仍指着已不存在的媒体槽（审计 36 Nice）。
    let invalid: Vec<BlockId> = state
        .source_media
        .iter()
        .filter_map(|(&id, target)| {
            target
                .filter(|index| !source_target_valid(state, id, *index))
                .map(|_| id)
        })
        .collect();
    for id in invalid {
        state.source_media.remove(&id);
        if state.source_open == Some(id) {
            state.source_open = None;
        }
        if display.expanded == Some(id) {
            display.collapse();
        }
        if state.source_fading == Some(id) {
            state.source_fading = None;
        }
    }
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

/// 键盘导航进入折叠媒体块时自动展开源码卡；进入折叠代码块时自动展开代码块。
pub(crate) fn open_media_source_if_folded(app: &mut App, block: BlockId) {
    if app.rich_editor.code_collapsed.remove(&block) {
        app.rich_editor.preferred_x = None;
        return;
    }
    let open = app.rich_editor.editor.as_ref().is_some_and(|editor| {
        is_media_source_block(&editor.doc, block) && app.rich_editor.source_open != Some(block)
    });
    if open {
        app.rich_editor.source_fading = None;
        app.rich_editor.source_open = Some(block);
        app.rich_editor.source_media.retain(|id, _| *id == block);
        app.rich_editor.source_media.insert(block, Some(0));
        app.display.expand(block);
    }
}

fn collapse_if_expanded(display: &mut aimio_markdown::typeset::SourceDisplay, block: BlockId) {
    if display.expanded == Some(block) {
        display.collapse();
    }
}

/// Esc 优先收起光标所在媒体块的源码卡并回焦；处理则返回 true。
pub(crate) fn escape_close_source(app: &mut App) -> bool {
    let source_block = app.rich_editor.editor.as_ref().and_then(|editor| {
        let block = editor.doc_selection().caret.block;
        (app.rich_editor.source_open == Some(block)
            && editor
                .doc
                .find_block(block)
                .is_some_and(|found| is_source_fold_kind(&found.kind)))
        .then_some(block)
    });
    let Some(block) = source_block else {
        return false;
    };
    close_source(app, block);
    app.rich_editor.refocus = true;
    true
}

/// 用上一帧排版与画布原点更新悬停块（媒体块按媒体序号；代码/表格整块；语言名胶囊单独命中）。
pub(crate) fn refresh_hover(state: &mut RichEditorState, pointer: Option<(f32, f32)>) -> bool {
    let (next, next_media, next_lang) = match (&state.laid, state.last_origin, pointer) {
        (Some(laid), Some(origin), Some(pointer)) => {
            let point = Point::new(pointer.0 - origin.0, pointer.1 - origin.1);
            let lang = query::language_hover_at(laid, point);
            state
                .editor
                .as_ref()
                .map(|editor| {
                    if let Some((id, media)) =
                        query::media_hover_at(laid, &editor.doc, point, state.col_w)
                    {
                        (Some(id), Some(media), lang)
                    } else {
                        (
                            query::interactive_block_at_editing(
                                laid,
                                &editor.doc,
                                point,
                                state.col_w,
                            ),
                            None,
                            lang,
                        )
                    }
                })
                .unwrap_or((None, None, lang))
        }
        _ => (None, None, None),
    };
    if next != state.hover || next_media != state.hover_media || next_lang != state.lang_hover {
        // 媒体悬停只对编辑态布局生效；代码/表格保持旧口径。
        state.hover = next;
        state.hover_media = next_media;
        state.lang_hover = next_lang;
        true
    } else {
        false
    }
}

/// 代码家族卡片折叠进度：统一 `motion::fold`（每块独立 key）驱动，进 `UiState.code_folded`。
pub(crate) fn code_fold_progress(
    ui: &mut Ui<'_>,
    state: &RichEditorState,
) -> std::collections::HashMap<BlockId, u16> {
    let mut ids = state.code_collapsed.clone();
    if let Some(laid) = &state.laid {
        for block in &laid.blocks {
            if block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::CodeFold)
            {
                ids.insert(block.id);
            }
        }
    }
    let mut folded = std::collections::HashMap::new();
    for id in ids {
        let open = !state.code_collapsed.contains(&id);
        let progress = crate::ui::motion::fold(ui, ("code-fold", id), open);
        let open_q = (progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
        let fold_q = 1000 - open_q;
        if fold_q > 0 {
            folded.insert(id, fold_q);
        }
    }
    folded
}

/// 本帧交互态（传给基座排版与场景生成）。
pub(crate) fn ui_state(
    state: &RichEditorState,
    now: Duration,
    reveals: &HashMap<BlockId, u16>,
    code_folds: &HashMap<BlockId, u16>,
) -> UiState {
    let mut ui = UiState::default();
    for &id in &state.unwrapped {
        ui.block_mut(id).code_unwrapped = true;
    }
    for (&id, &folded) in code_folds {
        let block = ui.block_mut(id);
        block.code_folded = folded;
        block.code_collapsed = state.code_collapsed.contains(&id);
    }
    for &id in &state.frontmatter_open {
        ui.block_mut(id).frontmatter_open = true;
    }
    for &id in &state.callout_toggled {
        ui.block_mut(id).callout_toggled = true;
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
    if let Some(id) = state.lang_hover {
        ui.lang_hover = Some(id);
    }
    if let Some((id, kind)) = state.action_hover {
        match kind {
            ActionKind::MediaZoom => {
                ui.media_action_hover = Some((id, kind));
            }
            ActionKind::MediaSourceToggle => {
                ui.media_action_hover = Some((id, kind));
                ui.block_hover_action = Some((id, kind));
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
                .map(|editor| editor.doc_selection().caret.block)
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

/// 指针是否落在块级操作按钮 / 可编辑链接命中上（点击不落光标/不选词，由 overlay 消费）。
pub(crate) fn point_on_action(scene: &Scene, point: Point) -> bool {
    scene
        .hits
        .iter()
        .any(|hit| hit.rect.contains(point) && matches!(&hit.payload, HitPayload::Action { .. }))
}

fn caret_in_block(app: &App, block: BlockId) -> bool {
    app.rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| editor.doc_selection().caret.block == block)
}

pub(crate) fn close_source(app: &mut App, block: BlockId) {
    let was_open = app.rich_editor.source_open == Some(block);
    if was_open {
        app.rich_editor.source_open = None;
        app.rich_editor.source_fading = Some(block);
    }
    collapse_if_expanded(&mut app.display, block);
    // 只有可编辑源码卡且源码卡处于激活态（聚焦、光标在块内）才把光标移出块；
    // 只读徽标/图片/表格卡收起必须保持原光标/选区（审计 36 Should 14）。
    let editable = was_open
        && app.rich_editor.editor.as_ref().is_some_and(|editor| {
            let target = app.rich_editor.source_media.get(&block).copied().flatten();
            super::source_card_editable(&editor.doc, block, target)
        });
    if editable && app.rich_editor.focused && caret_in_block(app, block) {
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
    app.display.expand(block);
    // 可编辑源码槽（HTML `<img>` 标签映射整块 raw）光标落到源码起点；只读槽（行内徽标/图片）不落光标。
    let target_slot = app
        .rich_editor
        .laid
        .as_ref()
        .and_then(|laid| laid.blocks.iter().find(|item| item.id == block))
        .and_then(|item| match target {
            Some(index) => item.media.get(index as usize),
            None => None,
        })
        .map(|slot| (slot.source_editable, slot.source_offset));
    let editable = target_slot.is_none_or(|(editable, _)| editable);
    if editable && let Some(editor) = app.rich_editor.editor.as_mut() {
        let offset = target_slot.map_or(0, |(_, offset)| offset);
        editor.select_caret(DocPos {
            block,
            path: PlacePath::Text,
            offset,
        });
    }
    app.rich_editor.preferred_x = None;
}

pub(super) fn apply_action(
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
        ActionKind::CodeFold => {
            let collapsing = if app.rich_editor.code_collapsed.remove(&scope) {
                false
            } else {
                app.rich_editor.code_collapsed.insert(scope);
                true
            };
            if collapsing {
                // Mermaid 折叠时一并收起已展开的源码卡，保持只留顶栏一条。
                if app
                    .rich_editor
                    .editor
                    .as_ref()
                    .is_some_and(|editor| is_media_source_block(&editor.doc, scope))
                {
                    if app.rich_editor.source_open == Some(scope) {
                        app.rich_editor.source_open = None;
                    }
                    collapse_if_expanded(&mut app.display, scope);
                    app.rich_editor.source_fading = None;
                    app.rich_editor.source_media.remove(&scope);
                }
                if caret_in_block(app, scope) {
                    let target = {
                        let laid = app.rich_editor.laid.as_ref();
                        let editor = app.rich_editor.editor.as_ref();
                        laid.zip(editor).and_then(|(laid, editor)| {
                            query::caret::leave_media_block(laid, &editor.doc, scope)
                        })
                    };
                    if let (Some(target), Some(editor)) = (target, app.rich_editor.editor.as_mut())
                    {
                        editor.select_caret(target);
                    }
                    app.rich_editor.preferred_x = None;
                }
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
        ActionKind::MediaZoom | ActionKind::CodeZoom => {
            let index = payload.parse::<u32>().unwrap_or(0);
            crate::preview::lightbox::open_media_zoom(app, scene, scope, index);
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
            if app.rich_editor.frontmatter_open.remove(&scope) {
                collapse_if_expanded(&mut app.display, scope);
            } else {
                app.rich_editor.frontmatter_open.insert(scope);
                app.display.expand(scope);
            }
        }
        ActionKind::CalloutFold => {
            if !app.rich_editor.callout_toggled.remove(&scope) {
                app.rich_editor.callout_toggled.insert(scope);
            }
        }
        ActionKind::CalloutEdit => {
            super::callout_bar::open(app, scope);
        }
    }
    ui.request_repaint();
}

/// 右键上下文缓存：表格单元格（禁用态/执行走核心 `TableContext::can`/`edit_table`）
/// 与 callout 顶层块（头面板入口）。
pub(crate) fn open_context(app: &mut App) {
    let (table, callout) = match app.rich_editor.editor.as_ref() {
        Some(editor) => (
            aimio_markdown::document::table_context(&editor.doc, &editor.doc_selection().caret),
            callout_block(&editor.doc, &editor.doc_selection().caret),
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

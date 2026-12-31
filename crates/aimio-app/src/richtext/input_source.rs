//! 统一块级源码卡焦点：键鼠/IME 直接编辑 `App.text`（整篇源文本唯一真源），
//! 只把块源区间内的改动经 `TextDoc::apply` 提交，再重建派生 `RichDoc` 并保留块身份。

use std::ops::Range;

use aimio_editor::TextEdit;
use aimio_markdown::document::{BlockId, BlockKind, EditKind, PlacePath, SourceSelection};

use crate::app::App;

pub(crate) use aimio_editor::normalize_newlines;

/// 当前源码卡是否有焦点（键鼠导航/叠层走源码卡坐标）。
pub(crate) fn has_focus(app: &App) -> bool {
    app.rich_editor.source_focus.is_some()
}

/// 当前是否有直接写 `TextDoc` 的编辑目标：源码卡焦点，或模型光标停在源码型块
/// （如 HTML 渲染表格文字原地编辑）的源字节选区。
pub(crate) fn has_edit_target(app: &App) -> bool {
    active_target(app).is_some()
}

/// 块当前源字节范围（编辑后实时从派生文档读取，避免用上一帧布局的旧范围）。
pub(crate) fn block_range(app: &App, block: BlockId) -> Option<Range<usize>> {
    app.rich_editor
        .editor
        .as_ref()?
        .doc
        .find_block(block)
        .map(|item| item.source.clone())
}

/// 当前卡内选区（已钳制到块源范围）。
pub(crate) fn selection(app: &App) -> Option<(BlockId, Range<usize>, SourceSelection)> {
    let block = app.rich_editor.source_focus?;
    let range = block_range(app, block)?;
    let selection =
        aimio_editor::clamp_selection(app.text.text(), range.clone(), app.text.selection());
    Some((block, range, selection))
}

fn is_model_source_block(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::HtmlBlock { .. }
            | BlockKind::Image { .. }
            | BlockKind::Frontmatter { .. }
            | BlockKind::Raw { .. }
            | BlockKind::Definition { .. }
    )
}

/// 当前直接写 `TextDoc` 的目标（块、块源范围、钳制后的选区）：
/// 源码卡焦点优先；否则模型光标落在源码型块 `PlacePath::Text` 时按模型规范选区换算。
pub(crate) fn active_target(app: &App) -> Option<(BlockId, Range<usize>, SourceSelection)> {
    if let Some(target) = selection(app) {
        return Some(target);
    }
    let editor = app.rich_editor.editor.as_ref()?;
    let pos = editor.doc_selection().caret;
    if pos.path != PlacePath::Text {
        return None;
    }
    let block = editor.doc.find_block(pos.block)?;
    if !is_model_source_block(&block.kind) {
        return None;
    }
    let range = block.source.clone();
    let selection = aimio_editor::clamp_selection(app.text.text(), range.clone(), editor.selection);
    Some((block.id, range, selection))
}

/// 进入源码卡焦点：点击/拖选起点直接写整篇源字节选区（不落模型光标）。
pub(crate) fn focus_card(app: &mut App, block: BlockId, source: usize, extend: bool) {
    let Some(range) = block_range(app, block) else {
        return;
    };
    app.rich_editor.source_focus = Some(block);
    app.rich_editor.dragging = None;
    app.rich_editor.source_drag_anchor = None;
    app.rich_editor.source_drag_origin = None;
    app.rich_editor.preferred_x = None;
    let selection = if extend {
        SourceSelection::new(app.text.selection().caret, source)
    } else {
        SourceSelection::caret(source)
    };
    set_selection(app, range, selection);
}

/// 清除源码卡焦点（离开卡/收起卡/点击正文）。
pub(crate) fn clear_focus(app: &mut App) {
    app.rich_editor.source_focus = None;
    app.rich_editor.source_drag_anchor = None;
    app.rich_editor.source_drag_origin = None;
}

pub(crate) fn set_selection(app: &mut App, range: Range<usize>, selection: SourceSelection) {
    let clamped = aimio_editor::clamp_selection(app.text.text(), range, selection);
    app.text.set_selection(clamped);
    // 源码卡焦点由 `App.text` 选区承载；保留模型选区不被打开/关闭源码卡改写。
}

/// 模型选区变更后同步到 `App.text`（保持统一源字节选区）。
pub(crate) fn sync_selection_from_editor(app: &mut App) {
    if let Some(selection) = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| editor.selection)
    {
        app.text.set_selection(selection);
    }
}

/// 源码卡焦点提交后的派生文档同步：重建 `RichDoc` 并保留顶层块身份，不触发 `RichEditor` 导出回写。
fn commit(app: &mut App, edit: TextEdit) -> bool {
    let range = edit.range.clone();
    let inserted = edit.insert.len();
    if !app.text.apply(edit) {
        return false;
    }
    app.display.shift_edits(range, inserted);
    sync_derived_doc(app);
    true
}

pub(crate) fn sync_derived_doc(app: &mut App) {
    let text = app.text.text().to_owned();
    let selection = app.text.selection();
    let Some(previous) = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| editor.doc.clone())
    else {
        return;
    };
    let (start, old_end, new_end) = aimio_editor::diff_bounds(&previous.source, &text);
    let plan =
        aimio_markdown::document::plan_reparse(&previous, start..old_end, &text[start..new_end]);
    let Ok(doc) = aimio_markdown::document::reparse_blocks(&previous, &text, &plan) else {
        return;
    };
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.adopt_doc(doc, selection);
    }
    app.rich_editor.synced_text = text;
    app.rich_editor.live_prefix = false;
    app.rich_editor.rebuild_aria_value();
    app.sync_editor_snapshot();
    app.editor_mutated = true;
    app.rich_editor.follow = true;
    app.rich_editor.preferred_x = None;
    let valid = app.display.expanded.is_some_and(|id| {
        app.rich_editor
            .editor
            .as_ref()
            .is_some_and(|editor| editor.doc.find_block(id).is_some())
    });
    if app.display.expanded.is_some() && !valid {
        app.display.collapse();
        app.rich_editor.source_focus = None;
    }
}

fn edit_in_focus(
    app: &mut App,
    build: impl FnOnce(&str, Range<usize>, SourceSelection) -> Option<TextEdit>,
) -> bool {
    let Some((_, range, selection)) = active_target(app) else {
        return false;
    };
    let Some(edit) = build(app.text.text(), range, selection) else {
        return false;
    };
    commit(app, edit)
}

pub(crate) fn insert(app: &mut App, raw: &str, kind: EditKind) -> bool {
    edit_in_focus(app, |text, range, selection| {
        aimio_editor::insert_edit(text, range, selection, raw, kind)
    })
}

pub(crate) fn backspace(app: &mut App) -> bool {
    edit_in_focus(app, aimio_editor::backspace_edit)
}

pub(crate) fn delete(app: &mut App) -> bool {
    edit_in_focus(app, aimio_editor::delete_edit)
}

pub(crate) fn delete_selection(app: &mut App, kind: EditKind) -> bool {
    edit_in_focus(app, |text, range, selection| {
        aimio_editor::delete_selection_edit(text, range, selection, kind)
    })
}

pub(crate) fn move_horizontal(app: &mut App, forward: bool, extend: bool) -> bool {
    let Some((_, range, selection)) = selection(app) else {
        return false;
    };
    let next =
        aimio_editor::move_horizontal(app.text.text(), range.clone(), selection, forward, extend);
    set_selection(app, range, next);
    true
}

pub(crate) fn move_line_edge(app: &mut App, end: bool, extend: bool) -> bool {
    let Some((_, range, selection)) = selection(app) else {
        return false;
    };
    let line = app.text.logical_line(selection.caret);
    let next =
        aimio_editor::move_line_edge(app.text.text(), range.clone(), selection, line, end, extend);
    set_selection(app, range, next);
    true
}

pub(crate) fn select_all(app: &mut App) -> bool {
    let Some((_, range, _)) = selection(app) else {
        return false;
    };
    set_selection(
        app,
        range.clone(),
        SourceSelection::new(range.start, range.end),
    );
    true
}

pub(crate) fn select_word(app: &mut App, source: usize) -> bool {
    let Some((_, range, _)) = selection(app) else {
        return false;
    };
    let selection = aimio_editor::word_selection(app.text.text(), range.clone(), source);
    set_selection(app, range, selection);
    true
}

pub(crate) fn undo(app: &mut App) -> bool {
    if !has_edit_target(app) || !app.text.can_undo() {
        return false;
    }
    let before = app.text.text().to_owned();
    if app.text.undo().is_none() {
        return false;
    }
    app.shift_pins_after(&before);
    sync_derived_doc(app);
    true
}

pub(crate) fn redo(app: &mut App) -> bool {
    if !has_edit_target(app) || !app.text.can_redo() {
        return false;
    }
    let before = app.text.text().to_owned();
    if app.text.redo().is_none() {
        return false;
    }
    app.shift_pins_after(&before);
    sync_derived_doc(app);
    true
}

/// 选区原文（供源码卡内复制/剪切；空选区返回空串）。
pub(crate) fn selected_text(app: &App) -> String {
    let Some((_, _, selection)) = active_target(app) else {
        return String::new();
    };
    app.text.text()[selection.range()].to_owned()
}

//! 编辑页剪贴板（W4）：复制走模型 `selection_markdown`（marks/块前缀/整表 GFM/单元格 TSV）；
//! 粘贴优先结构化 Markdown/TSV（`paste_markdown`），失败或非结构化回退纯文本 `paste`；
//! 源码框内粘贴统一走 `source_insert` 修右键粘贴缺陷。

use aimio_richtext::{EditKind, looks_structured_markdown};
use cpui::Ui;

use crate::app::App;

use super::command::with_editor;
use super::input_source::{normalize_newlines, source_insert};

fn caret_in_source(app: &App) -> bool {
    let state = &app.rich_editor;
    let Some(editor) = state.editor.as_ref() else {
        return false;
    };
    super::geometry::find_display_block(state, &editor.selection.caret)
        .and_then(|index| state.blocks.get(index))
        .is_some_and(|block| block.kind.is_source())
}

/// 粘贴剪贴板文本：`plain` 强制纯文本；否则源码框走源字符串插入、普通位置先试结构化解析再回退。
pub(crate) fn paste_clipboard(app: &mut App, raw: &str, plain: bool) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    if caret_in_source(app) {
        let ok = source_insert(app, &text, EditKind::Paste);
        if ok {
            app.rich_editor.follow = true;
        }
        return ok;
    }
    let structured = !plain && looks_structured_markdown(&text);
    let ok = with_editor(app, |editor| {
        if structured && editor.paste_markdown(&text).is_ok() {
            return true;
        }
        editor.paste(&text).is_ok()
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

/// 复制/剪切选区（Markdown 序列化；剪切成功后删除选区，源码框内走源字符串删除）。
pub(crate) fn copy_selection(app: &mut App, ui: &mut Ui<'_>, cut: bool) -> bool {
    let text = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| aimio_richtext::selection_markdown(&editor.doc, &editor.selection))
        .unwrap_or_default();
    if text.is_empty() {
        return false;
    }
    ui.copy_text(text);
    if !cut {
        return false;
    }
    if let Some(ok) = super::input_source::source_cut_selection(app) {
        return ok;
    }
    with_editor(app, |editor| {
        editor.delete_selection(EditKind::Deleting).is_ok()
    })
}

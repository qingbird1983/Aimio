//! 编辑页剪贴板：复制走模型 `selection_markdown`；粘贴优先结构化 Markdown（失败回退纯文本）；
//! 源码卡焦点时直接读写 `App.text` 的块源字节选区，只读属性块禁止剪切/粘贴修改。

use aimio_markdown::document::{EditKind, looks_structured_markdown};
use aimio_markdown::query;
use cpui::Ui;

use crate::app::App;

use super::command::with_editor;
use super::input_source::{self, normalize_newlines};

fn can_edit_selection(app: &App) -> bool {
    app.rich_editor.editor.as_ref().is_some_and(|editor| {
        query::caret::editable_selection(&editor.doc, &editor.doc_selection())
    })
}

/// 粘贴剪贴板文本：`plain` 强制纯文本；源码卡走 `TextDoc` 源区间插入、正文先试结构化解析再回退。
pub(crate) fn paste_clipboard(app: &mut App, raw: &str, plain: bool) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    if input_source::has_edit_target(app) {
        let ok = input_source::insert(app, &text, EditKind::Paste);
        if ok {
            app.rich_editor.follow = true;
        }
        return ok;
    }
    if !can_edit_selection(app) {
        return false;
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

/// 复制/剪切选区（Markdown 序列化；源码卡焦点时复制原文并直接删 `TextDoc` 选区）。
pub(crate) fn copy_selection(app: &mut App, ui: &mut Ui<'_>, cut: bool) -> bool {
    if input_source::has_edit_target(app) {
        let text = input_source::selected_text(app);
        if !text.is_empty() {
            ui.copy_text(text);
        }
        if !cut {
            return false;
        }
        let changed = input_source::delete_selection(app, EditKind::Deleting);
        if changed {
            app.rich_editor.follow = true;
            app.rich_editor.preferred_x = None;
        }
        return changed;
    }
    let text = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| {
            aimio_markdown::document::selection_markdown(&editor.doc, &editor.doc_selection())
        })
        .unwrap_or_default();
    if text.is_empty() {
        return false;
    }
    ui.copy_text(text);
    if !cut {
        return false;
    }
    if !can_edit_selection(app) {
        return false;
    }
    with_editor(app, |editor| {
        editor.delete_selection(EditKind::Deleting).is_ok()
    })
}

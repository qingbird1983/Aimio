//! 编辑页公式/图表源码框文本输入与删除：纯计算在 `aimio-editor::source_box`，
//! 这里解析当前源码框上下文并执行 `RichEditor::edit_source_block` 事务（可撤销）。

use aimio_editor::SourceContext;
use aimio_markdown::document::EditKind;

use crate::app::App;

use super::command::with_editor;

pub(crate) use aimio_editor::normalize_newlines;

/// 当前光标所在的源码框上下文（Mermaid 代码块 / 图片 / HTML 等源码块；块公式走浮层）。
fn source_ctx(app: &App) -> Option<SourceContext> {
    aimio_editor::source_context(app.rich_editor.editor.as_ref()?)
}

pub(crate) fn caret_in_source(app: &App) -> bool {
    source_ctx(app).is_some()
}

fn source_apply(
    app: &mut App,
    ctx: &SourceContext,
    text: &str,
    caret: usize,
    kind: EditKind,
) -> bool {
    let ok = with_editor(app, |editor| {
        editor
            .edit_source_block(ctx.block, text, caret, kind)
            .is_ok()
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

pub(crate) fn source_insert(app: &mut App, raw: &str, kind: EditKind) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    let Some((next, caret)) = aimio_editor::source_insert(&ctx, raw) else {
        return false;
    };
    source_apply(app, &ctx, &next, caret, kind)
}

pub(crate) fn source_backspace(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    let Some((next, caret)) = aimio_editor::source_backspace(&ctx) else {
        return false;
    };
    source_apply(app, &ctx, &next, caret, EditKind::Deleting)
}

pub(crate) fn source_delete(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    let Some((next, caret)) = aimio_editor::source_delete(&ctx) else {
        return false;
    };
    source_apply(app, &ctx, &next, caret, EditKind::Deleting)
}

/// 源码框内剪切选区（无选区返回 None，交普通剪贴板路径处理）。
pub(crate) fn source_cut_selection(app: &mut App) -> Option<bool> {
    let ctx = source_ctx(app)?;
    let (next, caret) = aimio_editor::source_cut_selection(&ctx)?;
    Some(source_apply(app, &ctx, &next, caret, EditKind::Deleting))
}

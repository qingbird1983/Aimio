//! 编辑页命令（第一轮基础文本）：格式快捷键/块转换/插入走 `RichEditor` 模型事务；
//! 链接/查找替换等属性块或高级面板暂提示后期实现，不再依赖自造渲染层。

use aimio_i18n::t;
use aimio_markdown::document::{BlockTarget, FormatMark, RichEditor};
use aimio_markdown::query;

use crate::app::App;

pub(crate) fn with_editor(app: &mut App, action: impl FnOnce(&mut RichEditor) -> bool) -> bool {
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return false;
    };
    action(editor)
}

pub(crate) fn after_edit(app: &mut App, changed: bool) {
    if changed {
        app.sync_rich_to_app();
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
}

pub(crate) fn toast_unsupported(app: &mut App) {
    app.message = Some(t!("richtext-edit-unsupported").to_string());
}

fn can_edit_selection(app: &App) -> bool {
    app.rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| query::caret::editable_selection(&editor.doc, &editor.selection))
}

pub(crate) fn apply_format(app: &mut App, mark: FormatMark) -> bool {
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
    let outcome = app.rich_editor.editor.as_mut().map(|editor| {
        if editor.selection.is_empty() {
            editor.toggle_pending(mark);
            Ok(false)
        } else {
            editor.toggle_format(mark).map(|()| true)
        }
    });
    match outcome {
        Some(Ok(changed)) => {
            after_edit(app, changed);
            true
        }
        Some(Err(_)) => {
            toast_unsupported(app);
            false
        }
        None => false,
    }
}

/// 格式快捷键入口：仅编辑页聚焦时生效（源码编辑器走原包裹逻辑）。
pub(crate) fn toggle_format_shortcut(app: &mut App, mark: FormatMark) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let _ = apply_format(app, mark);
}

/// 块转换快捷键入口：仅编辑页聚焦时生效（默认未绑定，可在设置页录制）。
pub(crate) fn convert_block_shortcut(app: &mut App, target: BlockTarget) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let _ = run_block_target(app, target);
}

pub(crate) fn run_block_target(app: &mut App, target: BlockTarget) -> bool {
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
    let ok = with_editor(app, |editor| editor.set_block_kind(target, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 插入新块（表格/代码块/公式块/提示块/分隔线/图片；空选区/选区清理由核心事务）。
pub(crate) fn run_insert(app: &mut App, block: aimio_markdown::document::InsertBlock) -> bool {
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
    let ok = with_editor(app, |editor| editor.insert_block(block, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 链接面板快捷键入口（编辑页聚焦时打开顶部链接条；上下文校验在核心）。
pub(crate) fn open_link_shortcut(app: &mut App) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    super::links::open_panel(app);
}

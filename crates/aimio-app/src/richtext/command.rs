//! 编辑页命令（第一轮基础文本）：格式快捷键/块转换/插入走 `RichEditor` 模型事务；
//! 链接/查找替换等属性块或高级面板暂提示后期实现，不再依赖自造渲染层。

use aimio_i18n::t;
use aimio_markdown::query;
use aimio_richtext::{BlockTarget, FormatMark, RichEditor};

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

pub(crate) fn unsupported_shortcut(app: &mut App) {
    // 仅编辑页聚焦时提示，避免影响源码编辑器快捷键。
    if app.is_editing_page() && app.rich_editor.focused {
        toast_unsupported(app);
    }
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

/// 链接编辑第一轮暂不支持（属性块编辑后期重新设计）。
pub(crate) fn open_link_shortcut(app: &mut App) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    toast_unsupported(app);
}

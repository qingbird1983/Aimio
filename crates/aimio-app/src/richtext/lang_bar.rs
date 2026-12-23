//! 编辑页代码块语言顶部条（M1c 右键菜单入口）：输入围栏语言，经
//! `RichEditor::set_code_language` 事务写入（一步撤销）。

use aimio_i18n::t;
use aimio_markdown::document::BlockId;
use cpui::Ui;

use crate::app::App;

use super::bar::{finish_overlay_bar, overlay_input_bar};

pub(crate) struct LangEdit {
    pub(crate) block: BlockId,
    pub(crate) value: String,
    pub(crate) focus: bool,
}

/// 打开代码语言顶部条（清掉其它持续面板与 pending）。
pub(crate) fn open(app: &mut App, block: BlockId, value: String) {
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.link_edit = None;
    app.rich_editor.image_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.callout_edit = None;
    app.rich_editor.focused = false;
    app.rich_editor.lang_edit = Some(LangEdit {
        block,
        value,
        focus: true,
    });
}

/// 编辑页顶部代码语言输入条（每帧在编辑滚动区之前渲染）。
pub(crate) fn render_bar(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.lang_edit.take() else {
        return;
    };
    let take_focus = edit.focus;
    edit.focus = false;
    let label = t!("richtext-code-language-label");
    let (submit, cancel) = overlay_input_bar(
        ui,
        &mut edit.value,
        label,
        t!("richtext-code-language-placeholder"),
        t!("richtext-link-apply"),
        t!("workspace-cancel"),
        take_focus,
        |_| {},
    );
    let block = edit.block;
    let closed = finish_overlay_bar(app, submit, cancel, |editor| {
        editor
            .set_code_language(block, Some(edit.value.as_str()))
            .is_ok()
    });
    if closed {
        return;
    }
    edit.focus = true;
    app.rich_editor.lang_edit = Some(edit);
}

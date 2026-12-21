//! 编辑页代码块语言顶部条（M1c 右键菜单入口）：输入围栏语言，经
//! `RichEditor::set_code_language` 事务写入（一步撤销）。

use aimio_i18n::t;
use aimio_richtext::BlockId;
use cpui::{Key, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported, with_editor};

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
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let take_focus = edit.focus;
    edit.focus = false;
    let label = t!("richtext-code-language-label");
    let placeholder = t!("richtext-code-language-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    ui.flow()
        .w_fill()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let mut input = ui
                .text_input(&mut edit.value)
                .placeholder(placeholder)
                .aria_label(label)
                .w(200);
            if take_focus {
                input = input.autofocus();
            }
            if input.submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.clear_pending();
        }
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let block = edit.block;
        let ok = with_editor(app, |editor| {
            editor
                .set_code_language(block, Some(edit.value.as_str()))
                .is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.focus = true;
    }
    app.rich_editor.lang_edit = Some(edit);
}

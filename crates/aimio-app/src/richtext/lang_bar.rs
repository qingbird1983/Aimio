//! 编辑页代码块语言锚定浮层（M1c 右键菜单入口 / Q-201-A）：输入围栏语言，经
//! `EditPlanner::set_code_language` 事务写入（一步撤销）；由统一锚定输入浮层宿主承载。

use aimio_i18n::t;
use aimio_markdown::document::BlockId;
use cpui::{Rect, Ui};

use crate::app::App;
use crate::ui::anchor_overlay::{self, OverlayOutcome};

use super::bar::{cancel_apply_row, finish_overlay_bar, labeled_field};

const LANGUAGE_PANEL_WIDTH: f32 = 320.0;

pub(crate) struct LangEdit {
    pub(crate) block: BlockId,
    pub(crate) value: String,
    pub(crate) focus: bool,
}

/// 打开代码语言面板（清掉其它持续面板与 pending）。
pub(crate) fn open(app: &mut App, block: BlockId, value: String) {
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.link_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.callout_edit = None;
    app.rich_editor.focused = false;
    app.rich_editor.lang_edit = Some(LangEdit {
        block,
        value,
        focus: true,
    });
}

/// 绘制代码语言锚定浮层（在正文画布之后，不占正文流）。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>, anchor: Rect, progress: f32) {
    let Some(mut edit) = app.rich_editor.lang_edit.take() else {
        return;
    };
    let take_focus = edit.focus;
    edit.focus = false;
    let label = t!("richtext-code-language-label");
    let placeholder = t!("richtext-code-language-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    let mut submit = false;
    let mut cancel = false;
    let outcome = anchor_overlay::show(ui, anchor, LANGUAGE_PANEL_WIDTH, progress, |ui| {
        submit = labeled_field(ui, label, &mut edit.value, placeholder, take_focus);
        let (apply, cancel_clicked) = cancel_apply_row(ui, cancel_label, apply_label);
        submit |= apply;
        cancel |= cancel_clicked;
    });
    cancel |= matches!(outcome, OverlayOutcome::Dismissed);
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

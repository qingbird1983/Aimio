//! 编辑页 callout 头部面板（M2b / Q-201-A 锚定浮层）：类型（无/5 种）+ 标题；经核心
//! `parse_head` 回显、`RichEditor::set_callout_head` 写入（一步撤销）。无类型应用即转为普通引用。
//! 面板由统一锚定输入浮层宿主承载，不再占正文流。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, BlockKind, CalloutKind, parse_head};
use cpui::{Rect, Ui};

use crate::app::App;
use crate::ui::anchor_overlay::{self, OverlayOutcome};
use crate::ui::input::TextField;

use super::bar::{cancel_apply_row, finish_overlay_bar};

const CALLOUT_PANEL_WIDTH: f32 = 360.0;

pub(crate) struct CalloutEdit {
    pub(crate) block: BlockId,
    pub(crate) kind: Option<CalloutKind>,
    pub(crate) title: String,
    pub(crate) focus: bool,
}

fn kind_label(kind: CalloutKind) -> String {
    match kind {
        CalloutKind::Note => t!("richtext-callout-note").to_string(),
        CalloutKind::Tip => t!("richtext-callout-tip").to_string(),
        CalloutKind::Important => t!("richtext-callout-important").to_string(),
        CalloutKind::Warning => t!("richtext-callout-warning").to_string(),
        CalloutKind::Caution => t!("richtext-callout-caution").to_string(),
    }
}

/// 打开 callout 头部面板（回显类型/标题；清掉其它持续面板与 pending）。
pub(crate) fn open(app: &mut App, block: BlockId) {
    let parsed = app.rich_editor.editor.as_ref().and_then(|editor| {
        let rich = editor.doc.find_block(block)?;
        let BlockKind::Blockquote {
            callout: Some(head),
        } = &rich.kind
        else {
            return None;
        };
        Some(parse_head(&head.raw).unwrap_or((CalloutKind::Note, Some(head.raw.trim().to_owned()))))
    });
    let Some((kind, title)) = parsed else {
        return;
    };
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.link_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.lang_edit = None;
    app.rich_editor.focused = false;
    app.rich_editor.callout_edit = Some(CalloutEdit {
        block,
        kind: Some(kind),
        title: title.unwrap_or_default(),
        focus: true,
    });
}

/// 绘制 callout 头部锚定浮层（在正文画布之后，不占正文流）。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>, anchor: Rect, progress: f32) {
    let Some(mut edit) = app.rich_editor.callout_edit.take() else {
        return;
    };
    let take_focus = edit.focus;
    edit.focus = false;
    let label = t!("richtext-callout-label");
    let placeholder = t!("richtext-callout-title-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    let options: Vec<(Option<CalloutKind>, String)> =
        std::iter::once((None, t!("richtext-callout-none").to_string()))
            .chain(
                CalloutKind::ALL
                    .into_iter()
                    .map(|kind| (Some(kind), kind_label(kind))),
            )
            .collect();
    let mut submit = false;
    let mut cancel = false;
    let outcome = anchor_overlay::show(ui, anchor, CALLOUT_PANEL_WIDTH, progress, |ui| {
        ui.text(label).muted();
        ui.flow().w_fill().gap(6).children(|ui| {
            for (kind, text) in &options {
                let button = ui.button(text.as_str()).small();
                let button = if edit.kind == *kind {
                    button
                } else {
                    button.ghost()
                };
                if button.clicked() {
                    edit.kind = *kind;
                }
            }
        });
        let mut input = TextField::new(&mut edit.title)
            .placeholder(placeholder)
            .aria_label(label)
            .w_fill();
        if take_focus {
            input = input.autofocus();
        }
        if ui.add(input).submitted() {
            submit = true;
        }
        let (apply, cancel_clicked) = cancel_apply_row(ui, cancel_label, apply_label);
        submit |= apply;
        cancel |= cancel_clicked;
    });
    cancel |= matches!(outcome, OverlayOutcome::Dismissed);
    let closed = finish_overlay_bar(app, submit, cancel, |editor| {
        let title = edit.title.trim().to_owned();
        let head = edit
            .kind
            .map(|kind| (kind, (!title.is_empty()).then_some(title.as_str())));
        editor.set_callout_head(edit.block, head).is_ok()
    });
    if closed {
        return;
    }
    edit.focus = true;
    app.rich_editor.callout_edit = Some(edit);
}

//! 编辑页 callout 头部面板（M2b）：类型（无/5 种）+ 标题；经核心 `parse_head` 回显、
//! `RichEditor::set_callout_head` 写入（一步撤销）。无类型应用即转为普通引用。

use aimio_i18n::t;
use aimio_richtext::{BlockId, BlockKind, CalloutKind, parse_head};
use cpui::{Key, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported, with_editor};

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
    app.rich_editor.image_edit = None;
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

/// 编辑页顶部 callout 头部编辑条（每帧在编辑滚动区之前渲染）。
pub(crate) fn render_bar(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.callout_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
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
    ui.flow()
        .w_fill()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            for (kind, text) in &options {
                let button = ui.button(text.as_str()).small();
                let button = if edit.kind == *kind {
                    button.primary()
                } else {
                    button.ghost()
                };
                if button.clicked() {
                    edit.kind = *kind;
                }
            }
            let mut input = ui
                .text_input(&mut edit.title)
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
        let kind = edit.kind;
        let title = edit.title.trim().to_owned();
        let ok = with_editor(app, |editor| {
            let head = kind.map(|kind| (kind, (!title.is_empty()).then_some(title.as_str())));
            editor.set_callout_head(block, head).is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.focus = true;
    }
    app.rich_editor.callout_edit = Some(edit);
}

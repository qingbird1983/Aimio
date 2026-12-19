//! Callout 头编辑面板（W4）：顶部条 5 类型 + 无（分段控件）+ 标题输入 + 应用/取消；
//! 点击卡片头或右键「编辑提示块…」进入；普通引用右键「转为提示块 ▸ 类型」。

use aimio_i18n::t;
use aimio_richtext::{BlockId, BlockKind, CalloutKind};
use cpui::{Key, Ui};

use crate::app::App;
use crate::ui::segmented::segmented;

use super::command::{after_edit, toast_unsupported, with_editor};
use super::geometry;

/// Callout 头编辑状态：`kind = None` 表示清除（转为普通引用）。
pub(crate) struct CalloutEdit {
    pub(crate) block: BlockId,
    pub(crate) kind: Option<CalloutKind>,
    pub(crate) title: String,
    pub(crate) focus: bool,
}

const KINDS: [CalloutKind; 5] = [
    CalloutKind::Note,
    CalloutKind::Tip,
    CalloutKind::Important,
    CalloutKind::Warning,
    CalloutKind::Caution,
];

fn kind_index(kind: CalloutKind) -> u8 {
    match kind {
        CalloutKind::Note => 0,
        CalloutKind::Tip => 1,
        CalloutKind::Important => 2,
        CalloutKind::Warning => 3,
        CalloutKind::Caution => 4,
    }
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

pub(crate) fn kind_from_index(code: u8) -> Option<CalloutKind> {
    KINDS.get(code as usize).copied()
}

/// 光标所在展示项属于 callout（含头与子块）时返回 callout 块自身 id。
pub(crate) fn caret_callout_id(app: &App) -> Option<BlockId> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    let block = state.blocks.get(index)?;
    if block.kind == super::display::DisplayKind::CalloutHead {
        return Some(block.own_id);
    }
    block.callout
}

/// 光标位于普通引用（非 callout）内时返回最内层引用块 id。
pub(crate) fn caret_quote_id(app: &App) -> Option<BlockId> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    let block = state.blocks.get(index)?;
    block.quotes.last().copied()
}

/// 打开 callout 头编辑面板（预填当前类型与自定义标题）。
pub(crate) fn open_callout(app: &mut App, block: BlockId) {
    let Some(editor) = app.rich_editor.editor.as_ref() else {
        return;
    };
    let Some(target) = editor.doc.find_block(block) else {
        return;
    };
    let BlockKind::Blockquote { callout } = &target.kind else {
        return;
    };
    let (kind, title) = match callout
        .as_ref()
        .and_then(|head| aimio_richtext::parse_head(&head.raw))
    {
        Some((kind, title)) => (Some(kind), title.unwrap_or_default()),
        None if callout.is_some() => (Some(CalloutKind::Note), String::new()),
        None => (None, String::new()),
    };
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.callout_edit = Some(CalloutEdit {
        block,
        kind,
        title,
        focus: true,
    });
}

/// 每帧在 canvas 前渲染 callout 头编辑条。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.callout_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("richtext-callout-label");
    let title_placeholder = t!("richtext-callout-title-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    let none_label = t!("richtext-callout-none").to_string();
    let labels: Vec<String> = KINDS.iter().map(|kind| kind_label(*kind)).collect();
    let take_focus = edit.focus;
    edit.focus = false;
    let mut code = edit.kind.map_or(5u8, kind_index);
    ui.flow()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let changed = segmented(ui, &mut code)
                .aria_label(label)
                .children(|group| {
                    for (index, text) in labels.iter().enumerate() {
                        group.item(index as u8, text.as_str());
                    }
                    group.item(5u8, none_label.as_str());
                });
            if changed {
                edit.kind = kind_from_index(code);
            }
            let mut input = ui
                .text_input(&mut edit.title)
                .placeholder(title_placeholder)
                .aria_label(title_placeholder)
                .w(180);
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
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let ok = {
            let trimmed = edit.title.trim();
            let title = (!trimmed.is_empty()).then_some(trimmed);
            let head = edit.kind.map(|kind| (kind, title));
            with_editor(app, |editor| {
                editor.set_callout_head(edit.block, head).is_ok()
            })
        };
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

/// 右键「转为提示块 ▸ 类型」：普通引用直接转为默认标题的 callout（一步撤销）。
pub(crate) fn convert_quote(app: &mut App, quote: BlockId, kind: CalloutKind) -> bool {
    let ok = with_editor(app, |editor| {
        editor.set_callout_head(quote, Some((kind, None))).is_ok()
    });
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

//! 编辑页锚定输入浮层共享内容与收尾协议（Q-201-A）：Callout 头部条与代码语言条是同构面板
//! （标签 + 单行输入 + 应用/取消按钮 + Esc/Enter 按键协议），面板内容经统一宿主承载；
//! 本模块只收敛字段、动作行、块锚点与收尾协议，条内特有状态由各面板自己持有。

use aimio_markdown::document::{BlockId, EditPlanner};
use cpui::{Rect, Response, Ui};

use crate::app::App;
use crate::md_base::LaidDoc;
use crate::ui::input::TextField;

use super::command::{after_edit, toast_unsupported, with_editor};

/// 一格“标签 + 单行输入”（标签可见同 aria 名），返回本帧是否按 Enter 提交。
pub(crate) fn labeled_field(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut String,
    placeholder: &str,
    autofocus: bool,
) -> bool {
    let mut submitted = false;
    ui.column().w_fill().gap(4).children(|ui| {
        ui.text(label).muted();
        let mut input = TextField::new(value)
            .placeholder(placeholder)
            .aria_label(label)
            .w_fill();
        if autofocus {
            input = input.autofocus();
        }
        submitted = ui.add(input).submitted();
    });
    submitted
}

/// 面板底部动作行：右侧 ghost 取消 + primary 应用。返回 (提交, 取消)。
pub(crate) fn cancel_apply_row(
    ui: &mut Ui<'_>,
    cancel_label: impl std::fmt::Display,
    apply_label: impl std::fmt::Display,
) -> (bool, bool) {
    let mut submit = false;
    let mut cancel = false;
    ui.row().w_fill().items_center().gap(8).children(|ui| {
        ui.spacer();
        if ui.button(cancel_label).ghost().small().clicked() {
            cancel = true;
        }
        if ui.button(apply_label).primary().small().clicked() {
            submit = true;
        }
    });
    (submit, cancel)
}

/// 某块在编辑画布里的顶部锚点（窗口坐标；块锚点取内容列宽，浮层在其下方居中）。
/// 块不在当前布局里时退回到画布顶部，避免把浮层丢到窗口外。
pub(crate) fn block_anchor(laid: &LaidDoc, block: BlockId, canvas: &Response, col_w: f32) -> Rect {
    let origin = canvas.rect();
    let top = laid
        .blocks
        .iter()
        .position(|b| b.id == block)
        .and_then(|index| laid.tops.get(index).copied())
        .unwrap_or(0.0);
    Rect::new(origin.x, origin.y + top, col_w.max(1.0), 1.0)
}

/// 取消锚定浮层：清 pending，并把焦点还给编辑画布。
pub(crate) fn cancel_overlay(app: &mut App) {
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.refocus = true;
}

/// 浮层条收尾协议：取消（Esc/外点/取消按钮）→ 清 pending 并把焦点还给编辑器；
/// 提交 → 跑 `action` 事务，成功 `after_edit` 并重聚焦编辑器，失败保持面板并提示。
/// 返回 true = 面板已关闭（调用方直接 return，不写回）；返回 false = 面板保持。
pub(crate) fn finish_overlay_bar(
    app: &mut App,
    submit: bool,
    cancel: bool,
    action: impl FnOnce(&mut EditPlanner) -> bool,
) -> bool {
    if cancel {
        cancel_overlay(app);
        return true;
    }
    if submit && with_editor(app, action) {
        after_edit(app, true);
        app.rich_editor.refocus = true;
        return true;
    }
    if submit {
        toast_unsupported(app);
    }
    false
}

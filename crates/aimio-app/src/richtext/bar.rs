//! 编辑页顶部浮层输入条共享骨架：callout 头部条与代码语言条是同构面板
//! （surface 容器 + 标签 + 单行输入 + 应用/取消按钮 + Esc/Enter 按键协议），
//! 本模块只收敛共同的骨架与收尾协议，条内特有内容经回调/事务闭包注入。

use aimio_markdown::document::RichEditor;
use cpui::{Key, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported, with_editor};

/// 浮层输入条骨架：取走 Esc；surface 容器内依次渲染 标签 → `extra`（条内
/// 特有行，如 callout 类型按钮排）→ 单行输入（Enter 提交）→ 应用/取消按钮。
/// 返回 (提交, 取消)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn overlay_input_bar(
    ui: &mut Ui<'_>,
    value: &mut String,
    label: &str,
    placeholder: &str,
    apply_label: &str,
    cancel_label: &str,
    take_focus: bool,
    extra: impl FnOnce(&mut Ui<'_>),
) -> (bool, bool) {
    let mut cancel = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    ui.flow()
        .w_fill()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            extra(ui);
            let mut input = crate::ui::input::TextField::new(value)
                .placeholder(placeholder)
                .aria_label(label)
                .w(200);
            if take_focus {
                input = input.autofocus();
            }
            if ui.add(input).submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    (submit, cancel)
}

/// 浮层条收尾协议：取消（Esc/取消按钮）→ 清 pending 并把焦点还给编辑器；
/// 提交 → 跑 `action` 事务，成功 `after_edit` 并重聚焦编辑器，失败 toast
/// 不支持并保持面板。返回 true = 面板已关闭（调用方直接 return，不写回）；
/// 返回 false = 面板保持（调用方还原输入焦点并写回面板状态）。
pub(crate) fn finish_overlay_bar(
    app: &mut App,
    submit: bool,
    cancel: bool,
    action: impl FnOnce(&mut RichEditor) -> bool,
) -> bool {
    if cancel {
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.clear_pending();
        }
        app.rich_editor.refocus = true;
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

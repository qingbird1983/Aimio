//! 未保存确认三选对话框(保存 / 不保存 / 取消;自研 dialog,根层渲染)。
//!
//! 从 `workspace/document.rs` 拆出(审计 35 收尾:守 600 行文件上限);
//! 状态与落点类型 [`UnsavedProceed`] 仍留在 document.rs。

use aimio_i18n::t;

use super::document::UnsavedProceed;
use crate::app::App;

/// 未保存确认的三选对话框(保存 / 不保存 / 取消;与原版同语义,通用 dialog 自绘三按钮)。
///
/// 确认后按 `unsaved` 落点走:切换 → 载入另一篇;关闭 → 放行关窗。
/// Esc / 点遮罩 = 取消:清掉挂起动作,留在原文档(仍脏)。
pub(crate) fn render_unsaved(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.unsaved.is_none() {
        return;
    }
    if !ui.is_dialog_open("unsaved") {
        ui.open_dialog("unsaved");
    }
    let name = app.document_name();
    let mut proceed: Option<UnsavedProceed> = app.unsaved.take();
    ui.dialog("unsaved")
        .title(t!("common-unsaved-title"))
        .children(|ui| {
            ui.text(t!("common-unsaved-description", name = name).to_string())
                .muted();
            ui.row().justify_end().gap(8).children(|ui| {
                if ui.button(t!("common-unsaved-cancel")).ghost().clicked() {
                    ui.close_dialog("unsaved");
                    app.edit_on_load = None;
                    app.suppress_sidebar_sync = false;
                    proceed = None;
                }
                if ui.button(t!("common-unsaved-discard")).danger().clicked() {
                    ui.close_dialog("unsaved");
                }
                if ui.button(t!("menu-save")).primary().clicked() && app.save() {
                    ui.close_dialog("unsaved");
                }
            });
        });
    // Esc / 点遮罩:取消,挂起动作不执行(必须在 dialog 声明之后问)。
    if ui.dialog_dismissed("unsaved") {
        app.unsaved = None;
        app.edit_on_load = None;
        // 宫格入口登记的「暂不联动侧栏」随取消一起撤销(审计 35 Nice):
        // 残留一次会让下一次侧栏入口的打开不联动。
        app.suppress_sidebar_sync = false;
        return;
    }
    // 「不保存」与「保存成功」两条路径继续落点;「取消」或保存失败留在原文档。
    if ui.is_dialog_open("unsaved") {
        app.unsaved = proceed;
        return;
    }
    match proceed {
        Some(UnsavedProceed::Switch(path)) => app.switch_to(path),
        Some(UnsavedProceed::CloseWindow) => {
            // 放行关窗:先清脏标记(基线对齐编辑器值),`close_requested` 直接放行。
            app.dirty = false;
            app.saved_text = app.text.text().to_owned();
            ui.request_close();
        }
        None => {}
    }
}

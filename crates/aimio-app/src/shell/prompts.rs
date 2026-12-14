//! 文件操作对话框(原版 prompts.rs 口径):重命名(输入框)、移动(目录列表)、
//! 删除(危险确认)。挂在根层每帧渲染;`Esc` / 遮罩 / 取消 = 取消,不动磁盘。
//! 另收「更多」菜单触发的系统文件对话框结果(打开文件 / 文件夹 / 另存为 / 导出到)。
//!
//! 渲染用 take-then-restore:对话框数据从 `app.prompt` 取出避免闭包借用,
//! 本帧未提交则放回下一帧继续。cpui 的 `dialog_dismissed` 只在 dialog 声明的
//! **同一帧**有效(每帧开始清空),所以必须在声明之后询问——在声明前问会永远拿到
//! false,取消后下一帧又把对话框打开(P-012)。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};
use cpui::Ui;

use crate::app::App;

/// 三种文件操作共用一个对话框 key。
const KEY: &str = "file-prompt";

/// 打开中的文件操作对话框。
pub(crate) enum Prompt {
    /// 重命名:输入框预填当前名(文档去扩展名;目录为全名)。
    Rename { path: PathBuf, value: String },
    /// 移动到:列出可移动目录(`file_ops::move_targets_for`),点击即移。
    MoveTo {
        path: PathBuf,
        targets: Vec<PathBuf>,
    },
    /// 删除确认(回收站)。
    Delete { path: PathBuf },
}

impl App {
    /// 菜单入口:挂起一个文件操作对话框。
    pub(crate) fn prompt(&mut self, prompt: Prompt) {
        self.prompt = Some(prompt);
    }
}

/// 根层渲染当前 prompt。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let Some(prompt) = app.prompt.take() else {
        return;
    };
    if !ui.is_dialog_open(KEY) {
        ui.open_dialog(KEY);
    }
    let restore = render_prompt(app, ui, prompt);
    // Esc / 遮罩 / 危险确认的取消按钮:丢弃对话框,不执行动作。
    app.prompt = if ui.dialog_dismissed(KEY) {
        None
    } else {
        restore
    };
}

/// 渲染一种 prompt;返回 `None` 表示已提交或已取消(对话框关闭)。
fn render_prompt(app: &mut App, ui: &mut Ui<'_>, prompt: Prompt) -> Option<Prompt> {
    let locale = app.locale;
    let cancel_label = tr(locale, Text::MenuCancel);
    match prompt {
        Prompt::Rename { path, value } => {
            let mut value = value;
            let (mut commit, mut cancel) = (false, false);
            ui.dialog(KEY)
                .title(tr(locale, Text::MenuRename))
                .children(|ui| {
                    let submitted = ui
                        .text_input(&mut value)
                        .placeholder(tr(locale, Text::RenamePlaceholder))
                        .submitted();
                    ui.row().justify_end().gap(8).children(|ui| {
                        if ui.button(cancel_label).ghost().clicked() {
                            cancel = true;
                        }
                        if ui.button(tr(locale, Text::MenuRename)).primary().clicked() || submitted
                        {
                            commit = true;
                        }
                    });
                });
            if commit {
                ui.close_dialog(KEY);
                app.commit_rename(path, value);
                None
            } else if cancel {
                ui.close_dialog(KEY);
                None
            } else {
                Some(Prompt::Rename { path, value })
            }
        }
        Prompt::MoveTo { path, targets } => {
            let mut chosen: Option<PathBuf> = None;
            let mut cancel = false;
            ui.dialog(KEY)
                .title(tr(locale, Text::MenuMoveTo))
                .children(|ui| {
                    // 普通按钮:菜单项只在菜单上下文里响应点击(dialog 内点了没反应)。
                    // dialog 面板自己会滚动超出高度的内容,这里不再套 scroll(套了高度为 0)。
                    for dir in &targets {
                        if ui
                            .button(dir.display().to_string())
                            .ghost()
                            .w_fill()
                            .clicked()
                        {
                            chosen = Some(dir.clone());
                        }
                    }
                    ui.row().justify_end().children(|ui| {
                        if ui.button(cancel_label).ghost().clicked() {
                            cancel = true;
                        }
                    });
                });
            if let Some(target) = chosen {
                ui.close_dialog(KEY);
                app.commit_move(path, target);
                None
            } else if cancel {
                ui.close_dialog(KEY);
                None
            } else {
                Some(Prompt::MoveTo { path, targets })
            }
        }
        Prompt::Delete { path } => {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_owned();
            let description = if path.is_dir() {
                fill(
                    tr(locale, Text::DeleteFolderDescription),
                    &[("name", &name)],
                )
            } else {
                fill(tr(locale, Text::DeleteDescription), &[("name", &name)])
            };
            let (mut confirmed, mut cancel) = (false, false);
            ui.dialog(KEY)
                .title(tr(locale, Text::MenuDelete))
                .children(|ui| {
                    ui.text(description).muted();
                    ui.row().justify_end().gap(8).children(|ui| {
                        if ui.button(cancel_label).ghost().clicked() {
                            cancel = true;
                        }
                        if ui
                            .button(tr(locale, Text::DeleteConfirm))
                            .danger()
                            .clicked()
                        {
                            confirmed = true;
                        }
                    });
                });
            if confirmed {
                ui.close_dialog(KEY);
                app.perform_delete(path);
                None
            } else if cancel {
                ui.close_dialog(KEY);
                None
            } else {
                Some(Prompt::Delete { path })
            }
        }
    }
}

/// 系统文件对话框结果收割:打开文件 / 打开文件夹 / 另存为 / 导出到(「更多」菜单里触发)。
pub(crate) fn collect_results(app: &mut App, ui: &mut Ui<'_>) {
    if let Some(paths) = ui.file_dialog_result("open-file")
        && let Some(path) = paths.first()
    {
        app.open_document(path.clone());
    }
    if let Some(paths) = ui.file_dialog_result("open-folder")
        && let Some(path) = paths.first()
    {
        crate::workspace::sidebar::add_workspace(app, path.clone());
    }
    if let Some(paths) = ui.file_dialog_result("save-as")
        && let Some(path) = paths.first()
    {
        app.save_as(path.clone());
    }
    if let Some(paths) = ui.file_dialog_result("export-to")
        && let Some(path) = paths.first()
    {
        app.export_now(path.clone());
    }
}

/// 重命名对话框的预填名:文档去扩展名;目录为全名。
pub(crate) fn rename_preset(path: &Path) -> String {
    if path.is_file() {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_owned()
    } else {
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned()
    }
}

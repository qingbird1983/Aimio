//! 文件操作对话框(原版 prompts.rs 口径):重命名(输入框)、移动(目录列表)、
//! 删除(危险确认)。挂在根层每帧渲染;`Esc` / 遮罩 = 取消,不动磁盘。
//!
//! 渲染用 take-then-restore:对话框数据从 `app.prompt` 取出避免闭包借用,
//! 本帧未提交则放回下一帧继续。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};
use cpui::Ui;

use crate::app::App;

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

/// 根层渲染当前 prompt(对话框 key 统一 "file-prompt")。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let Some(prompt) = app.prompt.take() else {
        return;
    };
    if ui.dialog_dismissed("file-prompt") {
        // Esc / 遮罩 = 取消:丢弃,不动磁盘。
        app.prompt = None;
        return;
    }
    if !ui.is_dialog_open("file-prompt") {
        ui.open_dialog("file-prompt");
    }
    let restore = render_prompt(app, ui, prompt);
    if let Some(prompt) = restore {
        app.prompt = Some(prompt);
    } else {
        app.prompt = None;
    }
}

/// 渲染一种 prompt;返回 `None` 表示已提交(对话框关闭,动作已执行)。
fn render_prompt(app: &mut App, ui: &mut Ui<'_>, prompt: Prompt) -> Option<Prompt> {
    let locale = app.locale;
    match prompt {
        Prompt::Rename { path, value } => {
            let mut value = value;
            let mut commit = false;
            ui.dialog("file-prompt")
                .title(tr(locale, Text::MenuRename))
                .children(|ui| {
                    let submitted = ui
                        .text_input(&mut value)
                        .placeholder(tr(locale, Text::RenamePlaceholder))
                        .submitted();
                    ui.row().justify_end().gap(8).children(|ui| {
                        if ui.button(tr(locale, Text::MenuCancel)).ghost().clicked() {
                            ui.close_dialog("file-prompt");
                        }
                        if ui.button(tr(locale, Text::MenuRename)).primary().clicked() || submitted
                        {
                            ui.close_dialog("file-prompt");
                            commit = true;
                        }
                    });
                });
            if commit {
                app.commit_rename(path, value);
                None
            } else {
                Some(Prompt::Rename { path, value })
            }
        }
        Prompt::MoveTo { path, targets } => {
            let mut chosen: Option<PathBuf> = None;
            ui.dialog("file-prompt")
                .title(tr(locale, Text::MenuMoveTo))
                .children(|ui| {
                    ui.scroll().h_fill().children(|ui| {
                        for dir in &targets {
                            if ui.menu_item(dir.display().to_string()).clicked() {
                                chosen = Some(dir.clone());
                            }
                        }
                    });
                });
            if let Some(target) = chosen {
                app.commit_move(path, target);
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
            let confirmed = ui
                .alert_dialog("file-prompt", tr(locale, Text::MenuDelete))
                .description(description)
                .cancel(tr(locale, Text::MenuCancel))
                .confirm(tr(locale, Text::DeleteConfirm))
                .danger()
                .confirmed();
            if confirmed {
                app.perform_delete(path);
                None
            } else {
                Some(Prompt::Delete { path })
            }
        }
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

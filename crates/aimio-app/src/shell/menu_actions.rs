//! 菜单动作:导航类在这里执行;碰磁盘的委托 `file_ops.rs`(原版 menu_actions.rs 口径)。

use aimio_i18n::t;
use std::path::Path;

use cpui::Ui;

use crate::app::App;
use crate::shell::menu::MenuAction;
use crate::shell::prompts::{self, Prompt};

impl App {
    /// 菜单动作的统一入口(侧栏与宫格共用;宫格入口随 M6)。
    pub(crate) fn menu_action(&mut self, action: MenuAction, ui: &mut Ui<'_>) {
        match action {
            MenuAction::Rescan => crate::workspace::sidebar::rescan(self),
            MenuAction::Reveal(path) => reveal(&path),
            MenuAction::RevealInSidebar(path) => {
                // 定位到侧栏(Q-188 / ADR-0018):开面板、展开资料库分组、登记请求
                // (树渲染帧内消费:展开祖先链 + 选中 + 滚动到可见)。右栏不跳转。
                self.sidebar_open = true;
                // 工作区详情侧栏已可见：定位不改变资料库分组的展开状态。
                if self.workspace_detail.is_none() {
                    self.library_expanded = true;
                }
                self.sidebar_reveal = Some(path);
            }
            MenuAction::CopyPath(path) => {
                ui.copy_text(path.display().to_string());
                self.message = Some(t!("workspace-path-copied").to_string());
            }
            MenuAction::RemoveWorkspace(root) => {
                crate::workspace::sidebar::remove_workspace(self, &root)
            }
            MenuAction::NewDocument(dir) => self.create_document(dir),
            MenuAction::NewFolder(dir) => self.create_folder(dir),
            MenuAction::Rename(path) => {
                let preset = prompts::rename_preset(&path);
                self.prompt(Prompt::Rename {
                    path,
                    value: preset,
                });
            }
            MenuAction::Duplicate(path) => self.duplicate(path),
            MenuAction::MoveTo(path) => {
                let targets = self.move_targets_for(Some(&path));
                if targets.is_empty() {
                    return;
                }
                self.prompt(Prompt::MoveTo { path, targets });
            }
            MenuAction::Delete(path) => self.prompt(Prompt::Delete { path }),
        }
    }
}

/// 在系统文件管理器里定位这个路径。
///
/// Windows 用 `explorer /select,` 选中文件本身(不带时只打开所在目录);
/// 路径含空格时 `Command` 会自动加引号。含逗号的路径极罕见,退化为打开目录。
pub(crate) fn reveal(path: &Path) {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("explorer");
        command.arg(format!("/select,{}", path.display()));
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(path);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(path);
        command
    };
    let _ = command.spawn();
}

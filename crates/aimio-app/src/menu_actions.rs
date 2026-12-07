//! 菜单动作（Q-051 的导航类部分）：宫格、打开、翻译、导出、复制路径、移出侧栏、reveal。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, tr};
use gpui_kit::gpui::{ClipboardItem, Context, Window};

use crate::app::{App, Layout};
use crate::menu::MenuAction;

impl App {
    /// 菜单动作的统一入口：导航类在这里，碰磁盘的委托 `file_ops.rs`。
    pub(crate) fn menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            MenuAction::OpenInGallery(path) => {
                let is_root = self.workspaces.iter().any(|root| root == &path);
                if is_root {
                    self.open_gallery_to(path.clone(), path, cx);
                } else {
                    self.open_gallery_for_dir(path, cx);
                }
            }
            MenuAction::Rescan => self.rescan_workspaces(cx),
            MenuAction::Reveal(path) => reveal(&path),
            MenuAction::CopyPath(path) => {
                cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
                self.message = Some(tr(self.locale, Text::PathCopied).to_owned());
                cx.notify();
            }
            MenuAction::RemoveWorkspace(root) => self.remove_workspace_menu(root, cx),
            MenuAction::OpenDocument(path) => self.open_gallery_document(path, window, cx),
            MenuAction::TranslateCurrent => {
                // 源码布局没有右栏：先切到预览，再进入译文（与顶栏翻译的行为一致）。
                self.main_view = crate::app::MainView::Document;
                if self.layout == Layout::Source {
                    self.layout = Layout::Preview;
                }
                if !self.translation_on {
                    self.toggle_translation(cx);
                }
                cx.notify();
            }
            MenuAction::ExportTranslationTo => self.prompt_export_to(window, cx),
            MenuAction::SaveAs => self.prompt_save_as(window, cx),
            MenuAction::NewDocument(dir) => self.create_document_menu(dir, window, cx),
            MenuAction::NewFolder(dir) => self.create_folder_menu(dir, cx),
            MenuAction::Rename(path) => self.prompt_rename(path, window, cx),
            MenuAction::Duplicate(path) => self.duplicate_menu(path, cx),
            MenuAction::MoveTo(path) => self.prompt_move(path, window, cx),
            MenuAction::Delete(path) => self.prompt_delete(path, window, cx),
        }
    }

    /// 从侧栏移除工作区：只改配置，不动磁盘；正在看的宫格回退到空态。
    fn remove_workspace_menu(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if self.workspaces.len() <= 1 || !self.config.remove_workspace(&root.display().to_string())
        {
            return;
        }
        self.workspaces.retain(|workspace| workspace != &root);
        self.save_config(cx);
        self.sync_workspace_mirror();
        if self.gallery.root.as_deref() == Some(root.as_path()) {
            self.gallery.root = None;
            self.gallery.stack.clear();
            self.gallery.rows.clear();
            self.gallery.invalidate();
            self.main_view = crate::app::MainView::Document;
        }
        self.rescan_workspaces(cx);
        cx.notify();
    }
}

/// 在系统文件管理器里定位这个路径。
///
/// Windows 用 `explorer /select,` 选中文件本身（不带时只打开所在目录）；
/// 路径含空格时 `Command` 会自动加引号。含逗号的路径极罕见，退化为打开目录。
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

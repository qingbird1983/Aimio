//! 系统文件对话框：官方 `ui.show_file_dialog` / `ui.file_dialog_result`（无阻塞、平台原生）。
//!
//! 结果在每帧 `prompts::collect_results` 收割；offscreen/测试模式由公开钩子注入选择结果。

use aimio_i18n::t;
use std::path::PathBuf;

use cpui::{FileDialog, FileDialogOutcome, Ui};

/// 文件对话框动作（结果收割路由与测试钩子 key 共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileAction {
    OpenFile,
    /// 新建文档但当前没有可用工作区目录：先选文件夹，收割后自动添加工作区再创建（Phase-17）。
    NewDocumentIn,
    AddFolder,
    SaveAs,
    ExportTo,
}

impl FileAction {
    /// 稳定 key（官方对话框 key，同时供测试断言）。
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::OpenFile => "open-file",
            Self::NewDocumentIn => "new-document-in",
            Self::AddFolder => "add-folder",
            Self::SaveAs => "save-as",
            Self::ExportTo => "export-to",
        }
    }

    fn title(self) -> String {
        let title = match self {
            Self::OpenFile => t!("menu-open-file"),
            Self::NewDocumentIn => t!("workspace-new-document"),
            Self::AddFolder => t!("workspace-add-folder"),
            Self::SaveAs => t!("menu-save-as"),
            Self::ExportTo => t!("menu-export-to"),
        };
        title.trim_end_matches('…').to_owned()
    }
}

/// 文件对话框请求形态。
pub(crate) enum FileRequest {
    OpenMarkdown,
    Folder,
    SaveMarkdown { name: String },
}

/// 系统文件对话框状态（平铺在 `App`，每帧 `collect_results` 收割一次）。
#[derive(Default)]
pub(crate) struct Dialogs {
    /// 在途动作：同一时刻只允许一个系统对话框。
    active: Option<FileAction>,
    /// offscreen/测试模式：由测试钩子注入的选择（取消为 None）。
    mock_result: Option<Option<PathBuf>>,
    mock: bool,
}

impl Dialogs {
    /// 离屏/测试构造：启用 mock（不发真实 OS 调用）。
    pub(crate) fn enable_mock(&mut self) {
        self.mock = true;
    }

    /// 当前等待回答的对话框 key（测试断言用）。
    pub(crate) fn request(&self) -> Option<&'static str> {
        self.active.map(FileAction::key)
    }

    /// 测试钩子：向在途 mock 对话框提交选择（下一帧收割）。
    pub(crate) fn answer(&mut self, path: Option<PathBuf>) {
        if self.mock && self.active.is_some() {
            self.mock_result = Some(path);
        }
    }

    /// 打开文件选择框；已在途时忽略（不叠加窗口）。
    pub(crate) fn open(&mut self, ui: &mut Ui<'_>, action: FileAction, request: FileRequest) {
        if self.active.is_some() {
            return;
        }
        let dialog = match &request {
            FileRequest::OpenMarkdown => FileDialog::open_file()
                .title(action.title())
                .filter("Markdown", &["md", "markdown"]),
            FileRequest::Folder => FileDialog::open_folder().title(action.title()),
            FileRequest::SaveMarkdown { name } => FileDialog::save_file()
                .title(action.title())
                .filter("Markdown", &["md", "markdown"])
                .file_name(name.clone()),
        };
        ui.show_file_dialog(action.key(), dialog);
        self.active = Some(action);
    }

    /// 每帧收割一次结果；有结果时清除在途状态并返回 (动作, 选中路径)。
    pub(crate) fn take(&mut self, ui: &Ui<'_>) -> Option<(FileAction, Option<PathBuf>)> {
        let action = self.active?;
        if let Some(result) = self.mock_result.take() {
            self.active = None;
            return Some((action, result));
        }
        let picked = match ui.file_dialog_outcome(action.key())? {
            FileDialogOutcome::Chosen(paths) => paths.first().cloned(),
            FileDialogOutcome::Cancelled | FileDialogOutcome::Unavailable => None,
            _ => None,
        };
        self.active = None;
        Some((action, picked))
    }
}

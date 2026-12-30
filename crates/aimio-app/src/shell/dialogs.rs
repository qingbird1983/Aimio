//! 系统文件对话框：应用层 `rfd`（ADR-0012，对齐 Winc/plinth 先例）。
//!
//! Windows 上用 `rfd` 的现代 COM 对话框（含选文件夹），取代 cpui 内置旧式对话框；
//! 后台 `std::thread` 同步弹窗 + `mpsc` + `ui.waker()`（禁 tokio），同一时刻只允许一个。
//! `offscreen` 模式不弹真实系统窗，由测试通过公开钩子注入选择结果。

#[cfg(windows)]
use aimio_i18n::t;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::Ui;

/// 文件对话框动作（结果收割路由与测试钩子 key 共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileAction {
    OpenFile,
    /// 新建文档但当前没有可用工作区目录：先选文件夹，收割后自动添加工作区再创建（Phase-17）。
    NewDocumentIn,
    AddFolder,
    SaveAs,
    ExportTo,
    /// 图片另存为（Q-245；预览图片右键菜单）。
    SaveImage,
}

impl FileAction {
    /// 稳定 key（与原 cpui 对话框 key 一致，供测试断言）。
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::OpenFile => "open-file",
            Self::NewDocumentIn => "new-document-in",
            Self::AddFolder => "add-folder",
            Self::SaveAs => "save-as",
            Self::ExportTo => "export-to",
            Self::SaveImage => "save-image",
        }
    }

    #[cfg(windows)]
    fn title(self) -> String {
        let title = match self {
            Self::OpenFile => t!("menu-open-file"),
            Self::NewDocumentIn => t!("workspace-new-document"),
            Self::AddFolder => t!("workspace-add-folder"),
            Self::SaveAs => t!("menu-save-as"),
            Self::ExportTo => t!("menu-export-to"),
            Self::SaveImage => t!("preview-image-save-as"),
        };
        title.trim_end_matches('…').to_owned()
    }
}

/// 文件对话框请求形态。
pub(crate) enum FileRequest {
    /// 打开文件（Phase-28：过滤器覆盖全部已开放内容格式 + 所有文件）。
    OpenSupported,
    Folder,
    SaveMarkdown {
        name: String,
    },
    /// 图片另存为（Q-245）。
    SaveImage {
        name: String,
    },
}

/// 系统文件对话框状态（平铺在 `App`，每帧 `collect_results` 收割一次）。
#[derive(Default)]
pub(crate) struct Dialogs {
    /// 在途动作：同一时刻只允许一个系统对话框。
    active: Option<FileAction>,
    /// 后台线程 / mock 回传的结果（取消为 None）。
    rx: Option<Receiver<(FileAction, Option<PathBuf>)>>,
    /// offscreen/测试模式：由测试钩子注入选择。
    mock_tx: Option<Sender<(FileAction, Option<PathBuf>)>>,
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
        if let (Some(tx), Some(action)) = (self.mock_tx.take(), self.active) {
            let _ = tx.send((action, path));
        }
    }

    /// 打开文件选择框；已在途时忽略（不叠加窗口）。
    pub(crate) fn open(&mut self, ui: &mut Ui<'_>, action: FileAction, request: FileRequest) {
        if self.active.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.active = Some(action);
        self.rx = Some(rx);
        if self.mock {
            self.mock_tx = Some(tx);
            return;
        }
        #[cfg(windows)]
        {
            enum PickKind {
                File,
                Folder,
                Save,
            }
            let mut dialog = rfd::FileDialog::new().set_title(action.title());
            let kind = match &request {
                FileRequest::OpenSupported => {
                    let extensions: Vec<&str> = aimio_config::ContentFormat::AVAILABLE
                        .iter()
                        .flat_map(|format| format.extensions().iter().copied())
                        .collect();
                    dialog = dialog
                        .add_filter("Supported formats", &extensions)
                        .add_filter("All files", &["*"]);
                    PickKind::File
                }
                FileRequest::Folder => PickKind::Folder,
                FileRequest::SaveMarkdown { name } => {
                    dialog = dialog
                        .add_filter("Markdown", &["md", "markdown"])
                        .set_file_name(name);
                    PickKind::Save
                }
                FileRequest::SaveImage { name } => {
                    dialog = dialog
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "svg"])
                        .add_filter("All files", &["*"])
                        .set_file_name(name);
                    PickKind::Save
                }
            };
            // rfd 经 IFileDialog::Show(owner) 模态禁用主窗；取不到窗口句柄时忽略 parent。
            let dialog = if cpui::raw_window_handle::HasWindowHandle::window_handle(ui).is_ok() {
                dialog.set_parent(&*ui)
            } else {
                dialog
            };
            let waker = ui.waker();
            std::thread::spawn(move || {
                let picked = match kind {
                    PickKind::File => dialog.pick_file(),
                    PickKind::Folder => dialog.pick_folder(),
                    PickKind::Save => dialog.save_file(),
                };
                let _ = tx.send((action, picked));
                waker.wake();
            });
        }
        #[cfg(not(windows))]
        {
            let _ = (tx, request);
            self.active = None;
            self.rx = None;
        }
    }

    /// 每帧收割一次结果；有结果时清除在途状态并返回 (动作, 选中路径)。
    pub(crate) fn take(&mut self) -> Option<(FileAction, Option<PathBuf>)> {
        let result = match self.rx.as_ref()?.try_recv() {
            Ok(pair) => Some(pair),
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => self.active.map(|a| (a, None)),
        };
        self.active = None;
        self.rx = None;
        self.mock_tx = None;
        result
    }
}

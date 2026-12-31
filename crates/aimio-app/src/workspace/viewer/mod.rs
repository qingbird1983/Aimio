//! 非 Markdown 只读查看器（Phase-28）：文本/代码页与图片页。
//!
//! 文档类型分派与读取上限在 `aimio_workspace::{document_kind, ViewerError}`；
//! 文本复用源码编辑器只读路径（`editor::view::render_editor_pane` + `source_editor.readonly`），
//! 图片复用核心图片引擎与 `cpui_bitmap`，几何纯函数在 `aimio_markdown::media::image::viewer`。

mod image;
mod text;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use aimio_i18n::t;
use aimio_markdown::media::image::decode::DecodedImage;
use aimio_workspace::{DocumentKind, ViewerError};
use cpui::Ui;

use crate::app::App;

/// 图片查看器后台解码的长边上限（像素；与 lightbox 高清档一致）。
pub(crate) const IMAGE_VIEW_EDGE: u32 = 2560;

/// 查看器种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewerKind {
    Text,
    Image,
}

/// 查看器会话状态（`App.viewer`）。
pub(crate) enum ViewerState {
    Loading,
    /// 文本已装入共享的只读源码编辑器状态（`app.text.text()` / `app.source_editor`）。
    Text,
    Image {
        content: Rc<aimio_markdown::media::image::ImageContent>,
        /// 当前显示比例（相对 1:1 像素；0 = 未初始化，首帧按视口设适应窗口）。
        scale: f32,
        /// 上次自动适应窗口的比例：视口变化时若用户没手动缩放（scale == fit）则跟随新视口。
        fit: f32,
        pan: (f32, f32),
        drag: Option<((f32, f32), (f32, f32))>,
        /// 最近一次按下（位置 + 秒）：连续同点短按判双击复位（图片层挡点击归属，自己计）。
        last_click: Option<(f32, f32, f64)>,
    },
    Failed(ViewerError),
}

pub(crate) struct ViewerSession {
    pub(crate) kind: ViewerKind,
    pub(crate) state: ViewerState,
}

/// 后台读取结果（线程 → UI 帧首收割）。
pub(crate) enum ViewerLoadOk {
    Text(String),
    Image(DecodedImage),
}

pub(crate) struct ViewerLoad {
    pub(crate) generation: u64,
    pub(crate) path: PathBuf,
    pub(crate) outcome: Result<ViewerLoadOk, ViewerError>,
}

impl App {
    /// 当前打开的文档是否为非 Markdown 只读查看器。
    pub(crate) fn is_read_only_viewer(&self) -> bool {
        matches!(
            self.document,
            crate::workspace::document::Document::Viewer { .. }
        )
    }

    /// 当前是否处于文本/代码只读查看器（可查找）。
    pub(crate) fn is_text_viewer(&self) -> bool {
        self.is_read_only_viewer()
            && matches!(
                self.viewer.as_ref(),
                Some(ViewerSession {
                    kind: ViewerKind::Text,
                    state: ViewerState::Text
                })
            )
    }

    /// 打开只读查看器（`switch_to` 对非 Markdown 的分派落点）。
    pub(crate) fn open_viewer(&mut self, path: PathBuf, kind: DocumentKind) {
        let viewer_kind = match kind {
            DocumentKind::Text => ViewerKind::Text,
            DocumentKind::Image => ViewerKind::Image,
            DocumentKind::Markdown => return,
        };
        self.clear_document();
        self.find.open = false;
        self.find.replace_open = false;
        self.find.focus_query = false;
        let name = path.display().to_string();
        self.document = crate::workspace::document::Document::Viewer { name };
        self.document_path = Some(path.clone());
        self.draft_new = false;
        self.dirty = false;
        self.layout = crate::app::Layout::Preview;
        self.page_locked = true;
        self.main_view = crate::app::MainView::Document;
        self.enter_library_content();
        // 最近打开 / 工作区最近 / 侧栏联动（与 Markdown 切换同口径）。
        let workspace_root =
            crate::workspace::workspace_root_for_normalized(&path, &self.workspaces);
        if let Some(root) = workspace_root.clone() {
            self.active_workspace = Some(root.clone());
            aimio_workspace::remember_workspace(&mut self.config, &root);
        }
        if let Some(detail) = self.workspace_detail.clone() {
            let inside = workspace_root
                .as_deref()
                .is_some_and(|root| crate::workspace::same_path(root, &detail));
            if !inside {
                self.leave_workspace_detail();
            }
        }
        let follow_sidebar = !std::mem::take(&mut self.suppress_sidebar_sync);
        if follow_sidebar && (self.library_expanded || self.workspace_detail.is_some()) {
            self.sidebar_selected = Some(path.clone());
            if let Some(root) = workspace_root {
                let mut ancestor = path.parent();
                while let Some(dir) = ancestor {
                    self.expanded.insert(dir.to_path_buf());
                    if crate::workspace::path_eq(dir, &root) {
                        break;
                    }
                    ancestor = dir.parent();
                }
            }
        }
        self.remember_document(&path);
        // 启动后台读取（文本 / 图片字节 + 解码）。
        self.viewer = Some(ViewerSession {
            kind: viewer_kind,
            state: ViewerState::Loading,
        });
        let generation = self.document_generation;
        let (tx, rx) = std::sync::mpsc::channel();
        self.viewer_rx = Some(rx);
        let waker = self.ui_waker.clone();
        let p = path.clone();
        std::thread::spawn(move || {
            let outcome = match viewer_kind {
                ViewerKind::Text => aimio_workspace::load_text_view(&p).map(ViewerLoadOk::Text),
                ViewerKind::Image => aimio_workspace::load_image_view_bytes(&p).and_then(|bytes| {
                    let codec = crate::md_base::CpuiCodec;
                    aimio_markdown::media::image::decode::decode_bytes_scaled_raw(
                        &bytes,
                        Some(aimio_markdown::media::image::ScaleTo::Edge(IMAGE_VIEW_EDGE)),
                        &codec,
                    )
                    .map(ViewerLoadOk::Image)
                    .map_err(|error| match error {
                        aimio_markdown::media::image::ImageError::Decode(reason) => {
                            ViewerError::Decode(reason)
                        }
                        aimio_markdown::media::image::ImageError::SvgUnsupported(feature) => {
                            ViewerError::Decode(feature)
                        }
                    })
                }),
            };
            let _ = tx.send(ViewerLoad {
                generation,
                path: p,
                outcome,
            });
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }

    /// 帧首收割查看器后台读取结果（只接受当前代次与当前路径）。
    pub(crate) fn poll_viewer_load(&mut self) {
        let Some(result) = self.viewer_rx.as_ref().map(|rx| rx.try_recv()) else {
            return;
        };
        let loaded = match result {
            Ok(loaded) => loaded,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.viewer_rx = None;
                if let Some(viewer) = self.viewer.as_mut()
                    && matches!(viewer.state, ViewerState::Loading)
                {
                    viewer.state = ViewerState::Failed(ViewerError::Io(
                        t!("errors-load-interrupted").to_string(),
                    ));
                }
                return;
            }
        };
        self.viewer_rx = None;
        if loaded.generation != self.document_generation
            || self.document_path.as_deref() != Some(loaded.path.as_path())
        {
            return;
        }
        if self.viewer.is_none() {
            return;
        }
        match loaded.outcome {
            Ok(ViewerLoadOk::Text(text)) => {
                self.saved_text = text.clone();
                self.source = text.clone();
                self.source_counts = crate::workspace::status_bar::counts(&text);
                self.set_source_text(text);
                self.source_editor.reset("");
                self.source_editor.scroll_top = true;
                self.source_editor
                    .set_highlight_language(&text_view_language(&loaded.path));
                self.find.reset_matches();
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.state = ViewerState::Text;
                }
            }
            Ok(ViewerLoadOk::Image(decoded)) => {
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.state = ViewerState::Image {
                        content: Rc::new(decoded.into_content()),
                        scale: 0.0,
                        fit: 0.0,
                        pan: (0.0, 0.0),
                        drag: None,
                        last_click: None,
                    };
                }
            }
            Err(error) => {
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.state = ViewerState::Failed(error);
                }
            }
        }
    }
}

/// 文本/代码查看器的词法语言：文本类按纯文本（未知扩展名同），代码类按扩展名。
fn text_view_language(path: &Path) -> String {
    match aimio_config::ContentFormat::of_path(path) {
        Some(aimio_config::ContentFormat::Txt) => "text".to_owned(),
        _ => path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("text")
            .to_ascii_lowercase(),
    }
}

/// 查看器正文页（`panes::render_body` 在 `Document::Viewer` 时调用）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let Some(viewer) = app.viewer.as_ref() else {
        return;
    };
    match viewer.kind {
        ViewerKind::Text => text::render(app, ui),
        ViewerKind::Image => image::render(app, ui),
    }
}

/// 错误页（文本/图片共用）：标题 + 原因 + 「用默认程序打开」按钮。
pub(crate) fn render_error(app: &mut App, ui: &mut Ui<'_>, error: &ViewerError) {
    let title = t!("viewer-load-failed");
    let detail = error_message(error);
    let open_label = t!("viewer-open-default-app");
    let (ink, muted, heading, body) = {
        let theme = ui.theme();
        (
            theme.foreground,
            theme.muted_foreground,
            theme.font_size_heading,
            theme.font_size,
        )
    };
    let mut open_default = false;
    ui.column().w_fill().h_fill().center().children(|ui| {
        ui.column().items_center().gap(10.).children(|ui| {
            ui.text(title).text_size(heading).text_color(ink);
            ui.text(detail).text_size(body).text_color(muted);
            if ui.button(open_label).clicked() {
                open_default = true;
            }
        });
    });
    if open_default && let Some(path) = app.document_path.clone() {
        crate::workspace::reading_base::open_in_default_app(&path);
    }
}

fn error_message(error: &ViewerError) -> String {
    match error {
        ViewerError::TooLarge { limit } => t!(
            "viewer-error-too-large",
            size = aimio_workspace::format_bytes(*limit as u64)
        )
        .to_string(),
        ViewerError::NotUtf8 => t!("viewer-error-not-utf8").to_string(),
        ViewerError::Io(error) => t!("viewer-error-io", error = error.clone()).to_string(),
        ViewerError::Decode(reason) => {
            t!("viewer-error-decode", reason = reason.clone()).to_string()
        }
    }
}

//! 预览图片动作（Q-245）：右键菜单与查看器的异步剪贴板图片复制、图片另存为。
//!
//! PNG 编码与写盘规则在核心/工作区；这里只做 UI 线程编排（后台线程 + mpsc + waker）。

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use aimio_i18n::t;
use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::encode::encode_rgba_png;
use aimio_markdown::scene::{AssetId, Scene, SceneAsset};
use cpui::Ui;

use crate::app::App;
use crate::shell::dialogs::{FileAction, FileRequest};

/// 预览覆盖层产生、需在渲染借用归还后由 App 执行的异步/对话框动作（Q-245）。
pub(crate) enum PreviewAction {
    /// 右键菜单「复制图片」：后台 PNG 编码写入系统剪贴板。
    CopyImage(ImageContent),
    /// 右键菜单「另存为…」：打开系统保存对话框。
    SaveImage(PendingImageSave),
}

/// 图片另存为的待写内容（系统保存对话框返回前暂存）。
pub(crate) struct PendingImageSave {
    /// 本地源文件：另存为写出原始字节（保留原格式）。
    pub source: Option<PathBuf>,
    /// 远程/data URL：写出已解码内容的 PNG。
    pub content: Option<ImageContent>,
    /// 保存对话框默认文件名。
    pub default_name: String,
}

/// 从场景资产表取回图片内容（菜单复制图片/另存为与查看器打开共用）。
pub(crate) fn image_content_at(scene: &Scene, asset: AssetId) -> Option<ImageContent> {
    match scene.asset(asset)? {
        SceneAsset::Raster(raster) => Some(ImageContent::Bitmap(raster.clone())),
        SceneAsset::Gif(animation) => Some(ImageContent::Gif(Rc::clone(animation))),
        SceneAsset::Vector(_) => None,
    }
}

/// 提取 PNG 编码所需的像素缓冲（位图实际存储像素；GIF 取首帧；`Arc` 共享免拷贝）。
fn png_source(content: &ImageContent) -> Option<(u32, u32, Arc<[u8]>)> {
    match content {
        ImageContent::Bitmap(raster) => {
            let (width, height) = raster.pixel_size();
            Some((width, height, raster.pixel_arc()))
        }
        ImageContent::Gif(animation) => {
            let frame = animation.frames.first()?;
            let (width, height) = frame.pixels.pixel_size();
            Some((width, height, frame.pixels.pixel_arc()))
        }
    }
}

impl App {
    /// 预览右键菜单触发的异步/对话框动作（渲染借用归还后执行）。
    pub(crate) fn run_preview_action(&mut self, ui: &mut Ui<'_>, action: PreviewAction) {
        match action {
            PreviewAction::CopyImage(content) => self.copy_image_async(ui, content),
            PreviewAction::SaveImage(pending) => self.prompt_image_save_as(ui, pending),
        }
    }

    /// 打开系统「图片另存为」对话框（结果在 `shell::prompts::collect_results` 收割）。
    pub(crate) fn prompt_image_save_as(&mut self, ui: &mut Ui<'_>, pending: PendingImageSave) {
        let name = pending.default_name.clone();
        self.pending_image_save = Some(pending);
        self.dialogs
            .open(ui, FileAction::SaveImage, FileRequest::SaveImage { name });
    }

    /// 保存对话框返回后写出图片（本地源复制原字节；远程/data URL 写 PNG）。
    pub(crate) fn save_image_as(&mut self, path: PathBuf) {
        let Some(pending) = self.pending_image_save.take() else {
            return;
        };
        let result = if let Some(source) = &pending.source {
            if source == &path {
                Ok(())
            } else {
                std::fs::read(source)
                    .and_then(|bytes| std::fs::write(&path, bytes))
                    .map_err(|error| error.to_string())
            }
        } else if let Some(content) = &pending.content {
            match png_source(content) {
                Some((width, height, pixels)) => encode_rgba_png(width, height, &pixels)
                    .and_then(|png| std::fs::write(&path, png).map_err(|error| error.to_string())),
                None => Err("no image data".to_owned()),
            }
        } else {
            Err("no image data".to_owned())
        };
        match result {
            Ok(()) => self.message = Some(t!("preview-image-saved").to_string()),
            Err(error) => {
                self.message = Some(t!("preview-image-save-failed", error = error).to_string())
            }
        }
    }

    /// 后台把图片编码为 PNG 并写入系统剪贴板（帧首 `poll_image_copy` 收割）。
    pub(crate) fn copy_image_async(&mut self, ui: &Ui<'_>, content: ImageContent) {
        let Some((width, height, pixels)) = png_source(&content) else {
            self.message = Some(t!("preview-image-copy-failed").to_string());
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let waker = ui.waker();
        std::thread::spawn(move || {
            let result = encode_rgba_png(width, height, &pixels);
            let _ = tx.send(result);
            waker.wake();
        });
        self.preview_image_copy = Some(rx);
    }

    /// 帧首收割图片复制结果：成功写入系统剪贴板并提示，失败提示原因。
    pub(crate) fn poll_image_copy(&mut self, ui: &mut Ui<'_>) {
        let Some(rx) = self.preview_image_copy.as_ref() else {
            return;
        };
        let outcome = match rx.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err("copy task lost".to_owned()))
            }
        };
        let Some(result) = outcome else {
            return;
        };
        self.preview_image_copy = None;
        match result {
            Ok(png) => match cpui::ClipboardImage::from_png(png) {
                Some(image) => {
                    ui.copy_image(image);
                    self.message = Some(t!("preview-image-copied").to_string());
                }
                None => {
                    self.message = Some(t!("preview-image-copy-failed").to_string());
                }
            },
            Err(_) => {
                self.message = Some(t!("preview-image-copy-failed").to_string());
            }
        }
    }
}

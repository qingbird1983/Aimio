//! 预览图片动作（Q-245）：右键菜单与查看器的异步剪贴板图片复制、图片另存为。
//!
//! PNG 编码与写盘规则在核心/工作区；这里只做 UI 线程编排（后台线程 + mpsc + waker）。

use std::path::{Path, PathBuf};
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
    /// 右键菜单「复制图片」：后台按需高清解码 + PNG 编码写入系统剪贴板
    /// （`content` 为场景快照，高清解码失败时作回退；审计 45 附录）。
    CopyImage {
        content: ImageContent,
        source: Option<PathBuf>,
        url: String,
    },
    /// 右键菜单「另存为…」：打开系统保存对话框。
    SaveImage(PendingImageSave),
}

/// 图片另存为的待写内容（系统保存对话框返回前暂存）。
pub(crate) struct PendingImageSave {
    /// 本地源文件：另存为写出原始字节（保留原格式）。
    pub source: Option<PathBuf>,
    /// 远程/data URL：写出已解码内容的 PNG。
    pub content: Option<ImageContent>,
    /// 原始 URL（远程/data 另存为时后台按需高清解码用；审计 45 附录）。
    pub url: String,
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
            PreviewAction::CopyImage {
                content,
                source,
                url,
            } => self.copy_image_async(ui, content, source, url),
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

    /// 保存对话框返回后写出图片（后台线程读/编码 + 原子写盘；帧首 `poll_image_save` 收割）。
    /// 本地源复制原字节；远程/data URL 写 PNG。审计 45·17：不再在 UI 渲染帧同步执行，
    /// 且写盘统一走 `aimio_config::write_atomic`（失败不留半截目标文件）。
    pub(crate) fn save_image_as(&mut self, path: PathBuf) {
        let Some(pending) = self.pending_image_save.take() else {
            return;
        };
        if pending.source.as_deref() == Some(path.as_path()) {
            self.message = Some(t!("preview-image-saved").to_string());
            return;
        }
        let payload = if let Some(source) = pending.source.clone() {
            Some(SavePayload::Source(source))
        } else {
            let fallback = pending.content.as_ref().and_then(png_source);
            if fallback.is_none() && pending.url.trim().is_empty() {
                None
            } else {
                Some(SavePayload::Image {
                    url: pending.url.clone(),
                    fallback,
                    cache_root: aimio_config::cache_dir(),
                    proxy: crate::settings::settings_proxy::effective_proxy(self),
                })
            }
        };
        let Some(payload) = payload else {
            self.message =
                Some(t!("preview-image-save-failed", error = "no image data").to_string());
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = write_saved_image(&payload, &path);
            let _ = tx.send(result);
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        self.preview_image_save = Some(rx);
    }

    /// 帧首收割图片另存结果：成功/失败提示。
    pub(crate) fn poll_image_save(&mut self) {
        let Some(rx) = self.preview_image_save.as_ref() else {
            return;
        };
        let outcome = match rx.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err("save task lost".to_owned()))
            }
        };
        let Some(result) = outcome else {
            return;
        };
        self.preview_image_save = None;
        match result {
            Ok(()) => self.message = Some(t!("preview-image-saved").to_string()),
            Err(error) => {
                self.message = Some(t!("preview-image-save-failed", error = error).to_string())
            }
        }
    }

    /// 后台按需高清解码并编码为 PNG 写入系统剪贴板（帧首 `poll_image_copy` 收割）。
    /// 优先按源（本地文件/data/远程）以查看器档（长边 2560）解码，失败退回场景快照
    /// 内容（审计 45 附录：不再复制预览显示分辨率的低清位图）。
    pub(crate) fn copy_image_async(
        &mut self,
        ui: &Ui<'_>,
        content: ImageContent,
        source: Option<PathBuf>,
        url: String,
    ) {
        let Some((width, height, pixels)) = png_source(&content) else {
            self.message = Some(t!("preview-image-copy-failed").to_string());
            return;
        };
        let cache_root = aimio_config::cache_dir();
        let proxy = crate::settings::settings_proxy::effective_proxy(self);
        let (tx, rx) = std::sync::mpsc::channel();
        let waker = ui.waker();
        std::thread::spawn(move || {
            let decoded = crate::preview::lightbox::load_for_actions(
                source.as_deref(),
                &url,
                cache_root.as_deref(),
                proxy.as_deref(),
            )
            .ok()
            .and_then(png_from_decoded);
            let result = match decoded {
                Some((width, height, pixels)) => encode_rgba_png(width, height, &pixels),
                None => encode_rgba_png(width, height, &pixels),
            };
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

/// 后台另存写盘载荷（只含 Send 数据：PNG 回退像素在 UI 线程提取；远程/data 源
/// 在后台按查看器档高清解码，审计 45 附录）。
enum SavePayload {
    Source(PathBuf),
    Image {
        url: String,
        fallback: Option<(u32, u32, Arc<[u8]>)>,
        cache_root: Option<PathBuf>,
        proxy: Option<String>,
    },
}

/// 从高清解码结果取 PNG 编码所需像素（GIF 取首帧）。
fn png_from_decoded(
    decoded: aimio_markdown::media::image::DecodedImage,
) -> Option<(u32, u32, Arc<[u8]>)> {
    use aimio_markdown::media::image::DecodedImage;
    match decoded {
        DecodedImage::Bitmap(raster) => {
            let (width, height) = raster.pixel_size();
            Some((width, height, raster.pixel_arc()))
        }
        DecodedImage::Gif { frames, .. } => {
            let frame = frames.first()?;
            let (width, height) = frame.pixels.pixel_size();
            Some((width, height, frame.pixels.pixel_arc()))
        }
    }
}

/// 后台另存写盘：本地源复制原字节 / 远程与 data 图按需高清解码后编码 PNG，统一原子写。
fn write_saved_image(payload: &SavePayload, path: &Path) -> Result<(), String> {
    match payload {
        SavePayload::Source(source) => {
            let bytes = std::fs::read(source).map_err(|error| error.to_string())?;
            aimio_config::write_atomic(path, &bytes).map_err(|error| error.to_string())
        }
        SavePayload::Image {
            url,
            fallback,
            cache_root,
            proxy,
        } => {
            let decoded = crate::preview::lightbox::load_for_actions(
                None,
                url,
                cache_root.as_deref(),
                proxy.as_deref(),
            )
            .ok()
            .and_then(png_from_decoded);
            let Some((width, height, pixels)) = decoded.or_else(|| fallback.clone()) else {
                return Err("no image data".to_owned());
            };
            let png = encode_rgba_png(width, height, &pixels)?;
            aimio_config::write_atomic(path, &png).map_err(|error| error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::media::image::RasterImage;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aimio-image-save-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn save_image_failure_keeps_existing_target_untouched() {
        // 审计 45·17：失败注入（源文件缺失）不破坏既有目标文件。
        let dir = temp_dir("fail");
        let target = dir.join("target.png");
        std::fs::write(&target, b"keep-me").expect("seed target");
        let payload = SavePayload::Source(dir.join("missing.png"));
        let error = write_saved_image(&payload, &target).expect_err("missing source fails");
        assert!(!error.is_empty());
        assert_eq!(std::fs::read(&target).unwrap(), b"keep-me");

        // 远程/data 内容编码 PNG 后原子替换成功。
        let content = ImageContent::Bitmap(
            RasterImage::from_rgba(1, 1, Arc::<[u8]>::from(vec![255, 0, 0, 255])).expect("raster"),
        );
        let (width, height, pixels) = png_source(&content).expect("png source");
        let payload = SavePayload::Image {
            url: String::new(),
            fallback: Some((width, height, pixels)),
            cache_root: None,
            proxy: None,
        };
        write_saved_image(&payload, &target).expect("png saved");
        let written = std::fs::read(&target).unwrap();
        assert!(written.starts_with(b"\x89PNG"), "PNG written atomically");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

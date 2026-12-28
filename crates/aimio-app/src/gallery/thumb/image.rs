//! 图片卡缩略图（Phase-28）：后台读盘 + 解码（PNG/JPEG/WebP/GIF 首帧/SVG），
//! 按卡缩略区宽度缩放；缓存随 `ThumbStore` 生命周期（离开宫格/换目录清空），
//! 不阻塞 UI 帧（规范 12）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::UNIX_EPOCH;

use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::decode::{DecodedImage, ScaleTo, decode_bytes_scaled_raw};
use aimio_workspace::FileKind;
use cpui::{Rect, Ui};

use crate::md_base::{CpuiCodec, cpui_bitmap};

/// 源图片读取上限（与查看器口径一致：256 MiB）。
const MAX_SOURCE_BYTES: u64 = 256 * 1024 * 1024;
/// 缩略目标宽上限（像素）：避免超宽卡片把缩略位图做得过大。
const MAX_TARGET_WIDTH: u32 = 1024;

#[derive(Default)]
pub(crate) struct ImageThumbs {
    entries: HashMap<PathBuf, ImageThumb>,
}

#[derive(Default)]
struct ImageThumb {
    stamp: (Option<u128>, u64),
    target_w: u32,
    content: Option<Rc<ImageContent>>,
    pending: Option<Receiver<Result<DecodedImage, ()>>>,
    failed: bool,
}

impl ImageThumbs {
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// 是否有图片缩略在后台解码（测试等待判据）。
    pub(crate) fn pending(&self) -> bool {
        self.entries.values().any(|entry| entry.pending.is_some())
    }

    /// 在卡片缩略区 `area` 渲染 `path` 的图片缩略图；未解码完成/失败画图片类型占位。
    pub(crate) fn render(&mut self, ui: &mut Ui<'_>, path: &Path, area: Rect, defer: bool) {
        if area.w < 8. || area.h < 8. {
            return;
        }
        self.poll();
        let stamp = file_stamp(path);
        let target_w = (area.w.round() as u32).clamp(16, MAX_TARGET_WIDTH);
        let entry = self.entries.entry(path.to_path_buf()).or_default();
        if entry.stamp != stamp {
            *entry = ImageThumb {
                stamp,
                ..ImageThumb::default()
            };
        }
        let stale = entry.target_w == 0
            || (entry.target_w as f32 - target_w as f32).abs() > (target_w as f32 * 0.25).max(8.);
        let should_load = !defer
            && entry.pending.is_none()
            && !entry.failed
            && (entry.content.is_none() || (stale && entry.target_w != 0));
        if should_load {
            entry.target_w = target_w;
            entry.pending = Some(spawn_decode(path.to_path_buf(), target_w, ui.waker()));
        }
        let content = entry.content.clone();
        if let Some(content) = content {
            draw_thumb(ui, &content, area);
        } else {
            super::state::render_placeholder_kind(ui, area, FileKind::Image);
        }
    }

    fn poll(&mut self) {
        for entry in self.entries.values_mut() {
            let Some(rx) = &entry.pending else { continue };
            match rx.try_recv() {
                Ok(Ok(decoded)) => {
                    entry.content = Some(Rc::new(decoded.into_content()));
                    entry.pending = None;
                    entry.failed = false;
                }
                Ok(Err(())) | Err(TryRecvError::Disconnected) => {
                    entry.pending = None;
                    if entry.content.is_none() {
                        entry.failed = true;
                    }
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

fn file_stamp(path: &Path) -> (Option<u128>, u64) {
    let meta = std::fs::metadata(path).ok();
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    (mtime, meta.as_ref().map(|m| m.len()).unwrap_or(0))
}

fn spawn_decode(
    path: PathBuf,
    width: u32,
    waker: cpui::Waker,
) -> Receiver<Result<DecodedImage, ()>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = std::fs::metadata(&path)
            .ok()
            .filter(|meta| meta.len() <= MAX_SOURCE_BYTES)
            .and_then(|_| std::fs::read(&path).ok())
            .and_then(|bytes| {
                decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(width)), &CpuiCodec).ok()
            })
            .ok_or(());
        let _ = tx.send(result);
        waker.wake();
    });
    rx
}

/// 在缩略区内按 contain 居中绘制（不裁切；GIF 只画首帧）。
fn draw_thumb(ui: &mut Ui<'_>, content: &ImageContent, area: Rect) {
    let (iw, ih) = content.size();
    if iw <= 0. || ih <= 0. {
        return;
    }
    let scale = (area.w / iw).min(area.h / ih);
    let w = (iw * scale).max(1.);
    let h = (ih * scale).max(1.);
    let x = area.x + (area.w - w) * 0.5;
    let y = area.y + (area.h - h) * 0.5;
    ui.column()
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h)
        .disabled(true)
        .children(|ui| match content {
            ImageContent::Bitmap(raster) => {
                if let Some(bitmap) = cpui_bitmap(raster) {
                    let _ = ui.image(&bitmap).size(w, h);
                }
            }
            ImageContent::Gif(animation) => {
                if let Some(frame) = animation.frames.first()
                    && let Some(bitmap) = cpui_bitmap(&frame.pixels)
                {
                    let _ = ui.image(&bitmap).size(w, h);
                }
            }
        });
}

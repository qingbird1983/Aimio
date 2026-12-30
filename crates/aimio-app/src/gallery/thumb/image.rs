//! 图片卡缩略图（Phase-28）：后台读盘 + 解码（PNG/JPEG/WebP/GIF 首帧/SVG），
//! 按卡缩略区宽度缩放；缓存随 `ThumbStore` 生命周期（离开宫格/换目录清空），
//! 不阻塞 UI 帧（规范 12）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Instant, UNIX_EPOCH};

use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::decode::{DecodedImage, ScaleTo, decode_bytes_scaled_raw};
use aimio_workspace::FileKind;
use cpui::{Rect, Ui};

use crate::md_base::{CpuiCodec, cpui_bitmap};

/// 源图片读取上限（与查看器口径一致：256 MiB）。
const MAX_SOURCE_BYTES: u64 = 256 * 1024 * 1024;
/// 缩略目标宽上限（像素）：避免超宽卡片把缩略位图做得过大。
const MAX_TARGET_WIDTH: u32 = 1024;
/// 容量兜底（审计 40·1）：条数上限，与 md 微缩 `MAX_DOCS` 同量级。
const MAX_ENTRIES: usize = 128;
/// 容量兜底（审计 40·1 / Q-243）：按**存储位图**字节记账（缩略已按目标宽 ≤1024 解码），
/// 64 MB 约容纳数百张缩略，滚过的更早条目按就绪序逐出。
const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;
/// 同时在途解码上限（审计 40·1）：限制峰值内存（源字节 + 解码输出）与线程数。
const MAX_IN_FLIGHT: usize = 8;
/// stamp 重查最小间隔（审计 40·12）：render 每帧调用，避免每帧对每卡同步 `fs::metadata`。
const STAMP_MIN_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct ImageThumbs {
    entries: HashMap<PathBuf, ImageThumb>,
    /// 已就绪条目的估算字节合计（enforce_bounds 用）。
    total_bytes: usize,
    /// 就绪顺序计数（越小的越早，逐出时先删）。
    ready_counter: u64,
    /// 在途解码线程数（spawn +1，收割 -1）。
    in_flight: usize,
}

#[derive(Default)]
struct ImageThumb {
    stamp: (Option<u128>, u64),
    target_w: u32,
    content: Option<Rc<ImageContent>>,
    /// 跨帧复用的 cpui 位图（每帧新建会换 key，被当作新图片反复缩放上传/重绘）。
    bitmap: Option<cpui::Bitmap>,
    pending: Option<Receiver<Result<DecodedImage, ()>>>,
    failed: bool,
    /// content 就绪时的顺序号（0 = 未就绪，不参与逐出排序）。
    ready_seq: u64,
    /// 上次 stamp 检查时刻（节流每帧同步 stat）。
    last_stamp_at: Option<Instant>,
}

impl ImageThumbs {
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.total_bytes = 0;
        self.in_flight = 0;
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
        let target_w = (area.w.round() as u32).clamp(16, MAX_TARGET_WIDTH);
        // 每帧进入但 stat 至少间隔 1s（审计 40·12）；首次必查。
        let now = Instant::now();
        if stamp_due(self.entries.get(path).and_then(|e| e.last_stamp_at), now) {
            let stamp = file_stamp(path);
            let entry = self.entries.entry(path.to_path_buf()).or_default();
            entry.last_stamp_at = Some(now);
            if entry.stamp != stamp {
                let fresh = ImageThumb {
                    stamp,
                    last_stamp_at: entry.last_stamp_at,
                    ..ImageThumb::default()
                };
                let path = path.to_path_buf();
                self.replace_entry(&path, fresh);
            }
        }
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        let stale = entry.target_w == 0
            || (entry.target_w as f32 - target_w as f32).abs() > (target_w as f32 * 0.25).max(8.);
        let should_load = !defer
            && self.in_flight < MAX_IN_FLIGHT
            && entry.pending.is_none()
            && !entry.failed
            && (entry.content.is_none() || (stale && entry.target_w != 0));
        if should_load {
            entry.target_w = target_w;
            entry.pending = Some(spawn_decode(path.to_path_buf(), target_w, ui.waker()));
            self.in_flight += 1;
        }
        let content = entry.content.clone();
        let bitmap = entry.bitmap.clone();
        if let (Some(content), Some(bitmap)) = (content, bitmap) {
            draw_thumb(ui, &content, &bitmap, area);
        } else {
            super::state::render_placeholder_kind(ui, area, FileKind::Image);
        }
    }

    fn poll(&mut self) {
        let mut ready_bytes: usize = 0;
        for entry in self.entries.values_mut() {
            let Some(rx) = &entry.pending else { continue };
            match rx.try_recv() {
                Ok(Ok(decoded)) => {
                    let content = Rc::new(decoded.into_content());
                    ready_bytes += content.bytes();
                    entry.bitmap = content_bitmap(&content);
                    entry.content = Some(content);
                    entry.pending = None;
                    entry.failed = false;
                    self.in_flight = self.in_flight.saturating_sub(1);
                    self.ready_counter += 1;
                    entry.ready_seq = self.ready_counter;
                }
                Ok(Err(())) | Err(TryRecvError::Disconnected) => {
                    entry.pending = None;
                    self.in_flight = self.in_flight.saturating_sub(1);
                    if entry.content.is_none() {
                        entry.failed = true;
                    }
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if ready_bytes == 0 {
            return;
        }
        self.total_bytes += ready_bytes;
        self.enforce_bounds();
    }

    /// 容量兜底（审计 40·1）：超条数/字节上限时淘汰最早就绪的条目
    ///（与 md 微缩 `ThumbStore::enforce_bounds` 同思路；在途条目不淘汰）。
    fn enforce_bounds(&mut self) {
        while self.entries.len() > MAX_ENTRIES || self.total_bytes > MAX_TOTAL_BYTES {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.pending.is_none() && entry.ready_seq > 0)
                .min_by_key(|(_, entry)| entry.ready_seq)
                .map(|(path, _)| path.clone())
            else {
                break;
            };
            self.remove_entry(&oldest);
        }
    }

    /// 整体替换条目（stamp 变化重置）：同步扣减旧条目的预算字节与在途名额。
    fn replace_entry(&mut self, path: &Path, fresh: ImageThumb) {
        if let Some(old) = self.entries.insert(path.to_path_buf(), fresh) {
            if old.pending.is_some() {
                self.in_flight = self.in_flight.saturating_sub(1);
            }
            if let Some(content) = &old.content {
                self.total_bytes = self.total_bytes.saturating_sub(content.bytes());
            }
        }
    }

    /// 移除条目并同步预算字节。
    fn remove_entry(&mut self, path: &Path) {
        if let Some(old) = self.entries.remove(path)
            && let Some(content) = &old.content
        {
            self.total_bytes = self.total_bytes.saturating_sub(content.bytes());
        }
    }
}

/// 存储位图 → cpui 位图（GIF 取首帧）；与 content 同生命周期只建一次。
fn content_bitmap(content: &ImageContent) -> Option<cpui::Bitmap> {
    match content {
        ImageContent::Bitmap(raster) => cpui_bitmap(raster),
        ImageContent::Gif(animation) => animation
            .frames
            .first()
            .and_then(|frame| cpui_bitmap(&frame.pixels)),
    }
}

/// stamp 是否到期重查：无记录必查；距上次不足最小间隔跳过（render 每帧进入）。
fn stamp_due(last: Option<Instant>, now: Instant) -> bool {
    match last {
        Some(t) => now.duration_since(t) >= STAMP_MIN_INTERVAL,
        None => true,
    }
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod image_tests;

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
fn draw_thumb(ui: &mut Ui<'_>, content: &ImageContent, bitmap: &cpui::Bitmap, area: Rect) {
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
        .children(|ui| {
            let _ = ui.image(bitmap).size(w, h);
        });
}

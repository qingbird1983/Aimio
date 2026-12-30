//! 缩略图状态（Q-244 统一缩略图部门）：所有卡片缩略内容（文档/文件夹前纸/图片）统一产出
//! **固定低清位图**并进同一张缓存表；卡片只贴位图（+ 骨架/占位），窗口缩放只缩放位图，
//! 不重解码/不重排版。统一按实际位图字节记账（32 MiB / 256 条，LRU 且保护本帧在用）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use aimio_markdown::document::RichDoc;
use aimio_markdown::media::image::RasterImage;
use aimio_workspace::FileKind;
use cpui::{Rect, Ui};

use crate::md_base::cpui_bitmap;

use super::draw::{ThumbBitmap, draw_contained, draw_folder_front, render_placeholder_kind};
use super::image::{file_stamp, spawn_image_decode, stamp_due};
use super::prefetch::PrefetchState;
use super::scale::{FontsKey, ThumbParams, ThumbVariant};

pub(crate) use super::parse::{build_thumb_rich, parse_document};

/// 淡入窗口（沿用 aimio-gallery 规格）。
pub(crate) const REVEAL: Duration = aimio_gallery::REVEAL;
/// 统一缩略缓存预算：总字节按实际 RGBA 位图计，条数兜底。
pub(crate) const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 256;
/// 每帧最多离屏栅格化的文档数（首次补齐 / 远程徽标重试共用）。
const RASTER_BUDGET: u32 = 2;
/// 每帧最多重栅格化的远程 retry 卡数（独立于 RASTER_BUDGET，让位新卡）。
const RETRY_BUDGET: u32 = 1;
/// 同时在途的图片缩略解码线程上限。
const MAX_IMAGE_IN_FLIGHT: usize = 4;
/// 拉宽/拉窄停止多久后解除冻结（期间预取任务窗口不动，见 `prefetch::poll`）。
const RESIZE_SETTLE: Duration = Duration::from_millis(120);

/// 缩略内容类别（同一缓存表内区分文档/图片的清理与统计口径）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ThumbKind {
    Doc,
    Image,
}

/// 远程徽标未决时保留的前缀模型：下一轮栅格化补图后释放。
/// `ready_at` 为下次允许重栅格化的帧时钟（退避等待期内不重复栅格化）。
struct RemoteRetry {
    rich: RichDoc,
    base: PathBuf,
    ready_at: Duration,
}

enum State {
    /// 文档解析完成、等待离屏栅格化。
    DocPending {
        rich: RichDoc,
        base: PathBuf,
    },
    /// 解析失败 / 空文档（卡片显示异常占位）。
    DocFailed,
    /// 图片条目已建、等待启动后台解码。
    ImageQueued,
    ImagePending(Receiver<Result<RasterImage, ()>>),
    ImageFailed,
    /// 位图就绪；`retry` = 远程徽标未决、保留前缀模型等重栅格化。
    Ready {
        image: Rc<ThumbBitmap>,
        retry: Option<RemoteRetry>,
    },
}

struct Entry {
    kind: ThumbKind,
    /// 文档条目已栅格化用的档位（`None` = 尚未栅格化）；请求档位不同则丢弃重建。
    variant: Option<ThumbVariant>,
    modified: Option<SystemTime>,
    state: State,
    /// 就绪帧时钟（`ui.elapsed`）；用于 180ms 淡入。`None` 视为立即显示。
    revealed_at: Option<Duration>,
    last_used: u64,
    last_stamp_at: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct ThumbStore {
    /// 当前绑定的宫格目录（`None` = 未进入宫格/已离场，缓存应为空）。
    pub(super) dir: Option<PathBuf>,
    entries: HashMap<PathBuf, Entry>,
    total_bytes: usize,
    pub(super) prefetch: PrefetchState,
    /// 上一帧网格体宽（用于检测窗口/侧栏尺寸变化）。
    last_body: Option<f32>,
    last_resize_at: Option<Duration>,
    resizing: bool,
    frame_seq: u64,
    last_budget_now: Option<Duration>,
    raster_budget: u32,
    /// 每帧重栅格化（远程 retry）独立小预算：不抢未栅格化新卡的 RASTER_BUDGET。
    retry_budget: u32,
    render_key: Option<u64>,
    fonts_key: FontsKey,
}

impl ThumbStore {
    /// 每帧帧首由宫格调用：更新「正在调整尺寸 / 已稳定」状态；返回需要在多久后补一帧
    /// 让稳定判定落地（拖动停止后解除冻结，恢复预取任务窗口）。
    pub(crate) fn begin_frame(&mut self, now: Duration, body: f32) -> Option<Duration> {
        self.frame_seq = self.frame_seq.wrapping_add(1).max(1);
        self.raster_budget = RASTER_BUDGET;
        self.retry_budget = RETRY_BUDGET;
        let wake = self.update_resizing(now, body);
        self.enforce_bounds();
        wake
    }

    fn update_resizing(&mut self, now: Duration, body: f32) -> Option<Duration> {
        let Some(previous) = self.last_body else {
            self.last_body = Some(body);
            self.resizing = false;
            return None;
        };
        if (previous - body).abs() > 0.5 {
            self.last_body = Some(body);
            self.last_resize_at = Some(now);
            self.resizing = true;
        } else if self.resizing
            && self
                .last_resize_at
                .is_some_and(|at| now.saturating_sub(at) >= RESIZE_SETTLE)
        {
            self.resizing = false;
            self.last_resize_at = None;
        }
        if self.resizing {
            let at = self.last_resize_at.unwrap_or(now);
            let remaining = RESIZE_SETTLE
                .saturating_sub(now.saturating_sub(at))
                .max(Duration::from_millis(1));
            return Some(remaining);
        }
        None
    }

    /// 当前是否处于改宽冻结期（期间预取暂停任务窗口更新与后台解析）。
    pub(crate) fn is_resizing(&self) -> bool {
        self.resizing
    }

    /// 缩略渲染键（主题/排版偏好/字体）：变化时整批缓存作废重建。
    pub(crate) fn sync_render_key(&mut self, key: u64, fonts_key: FontsKey) {
        let changed = self.render_key != Some(key) || self.fonts_key != fonts_key;
        if self.render_key.is_some() && changed {
            self.clear_all();
        }
        self.render_key = Some(key);
        self.fonts_key = fonts_key;
    }

    /// 文档卡片缩略（旧签名薄包装：允许栅格化；测试用）。
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        area: Rect,
        params: &ThumbParams,
        now: Duration,
        animate: bool,
        defer: bool,
        remote: Option<&mut crate::md_base::remote::RemoteImages>,
    ) -> bool {
        self.render_doc(
            ui,
            path,
            ThumbVariant::Doc,
            area,
            params,
            now,
            animate,
            defer,
            true,
            remote,
        )
    }

    /// 在卡片缩略区 `area` 画文档/文件夹前纸缩略图（按 `variant` 固定档位栅格化）；
    /// 返回是否已处理（`true` = 已画骨架/位图；`false` = 解析失败/空文档，由调用方画异常占位）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_doc(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        variant: ThumbVariant,
        area: Rect,
        params: &ThumbParams,
        now: Duration,
        animate: bool,
        defer: bool,
        allow_raster: bool,
        remote: Option<&mut crate::md_base::remote::RemoteImages>,
    ) -> bool {
        if area.w < 8. || area.h < 8. {
            return false;
        }
        self.budget_tick(now);
        self.touch(path);
        let stale_variant = self.entries.get(path).is_some_and(|entry| {
            entry.kind == ThumbKind::Doc && entry.variant.is_some_and(|used| used != variant)
        });
        if stale_variant {
            self.remove_entry(path);
        }
        let (fresh_needed, retry_ready_at) = match self.entries.get(path) {
            Some(entry) if entry.kind == ThumbKind::Doc => match &entry.state {
                State::DocPending { .. } => (true, None),
                State::Ready {
                    retry: Some(retry), ..
                } => (false, Some(retry.ready_at)),
                _ => (false, None),
            },
            _ => (false, None),
        };
        let retry_ready = retry_ready_at.is_some_and(|at| now >= at);
        let has_fresh_pending = self.entries.iter().any(|(other, entry)| {
            other.as_path() != path
                && entry.kind == ThumbKind::Doc
                && matches!(entry.state, State::DocPending { .. })
        });
        if allow_raster && !defer {
            if fresh_needed && self.raster_budget > 0 {
                self.raster_budget -= 1;
                self.rasterize_entry(ui, path, variant, params, now, remote);
            } else if retry_ready
                && !has_fresh_pending
                && self.raster_budget > 0
                && self.retry_budget > 0
            {
                // retry 让位给未栅格化卡（不优先消耗 RASTER_BUDGET；审计 45·12）。
                self.raster_budget -= 1;
                self.retry_budget -= 1;
                self.rasterize_entry(ui, path, variant, params, now, remote);
            } else if let Some(ready_at) = retry_ready_at
                && !retry_ready
                && let Some(remaining) = ready_at.checked_sub(now)
            {
                // 退避/节流等待期内不重栅格化，只预约到期补一帧。
                ui.request_repaint_after(remaining);
            }
        }
        let (ready, revealed_at, failed) = match self.entries.get(path) {
            Some(entry) => match &entry.state {
                State::Ready { image, .. } => (Some(Rc::clone(image)), entry.revealed_at, false),
                State::DocFailed => (None, None, true),
                _ => (None, None, false),
            },
            None => (None, None, false),
        };
        if failed {
            return false;
        }
        let progress = match &ready {
            Some(_) if animate => revealed_at
                .map(|at| {
                    (now.saturating_sub(at).as_secs_f32() / REVEAL.as_secs_f32()).clamp(0., 1.)
                })
                .unwrap_or(1.),
            _ => 1.,
        };
        super::skeleton::render(ui, area, if ready.is_some() { 1. - progress } else { 1. });
        if let Some(image) = ready {
            if variant == ThumbVariant::FolderFront {
                draw_folder_front(ui, area, &image, progress);
            } else {
                draw_contained(ui, area, &image, progress);
            }
            if progress < 1. && animate {
                ui.request_repaint();
            }
        }
        true
    }

    /// 图片卡片缩略：后台按固定 256 宽解码（GIF 仅首帧），未就绪/失败画图片类型占位。
    pub(crate) fn render_image(&mut self, ui: &mut Ui<'_>, path: &Path, area: Rect, defer: bool) {
        if area.w < 8. || area.h < 8. {
            return;
        }
        self.poll_images();
        self.touch(path);
        let seq = self.frame_seq.max(1);
        let now_inst = Instant::now();
        let needs_stamp = match self.entries.get(path) {
            Some(entry) if entry.kind == ThumbKind::Image => {
                stamp_due(entry.last_stamp_at, now_inst)
            }
            _ => true,
        };
        if needs_stamp {
            let (modified, _) = file_stamp(path);
            let same = self
                .entries
                .get(path)
                .is_some_and(|entry| entry.kind == ThumbKind::Image && entry.modified == modified);
            if same {
                if let Some(entry) = self.entries.get_mut(path) {
                    entry.last_stamp_at = Some(now_inst);
                }
            } else {
                self.replace_entry(
                    path.to_path_buf(),
                    Entry {
                        kind: ThumbKind::Image,
                        variant: None,
                        modified,
                        state: State::ImageQueued,
                        revealed_at: None,
                        last_used: seq,
                        last_stamp_at: Some(now_inst),
                    },
                );
            }
        }
        let can_spawn = !defer && self.image_in_flight() < MAX_IMAGE_IN_FLIGHT;
        if can_spawn
            && let Some(entry) = self.entries.get_mut(path)
            && entry.kind == ThumbKind::Image
            && matches!(entry.state, State::ImageQueued)
        {
            entry.state = State::ImagePending(spawn_image_decode(path.to_path_buf(), ui.waker()));
        }
        let ready = match self.entries.get(path) {
            Some(entry) => match &entry.state {
                State::Ready { image, .. } => Some(Rc::clone(image)),
                _ => None,
            },
            None => None,
        };
        if let Some(image) = ready {
            draw_contained(ui, area, &image, 1.0);
        } else {
            render_placeholder_kind(ui, area, FileKind::Image);
        }
    }

    fn budget_tick(&mut self, now: Duration) {
        if self.last_budget_now != Some(now) {
            self.last_budget_now = Some(now);
            self.raster_budget = RASTER_BUDGET;
            self.retry_budget = RETRY_BUDGET;
            if self.frame_seq == 0 {
                self.frame_seq = 1;
            }
        }
    }

    fn touch(&mut self, path: &Path) {
        let seq = self.frame_seq.max(1);
        if let Some(entry) = self.entries.get_mut(path) {
            entry.last_used = seq;
        }
    }

    fn poll_images(&mut self) {
        let mut ready: Vec<(PathBuf, RasterImage)> = Vec::new();
        let mut failed: Vec<PathBuf> = Vec::new();
        for (path, entry) in self.entries.iter_mut() {
            if let State::ImagePending(rx) = &entry.state {
                match rx.try_recv() {
                    Ok(Ok(raster)) => ready.push((path.clone(), raster)),
                    Ok(Err(())) | Err(TryRecvError::Disconnected) => failed.push(path.clone()),
                    Err(TryRecvError::Empty) => {}
                }
            }
        }
        let mut inserted = false;
        for (path, raster) in ready {
            let Some(bitmap) = cpui_bitmap(&raster) else {
                failed.push(path);
                continue;
            };
            let bytes = raster.byte_len();
            let image = Rc::new(ThumbBitmap {
                bitmap,
                bytes,
                a11y: Vec::new(),
            });
            if let Some(entry) = self.entries.get_mut(&path)
                && matches!(entry.state, State::ImagePending(_))
            {
                entry.state = State::Ready { image, retry: None };
                entry.revealed_at = None;
                self.total_bytes = self.total_bytes.saturating_add(bytes);
                inserted = true;
            }
        }
        for path in failed {
            if let Some(entry) = self.entries.get_mut(&path)
                && matches!(entry.state, State::ImagePending(_))
            {
                entry.state = State::ImageFailed;
            }
        }
        if inserted {
            self.enforce_bounds();
        }
    }

    fn image_in_flight(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| matches!(entry.state, State::ImagePending(_)))
            .count()
    }

    fn enforce_bounds(&mut self) {
        while self.total_bytes > MAX_BYTES || self.entries.len() > MAX_ENTRIES {
            let frame = self.frame_seq.max(1);
            let victim = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.last_used != frame)
                .filter(|(_, entry)| !matches!(entry.state, State::ImagePending(_)))
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(path, _)| path.clone());
            let Some(path) = victim else {
                break;
            };
            self.remove_entry(&path);
        }
    }

    fn remove_entry(&mut self, path: &Path) {
        if let Some(entry) = self.entries.remove(path)
            && let State::Ready { image, .. } = &entry.state
        {
            self.total_bytes = self.total_bytes.saturating_sub(image.bytes);
        }
    }

    fn replace_entry(&mut self, path: PathBuf, entry: Entry) {
        let new_bytes = match &entry.state {
            State::Ready { image, .. } => image.bytes,
            _ => 0,
        };
        if let Some(old) = self.entries.insert(path, entry)
            && let State::Ready { image, .. } = &old.state
        {
            self.total_bytes = self.total_bytes.saturating_sub(image.bytes);
        }
        self.total_bytes = self.total_bytes.saturating_add(new_bytes);
    }

    /// 原地清空：当前目录位图缓存 + 取消在途任务（Q-158）。
    pub(super) fn clear_all(&mut self) {
        self.prefetch.cancel();
        self.entries.clear();
        self.entries.shrink_to_fit();
        self.total_bytes = 0;
        self.last_body = None;
        self.last_resize_at = None;
        self.resizing = false;
        self.raster_budget = RASTER_BUDGET;
        self.retry_budget = RETRY_BUDGET;
        self.last_budget_now = None;
    }

    /// 是否仍有在途缩略图预取（测试等待卡片画面稳定用）。
    pub(crate) fn prefetch_in_flight(&self) -> bool {
        self.prefetch.in_flight()
    }

    /// 是否仍有图片缩略在后台解码（测试等待判据）。
    pub(crate) fn images_pending(&self) -> bool {
        self.image_in_flight() > 0
    }
}

/// 估算/记账用：位图实际字节（RGBA 每像素 4 字节）。
fn bitmap_bytes(bitmap: &cpui::Bitmap) -> usize {
    let (w, h) = bitmap.size();
    (w as usize).saturating_mul(h as usize).saturating_mul(4)
}

#[path = "state_doc.rs"]
mod doc;

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "image_tests.rs"]
mod image_tests;

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod pipeline_tests;

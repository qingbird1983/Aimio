//! 远程图片会话（Phase-3 W3）：后台线程经 `aimio-update` 下载到磁盘缓存，
//! `mpsc` + `ui.waker()` 唤醒重绘；进入可见块触发；会话内失败/下载中各去重一次。
//!
//! 网络只在 `aimio-update`；本模块只调度缓存读取与解码消费。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use cpui::Ui;

use crate::preview::document_theme::ReadingStyle;
use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::decode::{self, DecodedImage, ScaleTo};
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::md_image::{
    ImageContent, ImageOptions, display_max_px, draw_content, render_placeholder,
};

/// 解码位图内存预算（只存显示尺寸后收紧到 16 MiB；单张超预算条目记入 `oversized`）。
const REMOTE_IMAGE_CACHE_BYTES: usize = 16 * 1024 * 1024;
/// 超预算条目的总字节预算：至少容纳两张单张上限（8M px = 32 MiB）的大图，
/// 避免同屏两张超预算图互相覆盖、每帧在 UI 线程同步重解码。
const REMOTE_OVERSIZED_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// 同时在飞的下载线程上限（审计 16·13）：一屏滚过大量未缓存图时不再瞬间
/// spawn 成百线程压满代理/触发远端限流；满额时该 URL 下帧仍缺失即再尝试。
const REMOTE_IMAGE_MAX_INFLIGHT: usize = 4;

struct ReadyEntry {
    content: ImageContent,
    bytes: usize,
    tick: u64,
    /// 解码时使用的目标显示宽度；显示变宽且磁盘缓存还在时据此升级重解码（审计 20·4）。
    px: u32,
}

/// 单张解码字节数超过常规预算的远程图：独立归属，按总预算 LRU。
struct OversizedEntry {
    content: ImageContent,
    bytes: usize,
    px: u32,
    tick: u64,
}

enum Entry {
    Pending(Receiver<Result<PathBuf, String>>),
    Ready(ReadyEntry),
    Failed(String),
}

/// 远程图片会话状态（App 字段，经 `CodeCtx.remote` 传入渲染链）。
pub(crate) struct RemoteImages {
    entries: HashMap<String, Entry>,
    bytes: usize,
    tick: u64,
    oversized: HashMap<String, OversizedEntry>,
    oversized_bytes: usize,
    budget: usize,
    /// 在飞下载线程数：spawn 前 +1、线程收尾 -1（线程侧持有，条目被清也不泄漏）。
    inflight: Arc<AtomicUsize>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
    pruned_for: Option<PathBuf>,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            tick: 0,
            oversized: HashMap::new(),
            oversized_bytes: 0,
            budget: REMOTE_IMAGE_CACHE_BYTES,
            inflight: Arc::new(AtomicUsize::new(0)),
            proxy: None,
            cache_root: None,
            pruned_for: None,
        }
    }
}

impl RemoteImages {
    /// 每帧由调用方刷新当前代理与缓存根目录（配置改动当帧生效）；首次拿到缓存根时清理一次。
    pub(crate) fn configure(&mut self, proxy: Option<String>, cache_root: Option<PathBuf>) {
        if cache_root.is_some() && self.pruned_for != cache_root {
            if let Some(root) = &cache_root {
                aimio_update::prune_remote_image_cache(root);
            }
            self.pruned_for = cache_root.clone();
        }
        self.proxy = proxy;
        self.cache_root = cache_root;
    }

    /// 丢弃会话内全部条目（切文档 / 清文档时调用）：`Ready` 持有的是解码后的 RGBA
    /// 位图（可达下载文件体积的数倍），App 级只增不减会让内存随浏览单调增长
    /// （审计 13·22）。磁盘缓存（LRU）在,重新打开同一文档不费网络。
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.oversized.clear();
        self.oversized_bytes = 0;
    }

    /// 插入一条解码结果（磁盘缓存命中与下载完成共用）：预算内做 LRU 淘汰，
    /// 单张超预算进 `oversized`（按总预算 LRU，允许多张并存）——绝不把同一位图
    /// 每帧重新解码（审计 16·1 / 审计 23·2）。
    fn insert_ready(&mut self, url: &str, content: ImageContent, px: u32) {
        self.insert_ready_with_budget(url, content, px, self.budget);
    }

    fn insert_ready_with_budget(
        &mut self,
        url: &str,
        content: ImageContent,
        px: u32,
        budget: usize,
    ) {
        // 同 URL 重解码升级时旧条目（或旧 oversized 项）先清掉，避免字节账重复计。
        if let Some(Entry::Ready(old)) = self.entries.remove(url) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        if let Some(old) = self.oversized.remove(url) {
            self.oversized_bytes = self.oversized_bytes.saturating_sub(old.bytes);
        }
        let size = content.bytes();
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if size > budget {
            self.oversized_bytes = self.oversized_bytes.saturating_add(size);
            self.oversized.insert(
                url.to_owned(),
                OversizedEntry {
                    content,
                    bytes: size,
                    px,
                    tick,
                },
            );
            self.enforce_oversized_bounds();
            return;
        }
        while self.bytes + size > budget
            && let Some(oldest) = self
                .entries
                .iter()
                .filter_map(|(key, entry)| match entry {
                    Entry::Ready(ready) => Some((key.clone(), ready.tick)),
                    _ => None,
                })
                .min_by_key(|(_, tick)| *tick)
                .map(|(key, _)| key)
        {
            if let Some(Entry::Ready(removed)) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
        self.bytes += size;
        self.entries.insert(
            url.to_owned(),
            Entry::Ready(ReadyEntry {
                content,
                bytes: size,
                tick,
                px,
            }),
        );
    }

    /// 超预算条目按总预算淘汰最久未使用项；只剩一条时允许单张超预算独占。
    fn enforce_oversized_bounds(&mut self) {
        while self.oversized.len() > 1 && self.oversized_bytes > REMOTE_OVERSIZED_CACHE_BYTES {
            let Some(oldest) = self
                .oversized
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(removed) = self.oversized.remove(&oldest) {
                self.oversized_bytes = self.oversized_bytes.saturating_sub(removed.bytes);
            }
        }
    }

    /// 本次渲染是否允许起下载线程：在飞未满即可。
    fn admit_download(&mut self) -> bool {
        self.inflight.load(Ordering::SeqCst) < REMOTE_IMAGE_MAX_INFLIGHT
    }
}

/// 远程图片状态（判定与读取分开，统一基座覆盖层与旧预览共用加载状态机）。
pub(crate) enum RemoteState {
    Ready(ImageContent),
    Pending,
    Failed,
}

/// 触发/轮询远程图片加载并返回当前状态（缓存命中、下载发起、在途轮询；不绘制）。
pub(crate) fn poll(
    ui: &mut Ui<'_>,
    url: &str,
    max_px: u32,
    still: bool,
    remote: &mut RemoteImages,
) -> RemoteState {
    sync(remote, ui, url, max_px, still);
    if let Some(oversized) = remote.oversized.get(url) {
        return RemoteState::Ready(oversized.content.clone());
    }
    match remote.entries.get(url) {
        Some(Entry::Ready(ready)) => RemoteState::Ready(ready.content.clone()),
        Some(Entry::Pending(_)) => RemoteState::Pending,
        Some(Entry::Failed(_)) => RemoteState::Failed,
        None => RemoteState::Pending,
    }
}

fn sync(remote: &mut RemoteImages, ui: &mut Ui<'_>, url: &str, max_px: u32, still: bool) {
    // 单张超预算的大图常驻 oversized 表（同 URL 命中直接复用，不重复解码）。
    // 显示变宽（切分栏→预览 / 拉宽窗口）而缓存是按更小宽度解码的：从磁盘缓存重解码升级。
    let needs_upgrade = match remote.entries.get(url) {
        Some(Entry::Ready(ready)) => ready.px < max_px,
        _ => false,
    } || remote
        .oversized
        .get(url)
        .is_some_and(|entry| entry.px < max_px);
    if needs_upgrade
        && let Some(root) = remote.cache_root.clone()
        && let Some(bytes) = aimio_update::read_cached_remote_image(&root, url)
        && let Ok(decoded) = decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)))
    {
        remote.insert_ready(url, decoded.into_content(), max_px);
    }
    if remote.oversized.contains_key(url) {
        return;
    }
    if !remote.entries.contains_key(url) {
        let Some(cache_root) = remote.cache_root.clone() else {
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed("cache dir unavailable".into()),
            );
            return;
        };
        if let Some(bytes) = aimio_update::read_cached_remote_image(&cache_root, url) {
            match decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)))
                .map(DecodedImage::into_content)
            {
                Ok(content) => remote.insert_ready(url, content, max_px),
                Err(error) => {
                    // 缓存命中只验大小不验内容（审计 18·8）：解码失败说明文件损坏
                    // （杀软隔离恢复 / 断电残片）——删掉它，下次渲染自然重新下载，
                    // 否则该图在每个后续会话都命中坏缓存、永久失败。
                    let _ = std::fs::remove_file(aimio_update::remote_image_cache_path(
                        &cache_root,
                        url,
                    ));
                    remote
                        .entries
                        .insert(url.to_owned(), Entry::Failed(error.message()));
                }
            }
        } else if still {
            // 缩略静态渲染：只用已缓存图，未命中给占位，不起线程不联网。
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed(t!("preview-image-offline").to_string()),
            );
        } else if remote.admit_download() {
            let (tx, rx) = mpsc::channel();
            let waker = ui.waker();
            let target = url.to_owned();
            let proxy = remote.proxy.clone();
            let root = cache_root.clone();
            let inflight = Arc::clone(&remote.inflight);
            inflight.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                let result = aimio_update::fetch_remote_image(&target, &root, proxy.as_deref())
                    .map_err(|error| error.to_string());
                let _ = tx.send(result);
                // 计数由线程侧自减：条目被 clear 清掉后 rx 无人接收也不泄漏名额。
                inflight.fetch_sub(1, Ordering::SeqCst);
                waker.wake();
            });
            remote.entries.insert(url.to_owned(), Entry::Pending(rx));
        }
    }
    // 轮询在途下载（不阻塞）。
    let update = match remote.entries.get(url) {
        Some(Entry::Pending(rx)) => match rx.try_recv() {
            Ok(Ok(path)) => Some(match std::fs::read(&path) {
                Ok(bytes) => {
                    match decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)))
                        .map(DecodedImage::into_content)
                    {
                        Ok(content) => Ok(content),
                        Err(error) => Err(error.message()),
                    }
                }
                Err(error) => Err(error.to_string()),
            }),
            Ok(Err(reason)) => Some(Err(reason)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("download interrupted".to_owned())),
        },
        _ => None,
    };
    match update {
        Some(Ok(content)) => remote.insert_ready(url, content, max_px),
        Some(Err(reason)) => {
            remote.entries.insert(url.to_owned(), Entry::Failed(reason));
        }
        None => {}
    }
}

/// 渲染远程图片：可见块调用触发一次下载；完成唤醒重绘。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    ui: &mut Ui<'_>,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    remote: &mut RemoteImages,
    options: ImageOptions,
    lightbox: &mut Lightbox,
    player: &mut GifPlayer,
) {
    let max_px = display_max_px(ui, colors, options);
    sync(remote, ui, url, max_px, colors.still);
    if let Some(oversized) = remote.oversized.get(url) {
        return draw_content(
            ui,
            oversized.content.clone(),
            alt,
            options,
            colors,
            lightbox,
            player,
            None,
        );
    }
    match remote.entries.get(url) {
        Some(Entry::Ready(ready)) => draw_content(
            ui,
            ready.content.clone(),
            alt,
            options,
            colors,
            lightbox,
            player,
            None,
        ),
        Some(Entry::Failed(reason)) => render_placeholder(
            ui,
            colors,
            alt,
            url,
            Some(t!("preview-image-load-failed", reason = reason).to_string()),
            options.compact,
        ),
        _ => render_placeholder(
            ui,
            colors,
            alt,
            url,
            Some(t!("preview-image-loading").to_string()),
            options.compact,
        ),
    }
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;

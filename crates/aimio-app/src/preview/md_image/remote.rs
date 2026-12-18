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

/// 解码位图内存预算（只存显示尺寸后收紧到 16 MiB；单张超预算走 oversized 单槽）。
const REMOTE_IMAGE_CACHE_BYTES: usize = 16 * 1024 * 1024;
/// 同时在飞的下载线程上限（审计 16·13）：一屏滚过大量未缓存图时不再瞬间
/// spawn 成百线程压满代理/触发远端限流；超限 URL 记入 `deferred`，下次渲染时重试。
const REMOTE_IMAGE_MAX_INFLIGHT: usize = 4;

struct ReadyEntry {
    content: ImageContent,
    bytes: usize,
    tick: u64,
    /// 解码时使用的目标显示宽度；显示变宽且磁盘缓存还在时据此升级重解码（审计 20·4）。
    px: u32,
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
    oversized: Option<(String, u32, ImageContent)>,
    /// 在飞下载线程数：spawn 前 +1、线程收尾 -1（线程侧持有，条目被清也不泄漏）。
    inflight: Arc<AtomicUsize>,
    /// 因在飞满额被推迟的 URL；下次该 URL 被渲染（仍可见）时按当时余量重试。
    deferred: Vec<String>,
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
            oversized: None,
            inflight: Arc::new(AtomicUsize::new(0)),
            deferred: Vec::new(),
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
        self.oversized = None;
        self.deferred.clear();
    }

    /// 插入一条解码结果（磁盘缓存命中与下载完成共用）：预算内做 LRU 淘汰，
    /// 单张超预算进 `oversized` 单槽——绝不把同一位图每帧重新解码（审计 16·1）。
    fn insert_ready(&mut self, url: &str, content: ImageContent, px: u32) {
        self.insert_ready_with_budget(url, content, px, REMOTE_IMAGE_CACHE_BYTES);
    }

    fn insert_ready_with_budget(
        &mut self,
        url: &str,
        content: ImageContent,
        px: u32,
        budget: usize,
    ) {
        // 同 URL 重解码升级时旧条目（或旧 oversized 槽）先清掉，避免字节账重复计。
        if let Some(Entry::Ready(old)) = self.entries.remove(url) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        let size = content.bytes();
        if size > budget {
            self.oversized = Some((url.to_owned(), px, content));
            return;
        }
        if self
            .oversized
            .as_ref()
            .is_some_and(|(key, _, _)| key == url)
        {
            self.oversized = None;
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
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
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

    /// 本次渲染是否允许起下载线程：在飞未满则占额并清除推迟记录，满额记入推迟。
    fn admit_download(&mut self, url: &str) -> bool {
        if self.inflight.load(Ordering::SeqCst) < REMOTE_IMAGE_MAX_INFLIGHT {
            self.deferred.retain(|item| item != url);
            return true;
        }
        if !self.deferred.iter().any(|item| item == url) {
            self.deferred.push(url.to_owned());
        }
        false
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
    // 单张超预算的大图常驻专用槽位：同 URL 命中直接复用，不重复解码。
    let max_px = display_max_px(ui, colors, options);
    // 显示变宽（切分栏→预览 / 拉宽窗口）而缓存是按更小宽度解码的：从磁盘缓存重解码升级。
    let needs_upgrade = match remote.entries.get(url) {
        Some(Entry::Ready(ready)) => ready.px < max_px,
        _ => false,
    } || remote
        .oversized
        .as_ref()
        .is_some_and(|(key, px, _)| key == url && *px < max_px);
    if needs_upgrade
        && let Some(root) = remote.cache_root.clone()
        && let Some(bytes) = aimio_update::read_cached_remote_image(&root, url)
        && let Ok(decoded) = decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)))
    {
        remote.insert_ready(url, decoded.into_content(), max_px);
    }
    if let Some((cached_key, _, _)) = &remote.oversized
        && cached_key == url
    {
        return render_state(ui, url, alt, colors, remote, options, lightbox, player);
    }
    if !remote.entries.contains_key(url) {
        let Some(cache_root) = remote.cache_root.clone() else {
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed("cache dir unavailable".into()),
            );
            return render_state(ui, url, alt, colors, remote, options, lightbox, player);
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
        } else if colors.still {
            // 缩略静态渲染：只用已缓存图，未命中给占位，不起线程不联网。
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed(t!("preview-image-offline").to_string()),
            );
        } else if remote.admit_download(url) {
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
    render_state(ui, url, alt, colors, remote, options, lightbox, player);
}

#[allow(clippy::too_many_arguments)]
fn render_state(
    ui: &mut Ui<'_>,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    remote: &RemoteImages,
    options: ImageOptions,
    lightbox: &mut Lightbox,
    player: &mut GifPlayer,
) {
    if let Some((cached_key, _, content)) = &remote.oversized
        && cached_key == url
    {
        return draw_content(
            ui,
            content.clone(),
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
        Some(Entry::Pending(_)) => {
            let message = t!("preview-image-loading");
            render_placeholder(
                ui,
                colors,
                alt,
                url,
                Some(message.to_string()),
                options.compact,
            );
        }
        Some(Entry::Failed(reason)) => {
            let message = t!("preview-image-load-failed", reason = reason).to_string();
            render_placeholder(ui, colors, alt, url, Some(message), options.compact);
        }
        None => {
            // 理论上刚插入，不会走到；给出占位而不是静默。
            let message = t!("preview-image-loading");
            render_placeholder(
                ui,
                colors,
                alt,
                url,
                Some(message.to_string()),
                options.compact,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 审计 13·22:切文档清空会话缓存——Ready 位图(App 级只增不减会让内存随
    /// 浏览单调增长)必须在文档切换点整体释放。
    #[test]
    fn clear_drops_all_entries() {
        let mut remote = RemoteImages::default();
        remote.entries.insert(
            "https://example.com/a.png".to_owned(),
            Entry::Failed("stub".to_owned()),
        );
        remote.entries.insert(
            "https://example.com/b.png".to_owned(),
            Entry::Failed("stub".to_owned()),
        );
        remote.configure(None, None);
        remote.pruned_for = None;
        remote.clear();
        assert!(remote.entries.is_empty(), "session entries must be dropped");
    }

    /// Phase-7 A7：缩略静态模式未缓存的远程图直接占位，不起下载线程不联网。
    #[test]
    fn still_frames_show_cached_only_without_starting_downloads() {
        struct Probe {
            remote: RemoteImages,
            lightbox: Lightbox,
            player: GifPlayer,
            colors: ReadingStyle,
            url: String,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                crate::preview::md_image::remote::render(
                    ui,
                    &self.url,
                    "alt",
                    &self.colors,
                    &mut self.remote,
                    ImageOptions {
                        max_width: None,
                        caption: true,
                        compact: false,
                    },
                    &mut self.lightbox,
                    &mut self.player,
                );
            }
        }
        let root = std::env::temp_dir().join(format!(
            "aimio-thumb-offline-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        let url = "https://example.invalid/never-download.png".to_owned();
        let mut app = Probe {
            remote: RemoteImages::default(),
            lightbox: Lightbox::default(),
            player: GifPlayer::default(),
            colors: ReadingStyle::new(false, 16, 1.625),
            url: url.clone(),
        };
        app.colors.still = true;
        app.remote.configure(None, Some(root.clone()));
        let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(400, 300), app);
        harness.settle();
        assert!(
            matches!(harness.app.remote.entries.get(&url), Some(Entry::Failed(_))),
            "still mode must fail-closed offline instead of spawning a download"
        );
        let leaked: Vec<_> = std::fs::read_dir(&root).expect("read cache").collect();
        assert!(leaked.is_empty(), "still mode must not write cache files");
        std::fs::remove_dir_all(&root).ok();
    }

    fn tiny_content(bytes: usize) -> ImageContent {
        // 名义字节数 = bytes：宽 bytes/4 个像素 × 4 字节/像素（测试值均为 4 的倍数）。
        let bitmap =
            cpui::Bitmap::from_rgba((bytes / 4) as u32, 1, vec![255u8; bytes]).expect("bitmap");
        ImageContent::Bitmap(crate::preview::md_image::Raster::new(bitmap))
    }

    /// 审计 16·1：预算超限时按最近使用淘汰旧 Ready 条目——App 级会话不再随
    /// 浏览广度单调增长（ThumbStore 常驻、无 clear 时机，预算是唯一闸门）。
    #[test]
    fn budget_evicts_oldest_ready_entries() {
        let mut remote = RemoteImages::default();
        remote.insert_ready_with_budget("a", tiny_content(8), 100, 16);
        remote.insert_ready_with_budget("b", tiny_content(8), 100, 16);
        assert_eq!(remote.entries.len(), 2);
        // 刷新 a 的使用时间，让 b 成为最旧。
        remote.tick += 1;
        if let Some(Entry::Ready(ready)) = remote.entries.get_mut("a") {
            ready.tick = remote.tick;
        }
        remote.insert_ready_with_budget("c", tiny_content(8), 100, 16);
        assert!(
            !remote.entries.contains_key("b"),
            "oldest entry must be evicted when the budget is full"
        );
        assert_eq!(remote.bytes, 16, "tracked bytes follow the surviving set");
    }

    /// 审计 16·1：单张超预算的大图进 oversized 专用槽——磁盘缓存命中仍解码一次
    /// 后常驻，不得每帧重读重解码；槽位不计入常规预算追踪。
    #[test]
    fn oversized_image_gets_its_own_slot() {
        let mut remote = RemoteImages::default();
        remote.insert_ready_with_budget("big", tiny_content(32), 100, 16);
        assert!(
            matches!(&remote.oversized, Some((key, _, _)) if key == "big"),
            "oversized content lives in its own slot"
        );
        assert_eq!(remote.bytes, 0);
        // 再次插入同 URL（模拟下帧缓存命中重走插入路径）不复制第二份。
        remote.insert_ready_with_budget("big", tiny_content(32), 100, 16);
        assert_eq!(
            remote.oversized.as_ref().map(|(_, _, c)| c.bytes()),
            Some(32)
        );
    }

    /// 审计 20·4：先按窄宽度解码，显示变宽后从磁盘缓存重解码升级到更大像素。
    #[test]
    fn remote_image_upgrades_when_display_width_grows() {
        struct Probe {
            remote: RemoteImages,
            lightbox: Lightbox,
            player: GifPlayer,
            colors: ReadingStyle,
            url: String,
            width: f32,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                render(
                    ui,
                    &self.url,
                    "alt",
                    &self.colors,
                    &mut self.remote,
                    ImageOptions {
                        max_width: Some(self.width),
                        caption: false,
                        compact: false,
                    },
                    &mut self.lightbox,
                    &mut self.player,
                );
            }
        }
        let root = std::env::temp_dir().join(format!(
            "aimio-remote-upgrade-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let url = "https://example.invalid/hero.png".to_owned();
        let cache_path = aimio_update::remote_image_cache_path(&root, &url);
        if let Some(parent) = cache_path.parent() {
            std::fs::create_dir_all(parent).expect("cache dir");
        }
        let rgba = [200u8, 100, 50, 255].repeat(240 * 80);
        let png = cpui_render::png::encode(240, 80, &rgba);
        std::fs::write(&cache_path, png).expect("cache png");

        let mut probe = Probe {
            remote: RemoteImages::default(),
            lightbox: Lightbox::default(),
            player: GifPlayer::default(),
            colors: ReadingStyle::new(false, 16, 1.625),
            url: url.clone(),
            width: 60.0,
        };
        probe.remote.configure(None, Some(root.clone()));
        let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(320, 240), probe);
        harness.settle();
        let first = match harness.app.remote.entries.get(&url) {
            Some(Entry::Ready(ready)) => {
                let ImageContent::Bitmap(raster) = &ready.content else {
                    panic!("expected bitmap");
                };
                (ready.px, raster.bitmap().size().0)
            }
            Some(Entry::Failed(reason)) => panic!("first render failed: {reason}"),
            Some(Entry::Pending(_)) => panic!("first render pending"),
            None => panic!("first render missing entry"),
        };
        harness.app.width = 180.0;
        harness.settle();
        let second = match harness.app.remote.entries.get(&url) {
            Some(Entry::Ready(ready)) => {
                let ImageContent::Bitmap(raster) = &ready.content else {
                    panic!("expected bitmap");
                };
                (ready.px, raster.bitmap().size().0)
            }
            _ => panic!("upgraded entry missing"),
        };
        assert!(
            second.0 > first.0 && second.1 > first.1,
            "wider display must re-decode a larger bitmap: {first:?} -> {second:?}"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// 审计 16·13：在飞线程达到上限时新下载被推迟记录，不无限 spawn；
    /// 有空位时同 URL 重试并清除推迟标记。
    #[test]
    fn inflight_cap_defers_new_downloads() {
        let mut remote = RemoteImages::default();
        remote
            .inflight
            .store(REMOTE_IMAGE_MAX_INFLIGHT, Ordering::SeqCst);
        assert!(!remote.admit_download("a"), "full inflight must defer");
        assert!(
            !remote.admit_download("a"),
            "deferred urls are deduplicated"
        );
        assert_eq!(remote.deferred, vec!["a".to_owned()]);
        remote
            .inflight
            .store(REMOTE_IMAGE_MAX_INFLIGHT - 1, Ordering::SeqCst);
        assert!(
            remote.admit_download("a"),
            "a free slot admits the download"
        );
        assert!(remote.deferred.is_empty(), "retry clears the deferral");
    }
}

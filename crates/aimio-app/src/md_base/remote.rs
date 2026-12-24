//! app 远程图片适配（Phase-18 / Q-211）：线程/waker/磁盘缓存 + `aimio-update` 下载；
//! 远程会话状态机（就绪/失败/在途、16/64MiB 预算 LRU、inflight 上限）在核心
//! `aimio_markdown::media::image::remote::RemoteImageService`。网络只在 `aimio-update`。
//!
//! Q-211：下载、磁盘缓存读取与解码全部在后台线程完成（不再占 UI 帧），结果经通道回传
//! 后注入会话缓存；UI 帧只收发状态。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use aimio_markdown::media::image::decode::{self, ScaleTo};
use aimio_markdown::media::image::remote::{
    REMOTE_IMAGE_MAX_INFLIGHT, RemoteImageService, RemoteLookup,
};
use aimio_markdown::media::image::{DecodedImage, ImageContent};
use cpui::Ui;

use super::adapters::CpuiCodec;

/// 后台解码任务（下载/磁盘读取 + 解码一体）；结果经通道回 UI 线程注入。
struct DecodeJob {
    max_px: u32,
    /// 变宽升级：失败时保留旧图，不标记失败、不反复重试。
    upgrade: bool,
    rx: Receiver<Result<DecodedImage, ()>>,
}

/// 远程图片会话（App 字段，由阅读覆盖层传给远程加载状态机）。
pub(crate) struct RemoteImages {
    service: RemoteImageService,
    /// 在途后台任务（url → 解码任务）。
    decodes: HashMap<String, DecodeJob>,
    /// 变宽升级失败过的 URL（磁盘缓存缺失/损坏）：不再反复起线程重试。
    upgrade_failed: HashSet<String>,
    /// 在飞后台任务数：spawn 前 +1、线程收尾 -1（线程侧持有，条目被清也不泄漏）。
    inflight: Arc<AtomicUsize>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
    pruned_for: Option<PathBuf>,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self {
            service: RemoteImageService::default(),
            decodes: HashMap::new(),
            upgrade_failed: HashSet::new(),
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

    /// 丢弃会话内全部条目（切文档 / 清文档时调用；磁盘缓存 LRU 保留）。
    pub(crate) fn clear(&mut self) {
        self.service.clear();
        self.decodes.clear();
        self.upgrade_failed.clear();
    }
}

/// 远程图片状态（判定与读取分开，供统一基座覆盖层加载状态机使用）。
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
    // 后台任务在途：保持 Pending 让覆盖层继续轮询，完成后由下一帧注入重绘。
    if remote.decodes.contains_key(url) {
        return RemoteState::Pending;
    }
    match remote.service.lookup(url) {
        RemoteLookup::Ready(content, _) => RemoteState::Ready((*content).clone()),
        RemoteLookup::Failed => RemoteState::Failed,
        RemoteLookup::Pending | RemoteLookup::Missing => RemoteState::Pending,
    }
}

fn sync(remote: &mut RemoteImages, ui: &mut Ui<'_>, url: &str, max_px: u32, still: bool) {
    // 先收割该 URL 的后台任务结果。
    if let Some(job) = remote.decodes.get(url) {
        match job.rx.try_recv() {
            Ok(Ok(decoded)) => {
                let job = remote.decodes.remove(url).expect("checked");
                remote
                    .service
                    .insert_ready(url, decoded.into_content(), job.max_px);
            }
            Ok(Err(())) => {
                let job = remote.decodes.remove(url).expect("checked");
                if job.upgrade {
                    remote.upgrade_failed.insert(url.to_owned());
                } else {
                    remote.service.mark_failed(url);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                let job = remote.decodes.remove(url).expect("checked");
                if job.upgrade {
                    remote.upgrade_failed.insert(url.to_owned());
                } else {
                    remote.service.mark_failed(url);
                }
            }
        }
    }
    if remote.service.is_oversized(url) {
        return;
    }
    // 显示变宽（切分栏→预览 / 拉宽窗口）而缓存是按更小宽度解码的：从磁盘缓存后台重解码升级。
    if remote.service.needs_upgrade(url, max_px) {
        if !remote.decodes.contains_key(url)
            && !remote.upgrade_failed.contains(url)
            && let Some(root) = remote.cache_root.clone()
        {
            spawn_decode(remote, ui, url, max_px, true, false, root);
        }
        return;
    }
    if remote.service.contains(url) || remote.decodes.contains_key(url) {
        return;
    }
    let Some(cache_root) = remote.cache_root.clone() else {
        remote.service.mark_failed(url);
        return;
    };
    if remote.inflight.load(Ordering::SeqCst) >= REMOTE_IMAGE_MAX_INFLIGHT {
        // 并发上限：下一帧继续尝试（请求一帧重绘，避免等待态无人推动）。
        remote.service.mark_pending(url);
        ui.request_repaint();
        return;
    }
    remote.service.mark_pending(url);
    spawn_decode(remote, ui, url, max_px, false, !still, cache_root);
}

#[allow(clippy::too_many_arguments)]
fn spawn_decode(
    remote: &mut RemoteImages,
    ui: &mut Ui<'_>,
    url: &str,
    max_px: u32,
    upgrade: bool,
    allow_download: bool,
    cache_root: PathBuf,
) {
    let (tx, rx) = mpsc::channel();
    remote.decodes.insert(
        url.to_owned(),
        DecodeJob {
            max_px,
            upgrade,
            rx,
        },
    );
    let target = url.to_owned();
    let proxy = remote.proxy.clone();
    let inflight = Arc::clone(&remote.inflight);
    inflight.fetch_add(1, Ordering::SeqCst);
    let waker = ui.waker();
    std::thread::spawn(move || {
        let result = decode_remote(
            &target,
            max_px,
            &cache_root,
            proxy.as_deref(),
            allow_download,
        );
        let _ = tx.send(result);
        // 计数由线程侧自减：条目被 clear 清掉后 rx 无人接收也不泄漏名额。
        inflight.fetch_sub(1, Ordering::SeqCst);
        waker.wake();
    });
}

/// 后台任务：磁盘缓存读取/下载与解码全在线程内完成。
fn decode_remote(
    url: &str,
    max_px: u32,
    cache_root: &Path,
    proxy: Option<&str>,
    allow_download: bool,
) -> Result<DecodedImage, ()> {
    if let Some(bytes) = aimio_update::read_cached_remote_image(cache_root, url) {
        return match decode::decode_bytes_scaled_raw(
            &bytes,
            Some(ScaleTo::Width(max_px)),
            &CpuiCodec,
        ) {
            Ok(image) => Ok(image),
            Err(_) => {
                // 缓存命中只验大小不验内容（审计 18·8）：解码失败说明文件损坏——删掉它。
                let _ =
                    std::fs::remove_file(aimio_update::remote_image_cache_path(cache_root, url));
                Err(())
            }
        };
    }
    if !allow_download {
        return Err(());
    }
    let path = aimio_update::fetch_remote_image(url, cache_root, proxy).map_err(|_| ())?;
    let bytes = std::fs::read(&path).map_err(|_| ())?;
    decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)), &CpuiCodec)
        .map_err(|_| ())
}

//! app 远程图片适配（Phase-18）：线程/waker/磁盘缓存 + `aimio-update` 下载；
//! 远程会话状态机（就绪/失败/在途、16/64MiB 预算 LRU、inflight 上限）在核心
//! `aimio_markdown::media::image::remote::RemoteImageService`。网络只在 `aimio-update`。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::decode::{self, ScaleTo};
use aimio_markdown::media::image::remote::{
    REMOTE_IMAGE_MAX_INFLIGHT, RemoteImageService, RemoteLookup,
};
use cpui::Ui;

use super::adapters::{CpuiCodec, Strings};

/// 远程图片会话（App 字段，由阅读覆盖层传给远程加载状态机）。
pub(crate) struct RemoteImages {
    service: RemoteImageService,
    /// 在途下载线程的结果通道（url → receiver）；线程/waker 由 app 适配。
    pending: HashMap<String, Receiver<Result<PathBuf, String>>>,
    /// 在飞下载线程数：spawn 前 +1、线程收尾 -1（线程侧持有，条目被清也不泄漏）。
    inflight: Arc<AtomicUsize>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
    pruned_for: Option<PathBuf>,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self {
            service: RemoteImageService::default(),
            pending: HashMap::new(),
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
        self.pending.clear();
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
    match remote.service.lookup(url) {
        RemoteLookup::Ready(content, _) => RemoteState::Ready((*content).clone()),
        RemoteLookup::Failed => RemoteState::Failed,
        RemoteLookup::Pending | RemoteLookup::Missing => RemoteState::Pending,
    }
}

fn sync(remote: &mut RemoteImages, ui: &mut Ui<'_>, url: &str, max_px: u32, still: bool) {
    // 显示变宽（切分栏→预览 / 拉宽窗口）而缓存是按更小宽度解码的：从磁盘缓存重解码升级。
    if remote.service.needs_upgrade(url, max_px)
        && let Some(root) = remote.cache_root.clone()
        && let Some(bytes) = aimio_update::read_cached_remote_image(&root, url)
        && let Ok(decoded) =
            decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)), &CpuiCodec)
    {
        remote
            .service
            .insert_ready(url, decoded.into_content(), max_px);
    }
    if remote.service.is_oversized(url) {
        return;
    }
    if !remote.service.contains(url) {
        let Some(cache_root) = remote.cache_root.clone() else {
            remote.service.mark_failed(url);
            return;
        };
        if let Some(bytes) = aimio_update::read_cached_remote_image(&cache_root, url) {
            match decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)), &CpuiCodec)
                .map(|decoded| decoded.into_content())
            {
                Ok(content) => remote.service.insert_ready(url, content, max_px),
                Err(_) => {
                    // 缓存命中只验大小不验内容（审计 18·8）：解码失败说明文件损坏——
                    // 删掉它，下次渲染自然重新下载。
                    let _ = std::fs::remove_file(aimio_update::remote_image_cache_path(
                        &cache_root,
                        url,
                    ));
                    remote.service.mark_failed(url);
                }
            }
        } else if still {
            // 缩略静态渲染：只用已缓存图，未命中给占位，不起线程不联网。
            remote.service.mark_failed(url);
        } else if remote.inflight.load(Ordering::SeqCst) < REMOTE_IMAGE_MAX_INFLIGHT {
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
            remote.pending.insert(url.to_owned(), rx);
            remote.service.mark_pending(url);
        }
    }
    // 轮询在途下载（不阻塞）。
    let update = match remote.pending.get(url) {
        Some(rx) => match rx.try_recv() {
            Ok(Ok(path)) => Some(match std::fs::read(&path) {
                Ok(bytes) => decode::decode_bytes_scaled_raw(
                    &bytes,
                    Some(ScaleTo::Width(max_px)),
                    &CpuiCodec,
                )
                .map(|decoded| decoded.into_content())
                .map_err(|error| error.message(&Strings)),
                Err(error) => Err(error.to_string()),
            }),
            Ok(Err(reason)) => Some(Err(reason)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("download interrupted".to_owned())),
        },
        None => None,
    };
    match update {
        Some(Ok(content)) => {
            remote.pending.remove(url);
            remote.service.insert_ready(url, content, max_px);
        }
        Some(Err(_)) => {
            remote.pending.remove(url);
            remote.service.mark_failed(url);
        }
        None => {}
    }
}

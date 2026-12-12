//! 远程图片下载与磁盘缓存（Q-073）。
//!
//! 此前远程图（http/https）由 gpui 内部下载，而 gpui 默认没有注入任何 HTTP
//! 客户端（`NullHttpClient` 恒失败），远程图一律显示不出来。本模块把远程图
//! 收归本仓通道：
//!
//! - **磁盘缓存**：URL FNV-1a 哈希为缓存文件名，`cache/remote-images/` 下落盘，
//!   已下载过的直接命中（二次打开秒显，不发网络请求）；
//! - **后台下载**：`aimio_update::image_agent`（20s 全局超时、5 次重定向上限、
//!   接入 Q-064 全局代理）在后台执行器上下载，完成后刷新界面；
//! - **去重与失败记录**：同一 URL 同一会话只下载一次，失败过的不再重试
//!   （失败图显示 alt 占位，不再反复拖慢渲染）；
//! - **缓存治理**：30 天未使用删除、总量 200MB 按 LRU 清、下载残片超 1 小时清，
//!   每次进程首次下载前执行一次。
//!
//! 块级插件在 render 时直接请求（有 `&mut App`）；行内图经 `image_source` 闭包
//! 无法拿到 App，只入队，由渲染入口每帧 [`flush`] 补发。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, Once};
use std::time::{Duration, SystemTime};

use gpui_kit::component::text::TextViewState;
use gpui_kit::gpui::{App, Global, ImageSource, WeakEntity};

use crate::app::App as AimioApp;

/// 缓存子目录名（`cache/` 下）。
const CACHE_SUBDIR: &str = "remote-images";
/// 缓存图片最长未使用时间（30 天），超过时删除。
const CACHE_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// 缓存目录占用的磁盘上限（字节），200 MB。
const CACHE_MAX: u64 = 200 * 1024 * 1024;
/// 单张图片的最大下载大小（字节，20 MB），超过时拒绝。
const DOWNLOAD_MAX: u64 = 20 * 1024 * 1024;
/// 下载残片临时文件的超时（1 小时），超过时清理。
const PART_AGE: Duration = Duration::from_secs(3600);

/// 远程图 URL 是否收归本仓下载通道。
pub(crate) fn is_remote(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// URL 对应的缓存文件：`cache/remote-images/<fnv16>.img`。
///
/// FNV-1a 保证同一 URL 每次启动映射到同一文件；扩展名统一 `.img`，gpui 加载
/// 本地文件时按内容识别真实格式（PNG / SVG / JPEG 均可）。
pub(crate) fn cache_path(url: &str) -> Option<PathBuf> {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    aimio_config::cache_dir().map(|dir| dir.join(CACHE_SUBDIR).join(format!("{hash:016x}.img")))
}

/// 全局下载状态：去重、失败记录、刷新目标与当前代理快照。
///
/// 代理以快照存在 store 里：`request` 可能在 App 实体 update 期间被调
/// （渲染入口 flush 链），此时 `weak.upgrade().read(cx)` 会 panic
/// （gpui entity_map 的借用检查），所以渲染时由 `bind_refresh` 顺手存入。
#[derive(Default)]
pub(crate) struct RemoteImageStore {
    in_flight: Mutex<HashSet<String>>,
    failed: Mutex<HashSet<String>>,
    weak: Mutex<Option<WeakEntity<AimioApp>>>,
    /// 缩略图实体的刷新目标（Q-074）：下载完成后逐个 notify，让宫格卡片
    /// 里的图片显形。实体被丢弃（缓存清空 / 换目录）后 upgrade 失败即剔除。
    thumbs: Mutex<Vec<WeakEntity<TextViewState>>>,
    proxy: Mutex<Option<String>>,
}

impl Global for RemoteImageStore {}

/// 记录刷新目标与当前代理快照（渲染入口每帧调用，幂等）。
pub(crate) fn bind_refresh(cx: &mut App, weak: WeakEntity<AimioApp>, proxy: Option<String>) {
    let store = cx.default_global::<RemoteImageStore>();
    *store.weak.lock().unwrap_or_else(|e| e.into_inner()) = Some(weak);
    *store.proxy.lock().unwrap_or_else(|e| e.into_inner()) = proxy;
}

/// 登记一个缩略图实体为刷新目标（`Thumbs` 新建实体时调用，按实体去重）。
pub(crate) fn bind_thumb(cx: &mut App, weak: WeakEntity<TextViewState>) {
    let store = cx.default_global::<RemoteImageStore>();
    let mut thumbs = store.thumbs.lock().unwrap_or_else(|e| e.into_inner());
    let id = weak.entity_id();
    if thumbs.iter().all(|t| t.entity_id() != id) {
        thumbs.push(weak);
    }
}

/// 通知所有还活着的缩略图实体重绘（下载完成后调用；失效目标顺手剔除）。
fn notify_thumbs(cx: &mut App) {
    let targets = {
        let store = cx.default_global::<RemoteImageStore>();
        let mut thumbs = store.thumbs.lock().unwrap_or_else(|e| e.into_inner());
        thumbs.retain(|weak| weak.upgrade().is_some());
        thumbs.clone()
    };
    for weak in targets {
        let _ = weak.update(cx, |_, cx| cx.notify());
    }
}

/// 行内闭包发现的新 URL 队列：闭包拿不到 `&mut App`，入队后由 [`flush`] 补发。
static PENDING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// 把行内闭包里发现的新 URL 入队（幂等：已缓存的不入队）。
pub(crate) fn queue(url: &str) -> bool {
    if !is_remote(url) {
        return false;
    }
    if cache_path(url).is_some_and(|path| path.is_file()) {
        return false;
    }
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(url.to_owned())
}

/// 渲染入口每帧补发：把行内队列里的 URL 正式请求下载。
pub(crate) fn flush(cx: &mut App) {
    let urls: Vec<String> = PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .drain()
        .collect();
    for url in urls {
        request(cx, &url);
    }
}

/// gpui 的全局图片缓存以源为键并**缓存失败结果**（`ImageCacheItem` 存
/// `Result`），同一 path 加载失败后不再重读。因此 path 作为图片键只在文件
/// 就绪后首次使用；未就绪时一律返回这个恒定占位键（失败态被缓存也无害）。
pub(crate) const PENDING_KEY: &str = "aimio:image-pending";

/// 给 img 元素用的远程图源：命中缓存返回本地路径（秒显）；未命中时后台下载
/// 并返回占位键（img 显示占位，下载完成刷新后 path 作为新键首次加载）。
pub(crate) fn ensure(cx: &mut App, url: &str) -> Option<ImageSource> {
    let path = cache_path(url)?;
    if path.is_file() {
        // 命中：刷新修改时间供清理规则识别「最近还在用」。
        if let Ok(file) = std::fs::File::options().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        return Some(ImageSource::from(path));
    }
    request(cx, url);
    None
}

/// 发起一次后台下载（幂等：在飞/失败过的 URL 直接跳过）。
pub(crate) fn request(cx: &mut App, url: &str) {
    if !is_remote(url) {
        return;
    }
    let Some(path) = cache_path(url) else {
        return;
    };
    if path.is_file() {
        return;
    }
    // 去重检查与代理读取分开借 store，避免长借用。
    let proxy = {
        let store = cx.default_global::<RemoteImageStore>();
        let mut in_flight = store.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        if !in_flight.insert(url.to_owned()) {
            return;
        }
        if store
            .failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(url)
        {
            in_flight.remove(url);
            return;
        }
        store
            .proxy
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    };
    let url = url.to_owned();
    let url_for_store = url.clone();
    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move { download(&url, &path, proxy.as_deref()) })
            .await;
        let failed = result.is_err();
        cx.update(|cx| {
            let store = cx.default_global::<RemoteImageStore>();
            store
                .in_flight
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&url_for_store);
            if failed {
                store
                    .failed
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(url_for_store);
            }
            // 下载完成（无论成败）刷新一次：命中的图现身，失败的保持占位。
            let refresh = {
                let store = cx.default_global::<RemoteImageStore>();
                store.weak.lock().unwrap_or_else(|e| e.into_inner()).clone()
            };
            if let Some(weak) = refresh {
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
            // 缩略图实体是独立的（宫格卡片 cached 复用），App 刷新带不动它们，
            // 单独逐个通知（Q-074）。
            notify_thumbs(cx);
        });
    })
    .detach();
}

/// 下载一张远程图到缓存：`write_atomic` 落盘（同目录临时文件 + 改名），中途
/// 失败不留不完整的文件；已下载过时只刷新修改时间。首次下载前清理一次缓存。
fn download(url: &str, path: &Path, proxy: Option<&str>) -> Result<(), String> {
    let Some(dir) = path.parent() else {
        return Err("cache dir unavailable".into());
    };
    static CLEANED: Once = Once::new();
    CLEANED.call_once(|| clean_cache(dir, SystemTime::now()));
    if path.is_file() {
        if let Ok(file) = std::fs::File::options().write(true).open(path) {
            let _ = file.set_modified(SystemTime::now());
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let agent = aimio_update::image_agent(proxy);
    let body = agent
        .get(url)
        .call()
        .map_err(|e| format!("download failed: {e}"))?
        .body_mut()
        .with_config()
        .limit(DOWNLOAD_MAX)
        .read_to_vec()
        .map_err(|e| format!("download failed: {e}"))?;
    aimio_config::write_atomic(path, &body).map_err(|e| e.to_string())
}

/// 清理缓存：超时残片、超过 [`CACHE_AGE`] 未使用的图片；总量超 [`CACHE_MAX`]
/// 时从最久未使用的开始删除。
fn clean_cache(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let path = entry.path();
        let modified = meta.modified().unwrap_or(now);
        let age = now.duration_since(modified).unwrap_or_default();
        let partial = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.starts_with("part"));
        if partial {
            if age > PART_AGE {
                let _ = std::fs::remove_file(&path);
            }
            continue;
        }
        if age > CACHE_AGE {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        files.push((path, modified, meta.len()));
    }
    let total: u64 = files.iter().map(|(_, _, size)| size).sum();
    if total <= CACHE_MAX {
        return;
    }
    files.sort_by_key(|(_, modified, _)| *modified);
    let mut remaining = total;
    for (path, _, size) in files {
        if remaining <= CACHE_MAX {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            remaining -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_remote_matches_only_http() {
        assert!(is_remote("https://img.shields.io/badge/go-1"));
        assert!(is_remote("HTTP://example.com/a.png"));
        assert!(is_remote("http://localhost:8080/x"));
        assert!(!is_remote("data:image/png;base64,AA=="));
        assert!(!is_remote("C:/docs/pic.png"));
        assert!(!is_remote("banner.png"));
        assert!(!is_remote("./.github/banner.png"));
    }

    #[test]
    fn cache_path_is_stable_and_namespaced() {
        let a = cache_path("https://img.shields.io/badge/go-reference-00ADD8?style=flat-square");
        let b = cache_path("https://img.shields.io/badge/go-reference-00ADD8?style=flat-square");
        let c =
            cache_path("https://img.shields.io/badge/go-reference-00ADD8?style=flat-square&v=2");
        assert_eq!(a, b, "same URL must map to the same cache file");
        assert_ne!(a, c, "different URLs must not collide");
        let path = a.expect("cache dir available in test env");
        assert!(path.starts_with(aimio_config::cache_dir().unwrap()));
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("img"));
    }

    #[test]
    fn queue_ignores_local_and_cached_urls() {
        assert!(!queue("banner.png"));
        assert!(!queue("data:image/png;base64,AA=="));
        // 远程且未缓存：入队成功；重复入队以集合去重。
        let url = "https://example.com/queue-test.png";
        assert!(queue(url), "uncached remote url should enqueue");
        assert!(!queue(url), "second enqueue is a no-op");
        // 清理，避免影响其他测试。
        PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

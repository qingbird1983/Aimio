//! 远程图片下载与磁盘缓存（Phase-3 W3）。
//!
//! 网络仍只在本 crate（ureq + 代理检测）；`aimio-app` 只消费缓存文件字节。
//! 契约：仅 http/https；20s 全局超时 + 最多 5 次重定向（复用 [`crate::github::image_agent`]）；
//! 20MB 体积上限；磁盘缓存 `<cache>/remote-images/<sha256(url)>.img` 原子写；
//! 30 天未用清理、200MB LRU、残片（`.tmp`）清理。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use crate::UpdateError;

/// 单张远程图片上限（字节，与更新安装包同量级但更小，防异常响应拖死磁盘）。
pub const REMOTE_IMAGE_MAX_BYTES: u64 = 20 * 1024 * 1024;
/// 未使用保留期：30 天。
pub const REMOTE_IMAGE_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// 磁盘缓存总预算：200MB（按最近使用时间 LRU）。
pub const REMOTE_IMAGE_MAX_CACHE_BYTES: u64 = 200 * 1024 * 1024;
/// 缓存子目录名（`<cache>/remote-images/`）。
pub const REMOTE_IMAGE_DIR: &str = "remote-images";

const READ_BUF_BYTES: usize = 64 * 1024;
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// 远程图片下载/缓存错误。
#[derive(Debug)]
pub enum RemoteImageError {
    /// 非 http/https（file/ftp/相对路径等一律拒绝）。
    UnsupportedScheme,
    /// 网络层失败或响应读取失败。
    Http(String),
    /// HTTP 状态码非 2xx。
    Status(u16),
    /// 响应头声明或流式读到超过 20MB 上限。
    TooLarge,
    Io(std::io::Error),
}

impl std::fmt::Display for RemoteImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedScheme => write!(f, "only http/https image urls are supported"),
            Self::Http(detail) => write!(f, "image request failed: {detail}"),
            Self::Status(status) => write!(f, "image request returned HTTP {status}"),
            Self::TooLarge => write!(f, "image exceeds the 20MB limit"),
            Self::Io(error) => write!(f, "image cache io error: {error}"),
        }
    }
}

impl std::error::Error for RemoteImageError {}

impl From<std::io::Error> for RemoteImageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<UpdateError> for RemoteImageError {
    fn from(error: UpdateError) -> Self {
        match error {
            UpdateError::Io(io) => Self::Io(io),
            UpdateError::TooLarge => Self::TooLarge,
            other => Self::Http(other.to_string()),
        }
    }
}

/// 仅 `http://` / `https://`（大小写不敏感、去首尾空白）。
pub fn is_supported_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// 某 URL 对应的磁盘缓存文件路径（`<cache_root>/remote-images/<sha256(url)>.img`）。
pub fn cache_path(cache_root: &Path, url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    cache_root
        .join(REMOTE_IMAGE_DIR)
        .join(format!("{:x}.img", hasher.finalize()))
}

/// 读磁盘缓存（命中刷新 mtime 实现 30 天/LRU 语义）；文件超限/读失败返回 `None`。
pub fn read_cached_remote_image(cache_root: &Path, url: &str) -> Option<Vec<u8>> {
    if !is_supported_url(url) {
        return None;
    }
    let path = cache_path(cache_root, url);
    let metadata = std::fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > REMOTE_IMAGE_MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() as u64 > REMOTE_IMAGE_MAX_BYTES {
        return None;
    }
    touch(&path);
    Some(bytes)
}

/// 下载远程图片到磁盘缓存（命中缓存直接返回路径并刷新 mtime）。
///
/// 失败不留下 `.tmp` 残片；下载前先清理过期/超预算缓存。
pub fn fetch_remote_image(
    url: &str,
    cache_root: &Path,
    proxy: Option<&str>,
) -> Result<PathBuf, RemoteImageError> {
    fetch_with_limit(url, cache_root, proxy, REMOTE_IMAGE_MAX_BYTES)
}

fn fetch_with_limit(
    url: &str,
    cache_root: &Path,
    proxy: Option<&str>,
    max_bytes: u64,
) -> Result<PathBuf, RemoteImageError> {
    if !is_supported_url(url) {
        return Err(RemoteImageError::UnsupportedScheme);
    }
    let path = cache_path(cache_root, url);
    if let Ok(metadata) = std::fs::metadata(&path)
        && metadata.is_file()
        && metadata.len() <= max_bytes
    {
        touch(&path);
        return Ok(path);
    }
    prune_remote_image_cache_at(
        cache_root,
        SystemTime::now(),
        REMOTE_IMAGE_MAX_AGE,
        REMOTE_IMAGE_MAX_CACHE_BYTES,
    );
    let dir = path
        .parent()
        .ok_or_else(|| RemoteImageError::Io(std::io::Error::other("invalid cache path")))?;
    std::fs::create_dir_all(dir)?;

    let agent = crate::github::image_agent(proxy);
    let response = agent
        .get(url.trim())
        .header("user-agent", crate::user_agent())
        .call()
        .map_err(|error| RemoteImageError::Http(error.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(RemoteImageError::Status(status.as_u16()));
    }
    if let Some(length) = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        && length > max_bytes
    {
        return Err(RemoteImageError::TooLarge);
    }

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(
        "{}.tmp-{}-{seq}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("remote.img"),
        std::process::id()
    ));
    let result = write_stream(response.into_body().into_reader(), &temp, max_bytes);
    match result {
        Ok(()) => match std::fs::rename(&temp, &path) {
            Ok(()) => Ok(path),
            Err(error) => {
                let _ = std::fs::remove_file(&temp);
                Err(RemoteImageError::Io(error))
            }
        },
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            Err(error)
        }
    }
}

fn write_stream(
    mut reader: impl Read,
    temp: &Path,
    max_bytes: u64,
) -> Result<(), RemoteImageError> {
    let mut file = std::fs::File::create(temp)?;
    let mut buf = vec![0u8; READ_BUF_BYTES];
    let mut received: u64 = 0;
    loop {
        let read = reader.read(&mut buf)?;
        if read == 0 {
            return Ok(());
        }
        received += read as u64;
        if received > max_bytes {
            return Err(RemoteImageError::TooLarge);
        }
        file.write_all(&buf[..read])?;
    }
}

/// 刷新缓存文件 mtime（最近使用时间）；失败忽略。
fn touch(path: &Path) {
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// 清理远程图片缓存：残片、超过 30 天未用、总大小超过 200MB 的按 mtime 从旧到新淘汰。
pub fn prune_remote_image_cache(cache_root: &Path) {
    prune_remote_image_cache_at(
        cache_root,
        SystemTime::now(),
        REMOTE_IMAGE_MAX_AGE,
        REMOTE_IMAGE_MAX_CACHE_BYTES,
    );
}

fn prune_remote_image_cache_at(
    cache_root: &Path,
    now: SystemTime,
    max_age: Duration,
    max_bytes: u64,
) {
    let dir = cache_root.join(REMOTE_IMAGE_DIR);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains(".tmp") {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        if !name.ends_with(".img") {
            continue;
        }
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let expired = now
            .duration_since(modified)
            .map(|age| age > max_age)
            .unwrap_or(false);
        if expired {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        kept.push((modified, metadata.len(), path));
    }
    let mut total: u64 = kept.iter().map(|(_, len, _)| *len).sum();
    kept.sort_by_key(|(modified, _, _)| *modified);
    for (_, len, path) in kept {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-remote-{}-{tag}-{}",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// 本地 mock HTTP 服务：依次为每个连接返回 `responses` 中的响应体并关闭。
    fn serve(responses: Vec<Vec<u8>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(&response);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/img")
    }

    fn ok_response(body: &[u8]) -> Vec<u8> {
        let mut response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(body);
        response
    }

    #[test]
    fn rejects_non_http_urls() {
        let root = temp_root("scheme");
        for url in [
            "file:///C:/x.png",
            "ftp://x/y.png",
            "example.com/a.png",
            "data:image/png;base64,AA",
        ] {
            assert!(matches!(
                fetch_remote_image(url, &root, None),
                Err(RemoteImageError::UnsupportedScheme)
            ));
            assert!(read_cached_remote_image(&root, url).is_none());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn downloads_once_then_serves_from_disk_cache() {
        let root = temp_root("ok");
        let url = serve(vec![ok_response(b"fake-image-bytes")]);
        let path = fetch_remote_image(&url, &root, None).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"fake-image-bytes");
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("img"));
        assert!(path.parent().unwrap().ends_with(REMOTE_IMAGE_DIR));
        // 命中缓存：不再请求（服务端只有一个响应）。
        let again = fetch_remote_image(&url, &root, None).unwrap();
        assert_eq!(again, path);
        let bytes = read_cached_remote_image(&root, &url).unwrap();
        assert_eq!(bytes, b"fake-image-bytes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_oversized_content_length_and_stream() {
        let root = temp_root("too-large");
        // 头声明超限：即使响应体很小也直接拒绝。
        let url = serve(vec![ok_response(b"0123456789")]);
        assert!(matches!(
            fetch_with_limit(&url, &root, None, 4),
            Err(RemoteImageError::TooLarge)
        ));
        // 无 Content-Length：流式读到上限中止。
        let body = [b'x'; 32];
        let mut chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
        let mut remaining = &body[..];
        while !remaining.is_empty() {
            let take = remaining.len().min(8);
            chunked.extend_from_slice(format!("{take:x}\r\n").as_bytes());
            chunked.extend_from_slice(&remaining[..take]);
            chunked.extend_from_slice(b"\r\n");
            remaining = &remaining[take..];
        }
        chunked.extend_from_slice(b"0\r\n\r\n");
        let url = serve(vec![chunked]);
        let temp_root2 = temp_root("stream");
        assert!(matches!(
            fetch_with_limit(&url, &temp_root2, None, 16),
            Err(RemoteImageError::TooLarge)
        ));
        // 失败不留残片、不落目标。
        let dir = temp_root2.join(REMOTE_IMAGE_DIR);
        if dir.is_dir() {
            let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
            assert!(leftovers.is_empty(), "failed download leaves no temp files");
        }
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&temp_root2);
    }

    #[test]
    fn non_2xx_returns_status_and_follows_redirect() {
        let root = temp_root("status");
        let response =
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
        let url = serve(vec![response]);
        assert!(matches!(
            fetch_remote_image(&url, &root, None),
            Err(RemoteImageError::Status(404))
        ));

        // 重定向：302 → 目标 200（两个连接）。
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let redirect = format!(
            "HTTP/1.1 302 Found\r\nLocation: {base}/target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .into_bytes();
        let target = ok_response(b"redirected");
        let server_addr = base.clone();
        let listener_thread = thread::spawn(move || {
            let responses = [redirect, target];
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(&response);
            }
        });
        let start_url = format!("{server_addr}/start");
        let path = fetch_remote_image(&start_url, &root, None).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"redirected");
        let _ = listener_thread.join();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_removes_temp_expired_and_lru_over_budget() {
        let root = temp_root("prune");
        let dir = root.join(REMOTE_IMAGE_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let write = |name: &str, len: usize, age_secs: u64| {
            let path = dir.join(name);
            std::fs::write(&path, vec![0u8; len]).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(now - Duration::from_secs(age_secs))
                .unwrap();
            path
        };
        let expired = write("expired.img", 8, 40 * 24 * 3600);
        let oldest = write("oldest.img", 6, 10);
        let newer = write("newer.img", 6, 5);
        let newest = write("newest.img", 6, 1);
        let residue = dir.join("x.img.tmp-1-2");
        std::fs::write(&residue, b"partial").unwrap();

        // 30 天清理 + LRU 上限 12 字节：expired 与残片先没，只剩 newest(6)+newer(6)=12；
        // oldest 超预算被淘汰。
        prune_remote_image_cache_at(&root, now, REMOTE_IMAGE_MAX_AGE, 12);
        assert!(!expired.exists());
        assert!(!residue.exists());
        assert!(!oldest.exists(), "oldest evicted first by mtime");
        assert!(newer.exists() && newest.exists());
        let total: u64 = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.metadata().unwrap().len())
            .sum();
        assert!(total <= 12);
        let _ = std::fs::remove_dir_all(&root);
    }
}

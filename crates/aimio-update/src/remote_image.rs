//! 远程图片下载与磁盘缓存（Phase-3 W3）。
//!
//! 网络仍只在本 crate（ureq + 代理检测）；`aimio-app` 只消费缓存文件字节。
//! 契约：仅 http/https；20s 全局超时 + 最多 5 次重定向（复用 [`crate::github::image_agent`]）；
//! 20MB 体积上限；磁盘缓存 `<cache>/remote-images/<sha256(url)>.img` 原子写；
//! 30 天未用清理、200MB LRU、残片（`.tmp`）清理。

use std::io::{Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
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
/// 只清理超过该时长的 `.tmp` 残片，避免误删并发下载仍在写的临时文件。
const TEMP_RESIDUE_AGE: Duration = Duration::from_secs(10 * 60);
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
    let response = request_image(&agent, url.trim())?;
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

/// 手动跟随重定向（最多 5 跳），每跳先校验目标不是本机/内网地址。
fn request_image(
    agent: &ureq::Agent,
    url: &str,
) -> Result<ureq::http::Response<ureq::Body>, RemoteImageError> {
    let mut current = url.to_owned();
    for _ in 0..=5 {
        validate_public_url(&current)?;
        let response = agent
            .get(&current)
            .header("user-agent", crate::user_agent())
            .call()
            .map_err(|error| RemoteImageError::Http(error.to_string()))?;
        let status = response.status();
        if status.is_redirection() {
            let Some(location) = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
            else {
                return Err(RemoteImageError::Status(status.as_u16()));
            };
            current = resolve_url(&current, location)
                .ok_or_else(|| RemoteImageError::Http("invalid redirect target".into()))?;
            continue;
        }
        if !status.is_success() {
            return Err(RemoteImageError::Status(status.as_u16()));
        }
        return Ok(response);
    }
    Err(RemoteImageError::Http("too many redirects".into()))
}

fn resolve_url(base: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if !is_supported_url(location) {
        if location.starts_with("//") {
            let scheme = base.split("://").next()?;
            return Some(format!("{scheme}:{location}"));
        }
        let scheme_end = base.find("://")?;
        let after = &base[scheme_end + 3..];
        let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
        let origin = &base[..scheme_end + 3 + auth_end];
        if location.starts_with('/') {
            return Some(format!("{origin}{location}"));
        }
        let path = after[auth_end..].split(['?', '#']).next().unwrap_or("");
        let dir = match path.rfind('/') {
            Some(index) => &path[..=index],
            None => "/",
        };
        return Some(format!("{origin}{dir}{location}"));
    }
    Some(location.to_owned())
}

fn validate_public_url(url: &str) -> Result<(), RemoteImageError> {
    // 单元测试用本机 mock 服务器验证缓存/重定向/体积限额；生产路径拒绝本机与内网。
    if cfg!(test) {
        return Ok(());
    }
    let Some((host, port)) = url_host(url) else {
        return Err(RemoteImageError::Http("invalid image url".into()));
    };
    if host.eq_ignore_ascii_case("localhost") || host.ends_with(".localhost") {
        return Err(RemoteImageError::Http("blocked local image address".into()));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return is_public_ip(ip)
            .then_some(())
            .ok_or_else(|| RemoteImageError::Http("blocked local image address".into()));
    }
    let Ok(addrs) = (host.as_str(), port).to_socket_addrs() else {
        return Err(RemoteImageError::Http("image host did not resolve".into()));
    };
    let mut resolved = false;
    for addr in addrs {
        resolved = true;
        if !is_public_ip(addr.ip()) {
            return Err(RemoteImageError::Http("blocked local image address".into()));
        }
    }
    if !resolved {
        return Err(RemoteImageError::Http("image host did not resolve".into()));
    }
    Ok(())
}

fn url_host(url: &str) -> Option<(String, u16)> {
    let scheme_end = url.find("://")?;
    let default_port = match &url[..scheme_end] {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let rest = &url[scheme_end + 3..];
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if let Some(rest) = host_port.strip_prefix('[') {
        let (ipv6, tail) = rest.split_once(']')?;
        let port = match tail {
            "" => default_port,
            _ => tail.strip_prefix(':')?.parse().ok()?,
        };
        return Some((ipv6.to_owned(), port));
    }
    match host_port.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|ch| ch.is_ascii_digit()) => {
            Some((host.to_owned(), port.parse().ok()?))
        }
        _ => Some((host_port.to_owned(), default_port)),
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (o[1] & 0xc0) == 64))
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(v4));
            }
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
                || v6.is_multicast())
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
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if name.contains(".tmp") {
            let stale = now
                .duration_since(modified)
                .map(|age| age > TEMP_RESIDUE_AGE)
                .unwrap_or(false);
            if stale {
                let _ = std::fs::remove_file(&path);
            }
            continue;
        }
        if !name.ends_with(".img") {
            continue;
        }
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
    include!("remote_image_tests.rs");
}

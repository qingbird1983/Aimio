//! 安装包下载（Q-062，ADR-0012）。
//!
//! 流式写盘 + sha256 增量哈希 + 进度回调 + 协作式取消；
//! 下载完成按 GitHub assets 的 `digest` 校验，不一致即删文件报错。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering as AtomicOrdering;

use sha2::{Digest, Sha256};

use crate::github::MAX_INSTALLER_BYTES;
use crate::{UpdateError, github};

/// 单读缓冲：64KB——进度粒度足够细，又不至于频繁回调。
const READ_BUF_BYTES: usize = 64 * 1024;

// 协作式取消令牌与翻译 provider 共用 aimio-config 的单一实现（审计 16·20）。
pub use aimio_config::CancelToken;

/// 下载进度：已接收字节数与总字节数（服务端未给 Content-Length 时 total 为 0）。
pub type Progress = (u64, u64);

/// 默认安装包下载目录：`%TEMP%\Aimio-update`（可重建缓存，不入库）。
pub fn default_download_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("Aimio-update")
}

/// 下载安装包到 `dest_dir`（文件名用资产名），完成后按 `asset.sha256` 校验。
///
/// 返回落盘路径；取消时删除半成品并返回 [`UpdateError::Cancelled`]。
pub fn download(
    asset: &github::InstallerAsset,
    dest_dir: &Path,
    proxy: Option<&str>,
    cancel: &CancelToken,
    mut on_progress: impl FnMut(Progress),
) -> Result<PathBuf, UpdateError> {
    if cancel.is_cancelled() {
        return Err(UpdateError::Cancelled);
    }
    if asset.size > MAX_INSTALLER_BYTES {
        return Err(UpdateError::TooLarge);
    }
    std::fs::create_dir_all(dest_dir)?;
    sweep_stale_parts(dest_dir, &asset.name);
    let Some(expected_sha) = asset.sha256.clone() else {
        return Err(UpdateError::MissingDigest);
    };
    // 资产名来自发布元数据：含路径分隔符的名字可写出下载目录（供应链前提下
    // 的纵深防御，一行代价，审计 16 备忘）。
    if asset.name.contains(['/', '\\']) {
        return Err(UpdateError::Http("invalid installer asset name".into()));
    }
    let dest = dest_dir.join(&asset.name);
    static PART_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let temp = dest_dir.join(format!(
        ".{}.part-{}-{}",
        asset.name,
        std::process::id(),
        PART_SEQ.fetch_add(1, AtomicOrdering::Relaxed)
    ));

    let agent = github::http_agent(proxy);
    let response = agent
        .get(&asset.url)
        .header("accept", "application/octet-stream")
        .header("user-agent", crate::user_agent())
        .call()
        .map_err(|error| UpdateError::Http(error.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(UpdateError::HttpStatus(status.as_u16()));
    }
    // 响应头声明超限直接报错，不开始写盘（发现 18f）；头缺失才用资产元数据兜底。
    let content_length = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok());
    let total = resolve_total(content_length, asset.size)?;

    let mut file = std::fs::File::create(&temp)?;
    let mut reader = response.into_body().into_reader();
    let mut hasher = Sha256::new();
    let result = pump(&mut reader, &mut file, &mut hasher, cancel, |received| {
        on_progress((received, total))
    });
    drop(file);
    match result {
        Ok(received) => {
            if total > 0 && received != total {
                let _ = std::fs::remove_file(&temp);
                return Err(UpdateError::Http(format!(
                    "download size mismatch: expected {total}, got {received}"
                )));
            }
            let actual = format!("{:x}", hasher.finalize());
            if actual != expected_sha {
                let _ = std::fs::remove_file(&temp);
                return Err(UpdateError::DigestMismatch {
                    expected: expected_sha,
                    actual,
                });
            }
            if let Err(error) = std::fs::rename(&temp, &dest) {
                let _ = std::fs::remove_file(&temp);
                return Err(error.into());
            }
            on_progress((received, received.max(total)));
            Ok(dest)
        }
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            Err(error)
        }
    }
}

/// 清理中断（崩溃/断电）后遗留的该安装包 `.part-*` 半成品。
fn sweep_stale_parts(dest_dir: &Path, asset_name: &str) {
    let prefix = format!(".{asset_name}.part-");
    let Ok(entries) = std::fs::read_dir(dest_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(&prefix))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// 由响应头与资产元数据确定进度总量（纯函数，便于单测；发现 18f）：
/// - 头里 Content-Length 超过上限 → 直接 `TooLarge`，不开始写盘；
/// - 头缺失或不可解析 → 用 `asset.size`（GitHub 元数据）兜底；
/// - 头在限额内 → 以声明值为准。
fn resolve_total(content_length: Option<u64>, asset_size: u64) -> Result<u64, UpdateError> {
    match content_length {
        Some(size) if size > MAX_INSTALLER_BYTES => Err(UpdateError::TooLarge),
        Some(size) => Ok(size),
        None => Ok(asset_size),
    }
}

/// 流式搬运：读一块 → 写一块 → 哈希一块 → 回调一次；读到 EOF 返回累计字节。
/// 抽成泛型函数是为了用内存 reader 单测，不发真实网络请求。
fn pump<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    hasher: &mut Sha256,
    cancel: &CancelToken,
    mut on_progress: impl FnMut(u64),
) -> Result<u64, UpdateError> {
    let mut buf = vec![0u8; READ_BUF_BYTES];
    let mut received: u64 = 0;
    loop {
        if cancel.is_cancelled() {
            return Err(UpdateError::Cancelled);
        }
        let read = reader.read(&mut buf)?;
        if read == 0 {
            return Ok(received);
        }
        hasher.update(&buf[..read]);
        writer.write_all(&buf[..read])?;
        received += read as u64;
        if received > MAX_INSTALLER_BYTES {
            return Err(UpdateError::TooLarge);
        }
        on_progress(received);
    }
}

/// 校验下载文件的实际 sha256 与期望一致（下载流水线内部强校验的独立复核
/// 口径；生产零调用，仅供测试直接验证哈希语义——审计 43·42）。
#[cfg(test)]
pub(crate) fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), UpdateError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let cancel = CancelToken::new();
    let mut sink = std::io::sink();
    let mut reader = std::io::BufReader::new(&mut file);
    pump(&mut reader, &mut sink, &mut hasher, &cancel, |_| {})?;
    let actual = format!("{:x}", hasher.finalize());
    if actual != expected_hex.to_ascii_lowercase() {
        return Err(UpdateError::DigestMismatch {
            expected: expected_hex.to_owned(),
            actual,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const PAYLOAD: &[u8] = b"aimio-fake-installer-payload-0123456789";

    fn sha256_hex(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }

    #[test]
    fn pumps_stream_with_progress_and_hash() {
        let mut hasher = Sha256::new();
        let mut dest = Vec::new();
        let mut progress = Vec::new();
        let received = pump(
            &mut Cursor::new(PAYLOAD),
            &mut dest,
            &mut hasher,
            &CancelToken::new(),
            |received| progress.push(received),
        )
        .unwrap();
        assert_eq!(received, PAYLOAD.len() as u64);
        assert_eq!(dest, PAYLOAD);
        assert_eq!(format!("{:x}", hasher.finalize()), sha256_hex(PAYLOAD));
        assert_eq!(progress.last().copied(), Some(PAYLOAD.len() as u64));
    }

    #[test]
    fn cancel_stops_pump() {
        let mut hasher = Sha256::new();
        let mut dest = Vec::new();
        let cancel = CancelToken::new();
        cancel.cancel();
        assert!(matches!(
            pump(
                &mut Cursor::new(PAYLOAD),
                &mut dest,
                &mut hasher,
                &cancel,
                |_| {}
            ),
            Err(UpdateError::Cancelled)
        ));
        assert!(dest.is_empty(), "取消后不写目标");
    }

    #[test]
    fn oversized_content_length_is_rejected_not_downgraded() {
        // 发现 18f：响应头声明超限必须直接报 TooLarge，不得静默退回 asset.size 继续下载。
        assert!(matches!(
            resolve_total(Some(MAX_INSTALLER_BYTES + 1), 1),
            Err(UpdateError::TooLarge)
        ));
        // 限额内按声明值（含恰好压线的边界）。
        assert_eq!(resolve_total(Some(1024), 4096).unwrap(), 1024);
        assert_eq!(
            resolve_total(Some(MAX_INSTALLER_BYTES), 4096).unwrap(),
            MAX_INSTALLER_BYTES
        );
        // 头缺失或不可解析：用 GitHub 元数据兜底。
        assert_eq!(resolve_total(None, 4096).unwrap(), 4096);
    }

    #[test]
    fn stale_part_files_are_swept_for_this_installer_only() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-sweep-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let stale = dir.join(".setup.exe.part-1-0");
        let other = dir.join(".other.exe.part-1-0");
        let keep = dir.join("keep.txt");
        std::fs::write(&stale, b"partial").unwrap();
        std::fs::write(&other, b"partial").unwrap();
        std::fs::write(&keep, b"data").unwrap();
        sweep_stale_parts(&dir, "setup.exe");
        assert!(!stale.exists(), "stale part for this installer is removed");
        assert!(other.exists(), "other installers' parts are untouched");
        assert!(keep.exists(), "unrelated files are untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_matches_and_rejects_wrong_digest() {
        let path = std::env::temp_dir().join(format!(
            "aimio-download-test-{}-{}.bin",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, PAYLOAD).unwrap();
        verify_file_sha256(&path, &sha256_hex(PAYLOAD)).unwrap();
        assert!(matches!(
            verify_file_sha256(&path, &"0".repeat(64)),
            Err(UpdateError::DigestMismatch { .. })
        ));
        std::fs::remove_file(&path).ok();
    }

    // ── HTTP 交互层端到端（审计 43·43：mock 服务器，与 remote_image_tests 同款）──

    /// 单响应 mock：accept 一次连接、回一段预置字节后关闭。
    fn serve_once(response: Vec<u8>) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(&response);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/aimio-0.0.0-setup.exe")
    }

    fn status_response(code: u16) -> Vec<u8> {
        format!("HTTP/1.1 {code} NOPE\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .into_bytes()
    }

    fn ok_response(headers: &str, body: &[u8]) -> Vec<u8> {
        let mut response =
            format!("HTTP/1.1 200 OK\r\n{headers}Connection: close\r\n\r\n").into_bytes();
        response.extend_from_slice(body);
        response
    }

    fn asset(url: &str, size: u64, sha: Option<String>) -> github::InstallerAsset {
        github::InstallerAsset {
            name: "aimio-0.0.0-setup.exe".to_owned(),
            url: url.to_owned(),
            size,
            sha256: sha,
        }
    }

    fn no_leftover(dir: &std::path::Path) -> bool {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .all(|entry| !entry.file_name().to_string_lossy().contains(".part-"))
            })
            .unwrap_or(true)
    }

    #[test]
    fn download_rejects_non_success_status_and_leaves_no_part() {
        let url = serve_once(status_response(404));
        let dir = std::env::temp_dir().join(format!("aimio-dl-404-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cancel = CancelToken::new();
        let result = download(
            &asset(&url, PAYLOAD.len() as u64, Some(sha256_hex(PAYLOAD))),
            &dir,
            None,
            &cancel,
            |_| {},
        );
        assert!(matches!(result, Err(UpdateError::HttpStatus(404))));
        assert!(no_leftover(&dir), "no part file survives a failed request");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn download_writes_payload_and_reports_progress_on_success() {
        let url = serve_once(ok_response(
            &format!("Content-Length: {}\r\n", PAYLOAD.len()),
            PAYLOAD,
        ));
        let dir = std::env::temp_dir().join(format!("aimio-dl-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cancel = CancelToken::new();
        let mut last_progress = None;
        let result = download(
            &asset(&url, PAYLOAD.len() as u64, Some(sha256_hex(PAYLOAD))),
            &dir,
            None,
            &cancel,
            |progress| last_progress = Some(progress),
        );
        let dest = result.expect("download succeeds");
        assert_eq!(std::fs::read(&dest).unwrap(), PAYLOAD);
        assert_eq!(
            last_progress,
            Some((PAYLOAD.len() as u64, PAYLOAD.len() as u64)),
            "final progress reports full amount"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn download_rejects_digest_mismatch_and_cleans_temp() {
        let body = b"tampered payload";
        let url = serve_once(ok_response(
            &format!("Content-Length: {}\r\n", body.len()),
            body,
        ));
        let dir = std::env::temp_dir().join(format!("aimio-dl-digest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cancel = CancelToken::new();
        let result = download(
            &asset(&url, body.len() as u64, Some(sha256_hex(PAYLOAD))),
            &dir,
            None,
            &cancel,
            |_| {},
        );
        assert!(matches!(result, Err(UpdateError::DigestMismatch { .. })));
        assert!(no_leftover(&dir), "mismatched temp file is removed");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn download_rejects_size_mismatch_and_cleans_temp() {
        // 声明 10 字节、实际只发 5 字节：EOF 提前，size mismatch 拒绝落盘。
        let url = serve_once(ok_response("Content-Length: 10\r\n", b"12345"));
        let dir = std::env::temp_dir().join(format!("aimio-dl-size-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cancel = CancelToken::new();
        let result = download(
            &asset(&url, 10, Some(sha256_hex(b"12345"))),
            &dir,
            None,
            &cancel,
            |_| {},
        );
        assert!(
            matches!(
                &result,
                // 提前 EOF 在 ureq 读层报 Io(UnexpectedEof)；报文完整但字节不足
                // 时走 size mismatch——两者都必须拒绝落盘。
                Err(UpdateError::Io(_)) | Err(UpdateError::Http(_))
            ),
            "short body must be rejected: {result:?}"
        );
        assert!(no_leftover(&dir));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn download_rejects_missing_digest_and_bad_asset_name() {
        let dir = std::env::temp_dir().join(format!("aimio-dl-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cancel = CancelToken::new();
        // digest 缺失：下载阶段直接拒绝（校验强制，审计 43·9）。
        let no_digest = github::InstallerAsset {
            sha256: None,
            ..asset("http://127.0.0.1:1/x", PAYLOAD.len() as u64, None)
        };
        assert!(matches!(
            download(&no_digest, &dir, None, &cancel, |_| {}),
            Err(UpdateError::MissingDigest)
        ));
        // 资产名带路径分隔符：拒绝写出下载目录。
        let mut traversal = asset("http://127.0.0.1:1/x", 1, Some(sha256_hex(PAYLOAD)));
        traversal.name = "../escape.exe".to_owned();
        assert!(matches!(
            download(&traversal, &dir, None, &cancel, |_| {}),
            Err(UpdateError::Http(_))
        ));
        std::fs::remove_dir_all(&dir).ok();
    }
}

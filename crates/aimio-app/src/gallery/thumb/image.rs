//! 缩略图部门 · 图片缩略后台解码任务（Q-244）：固定低清档宽（GIF 仅首帧）+ stamp 节流。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime};

use aimio_markdown::media::image::RasterImage;
use aimio_markdown::media::image::thumb::decode_thumb_scaled_raw;

use crate::md_base::CpuiCodec;

use super::scale::THUMB_W;

/// 源图片读取上限（与查看器口径一致：256 MiB）。
const MAX_SOURCE_BYTES: u64 = 256 * 1024 * 1024;
/// 图片文件 stamp 重查最小间隔（render 每帧调用，避免每帧同步 metadata）。
const STAMP_MIN_INTERVAL: Duration = Duration::from_secs(1);

/// stamp 是否到期重查：无记录必查；距上次不足最小间隔跳过（render 每帧进入）。
pub(super) fn stamp_due(last: Option<Instant>, now: Instant) -> bool {
    match last {
        Some(at) => now.duration_since(at) >= STAMP_MIN_INTERVAL,
        None => true,
    }
}

pub(super) fn file_stamp(path: &Path) -> (Option<SystemTime>, u64) {
    match std::fs::metadata(path) {
        Ok(meta) => (meta.modified().ok(), meta.len()),
        Err(_) => (None, 0),
    }
}

/// 后台解码图片缩略：读文件 + `decode_thumb_scaled_raw`（固定 256 宽，GIF 仅首帧）。
pub(super) fn spawn_image_decode(
    path: PathBuf,
    waker: cpui::Waker,
) -> Receiver<Result<RasterImage, ()>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = std::fs::metadata(&path)
            .ok()
            .filter(|meta| meta.len() <= MAX_SOURCE_BYTES)
            .and_then(|_| std::fs::read(&path).ok())
            .and_then(|bytes| decode_thumb_scaled_raw(&bytes, THUMB_W, &CpuiCodec).ok())
            .ok_or(());
        let _ = tx.send(result);
        waker.wake();
    });
    rx
}

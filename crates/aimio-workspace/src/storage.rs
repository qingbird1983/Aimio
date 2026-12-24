//! 数据/缓存目录分类统计、清理与译文缓存自动回收（Phase-21；零 UI）。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 译文缓存自动回收：超过 90 天未用即清理。
pub const TRANSLATION_MAX_AGE_SECS: u64 = 90 * 24 * 60 * 60;
/// 译文缓存自动回收：总量上限 200MB（两域合计，按 mtime 从旧到新淘汰）。
pub const TRANSLATION_MAX_BYTES: u64 = 200 * 1024 * 1024;

/// 各类缓存占用（字节）。`config.json` 与用户原文不计入、不可清理。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StorageUsage {
    pub translation_free: u64,
    pub translation_model: u64,
    pub remote_images: u64,
    pub tree_snapshots: u64,
}

impl StorageUsage {
    pub fn translation_total(&self) -> u64 {
        self.translation_free + self.translation_model
    }

    pub fn total(&self) -> u64 {
        self.translation_total() + self.remote_images + self.tree_snapshots
    }
}

/// 统计各分类缓存占用；目录缺失按 0，读取错误跳过（统计是只读展示，不 panic）。
pub fn storage_usage(cache_dir: &Path, data_dir: &Path) -> StorageUsage {
    let translation = cache_dir.join(aimio_translate::TRANSLATION_DIR);
    StorageUsage {
        translation_free: domain_size(&translation, aimio_translate::DOMAIN_FREE),
        translation_model: domain_size(&translation, aimio_translate::DOMAIN_MODEL),
        remote_images: dir_size(&cache_dir.join("remote-images")),
        tree_snapshots: dir_size(&data_dir.join("workspaces")),
    }
}

/// 某域在全部工作区桶（含 `_loose`）下的总量。
fn domain_size(translation_root: &Path, domain: &str) -> u64 {
    let Ok(entries) = std::fs::read_dir(translation_root) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .map(|bucket| dir_size(&bucket.join(domain)))
        .sum()
}

/// 递归统计目录内普通文件字节数；目录不存在为 0。
///
/// 不跟随符号链接（`symlink_metadata`；审计 35 Nice）：链接到目录的自指环此前
/// 会无限递归栈溢出，链接条目一律不计入占用。
pub fn dir_size(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if metadata.is_symlink() {
        return 0;
    }
    if metadata.is_file() {
        return metadata.len();
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries.flatten().map(|entry| dir_size(&entry.path())).sum()
}

/// 人类可读大小（B / KB / MB / GB，一位小数；只用于设置页展示）。
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    const GB: f64 = MB * 1024.;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.1} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 清某一引擎域的译文缓存（保留另一域）。
pub fn clear_translation_domain(cache_dir: &Path, domain: &str) -> std::io::Result<()> {
    aimio_translate::clear_domain_cache(cache_dir, domain)
}

/// 清远程图片缓存（纯可丢弃缓存）。
pub fn clear_remote_images(cache_dir: &Path) -> std::io::Result<()> {
    remove_dir_if_exists(&cache_dir.join("remote-images"))
}

/// 清目录树快照（可重建数据）。
pub fn clear_tree_snapshots(data_dir: &Path) -> std::io::Result<()> {
    remove_dir_if_exists(&data_dir.join("workspaces"))
}

/// 清全部缓存：译文两域 + 远程图片 + 目录树快照；保留 `models-dev.json` 与配置。
pub fn clear_all_caches(cache_dir: &Path, data_dir: &Path) -> std::io::Result<()> {
    remove_dir_if_exists(&cache_dir.join(aimio_translate::TRANSLATION_DIR))?;
    remove_dir_if_exists(&cache_dir.join("remote-images"))?;
    clear_tree_snapshots(data_dir)
}

fn remove_dir_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// 启动一次性清理旧版平铺译文缓存（`cache/translation/*.json` 与 cache 根下散落
/// `*.json`，保留 `models-dev.json`）；新布局只认桶/域子目录，不受影响。
pub fn cleanup_legacy_translation_cache(cache_dir: &Path) -> std::io::Result<()> {
    aimio_translate::clear_legacy_translation_cache(cache_dir)?;
    let entries = match std::fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.file_name() != Some(std::ffi::OsStr::new("models-dev.json"))
            && path.extension().and_then(|ext| ext.to_str()) == Some("json")
        {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

/// 译文缓存自动回收：先清超龄文件，再按 mtime 从旧到新淘汰至总量不超上限。
/// 返回删除的文件数；目录缺失返回 0。
pub fn prune_translation_cache(
    cache_dir: &Path,
    now_epoch_secs: u64,
    max_age_secs: u64,
    max_bytes: u64,
) -> usize {
    let root = cache_dir.join(aimio_translate::TRANSLATION_DIR);
    let mut files: Vec<(PathBuf, u64, u64)> = Vec::new();
    collect_files(&root, &mut files);
    let mut removed = 0;
    let mut kept: Vec<(PathBuf, u64, u64)> = Vec::new();
    for (path, size, mtime) in files {
        if now_epoch_secs.saturating_sub(mtime) > max_age_secs {
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        } else {
            kept.push((path, size, mtime));
        }
    }
    let mut total: u64 = kept.iter().map(|(_, size, _)| *size).sum();
    if total > max_bytes {
        kept.sort_by_key(|(_, _, mtime)| *mtime);
        for (path, size, _) in kept {
            if total <= max_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
                total = total.saturating_sub(size);
            }
        }
    }
    removed
}

fn collect_files(dir: &Path, out: &mut Vec<(PathBuf, u64, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_files(&path, out);
        } else if metadata.is_file() {
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            out.push((path, metadata.len(), mtime));
        }
    }
}

/// 当前 Unix 秒（自动回收传入时刻；失败回退 0）。
pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "aimio-storage-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn seed(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("mkdir");
        }
        std::fs::write(path, vec![b'x'; bytes]).expect("write");
    }

    #[test]
    fn usage_separates_domains_and_clearing_one_keeps_the_other() {
        let base = temp_dir("usage");
        let cache = base.join("cache");
        let data = base.join("data");
        seed(&cache.join("translation/ws-aaa/free/doc.json"), 10);
        seed(&cache.join("translation/ws-aaa/model/doc.json"), 20);
        seed(&cache.join("translation/_loose/free/other.json"), 5);
        seed(&cache.join("remote-images/img.bin"), 30);
        seed(&cache.join("models-dev.json"), 7);
        seed(&data.join("workspaces/ws-aaa.json"), 40);

        let usage = storage_usage(&cache, &data);
        assert_eq!(usage.translation_free, 15);
        assert_eq!(usage.translation_model, 20);
        assert_eq!(usage.remote_images, 30);
        assert_eq!(usage.tree_snapshots, 40);

        clear_translation_domain(&cache, aimio_translate::DOMAIN_FREE).expect("clear free");
        assert!(!cache.join("translation/ws-aaa/free/doc.json").exists());
        assert!(!cache.join("translation/_loose/free/other.json").exists());
        assert!(cache.join("translation/ws-aaa/model/doc.json").exists());

        clear_all_caches(&cache, &data).expect("clear all");
        assert!(!cache.join("translation/ws-aaa/model/doc.json").exists());
        assert!(!cache.join("remote-images/img.bin").exists());
        assert!(!data.join("workspaces/ws-aaa.json").exists());
        assert!(
            cache.join("models-dev.json").exists(),
            "catalog cache must survive clear all"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_removes_expired_then_largest_gap_by_oldest_mtime() {
        let base = temp_dir("prune");
        let cache = base.join("cache");
        let old = cache.join("translation/ws-a/free/old.json");
        let mid = cache.join("translation/ws-a/model/mid.json");
        let new = cache.join("translation/_loose/free/new.json");
        seed(&old, 10);
        seed(&mid, 10);
        seed(&new, 10);
        // 用写文件顺序 + 显式 sleep 拉开 mtime 粒度（Windows 文件时间足够细，但保守用 utime 不可移植）。
        std::thread::sleep(std::time::Duration::from_millis(20));
        seed(&mid, 10);
        std::thread::sleep(std::time::Duration::from_millis(20));
        seed(&new, 10);

        // 只清超龄：把 old 视为 100 天前，其余视为 1 天前。
        let now = now_epoch_secs();
        let removed =
            prune_translation_cache(&cache, now + 100 * 24 * 3600, 90 * 24 * 3600, u64::MAX);
        // old/mid/new 的 mtime 都是现在，now+100 天时全部超龄。
        assert_eq!(removed, 3);
        assert!(!old.exists() && !mid.exists() && !new.exists());

        seed(&old, 10);
        std::thread::sleep(std::time::Duration::from_millis(20));
        seed(&mid, 10);
        std::thread::sleep(std::time::Duration::from_millis(20));
        seed(&new, 10);
        // 上限 15 字节：按 mtime 从旧到新删，只剩最新 10 字节那个。
        let removed = prune_translation_cache(&cache, now_epoch_secs(), 90 * 24 * 3600, 15);
        assert_eq!(removed, 2);
        assert!(!old.exists());
        assert!(!mid.exists());
        assert!(new.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn legacy_flat_cache_is_removed_but_bucket_layout_and_catalog_survive() {
        let base = temp_dir("legacy");
        let cache = base.join("cache");
        seed(&cache.join("translation/legacy-flat.json"), 1);
        seed(&cache.join("translation/ws-a/free/keep.json"), 1);
        seed(&cache.join("stray.json"), 1);
        seed(&cache.join("models-dev.json"), 1);
        cleanup_legacy_translation_cache(&cache).expect("cleanup");
        assert!(!cache.join("translation/legacy-flat.json").exists());
        assert!(!cache.join("stray.json").exists());
        assert!(cache.join("translation/ws-a/free/keep.json").exists());
        assert!(cache.join("models-dev.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}

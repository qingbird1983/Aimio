//! 原子文件写入：同目录唯一临时文件 → fsync → rename 覆盖目标。

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_path_for(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = OsString::from(".");
    match path.file_name() {
        Some(file) => name.push(file),
        None => name.push("aimio"),
    }
    name.push(format!(".{}.{seq}.aimio-tmp", std::process::id()));
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// 原子写：先写同目录唯一临时文件（fsync 落盘）再改名覆盖目标。
///
/// 直接 `fs::write` 是先截断再写入——写一半崩溃 / 断电 / 磁盘满会把原文件留在半截状态；
/// 每个调用用独立临时文件名，避免多窗口并发保存或同目录 `README` / `README.md` 互踩。
/// 父目录自动创建（幂等）：缓存分类布局后写入点落在 `translation/`、`models/` 等
/// 子目录，首次写入时目录还不存在（Q-076）。
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = temp_path_for(path);
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        use std::io::Write as _;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_paths_are_unique_across_calls_and_sibling_files() {
        let dir = Path::new("dir");
        let a = temp_path_for(&dir.join("README"));
        let b = temp_path_for(&dir.join("README.md"));
        assert_ne!(a, b);
        let c = temp_path_for(&dir.join("config.json"));
        let d = temp_path_for(&dir.join("config.json"));
        assert_ne!(c, d);
    }

    #[test]
    fn concurrent_writes_keep_valid_content_and_leave_no_tmp_files() {
        let dir = std::env::temp_dir().join(format!("aimio-atomic-stress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let target = dir.join("config.json");

        let payloads: Vec<String> = (0..8)
            .map(|id| format!(r#"{{"worker":{id},"pad":"{}"}}"#, "x".repeat(4096)))
            .collect();

        std::thread::scope(|scope| {
            for payload in &payloads {
                let path = target.clone();
                scope.spawn(move || {
                    for _ in 0..15 {
                        // Windows 上多句柄同瞬 rename 同一目标可能瞬态返回 PermissionDenied，
                        // 这里验证即使竞争发生也绝不写出残缺或空文件。
                        let _ = write_atomic(&path, payload.as_bytes());
                    }
                });
            }
        });

        // 竞争结束后再来一次确定成功写入，并校验之前竞争也没损坏文件。
        let content = std::fs::read_to_string(&target).expect("target exists");
        assert!(
            payloads.contains(&content),
            "corrupted content len={}",
            content.len()
        );
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".aimio-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        std::fs::remove_dir_all(&dir).ok();
    }
}

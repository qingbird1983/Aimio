//! 原子文件写入：同目录唯一临时文件 → fsync → rename 覆盖目标。

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 原子写临时文件的后缀；清扫崩溃残留时按它匹配。
const TMP_SUFFIX: &str = ".aimio-tmp";

fn temp_path_for(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    // 临时名不再内嵌完整原名（审计 45·10）：合法近 255 字符的长文件名再加前缀/后缀
    // 会超过单组件上限导致保存 InvalidFilename；短名 + pid + 递增序号同目录唯一即可。
    let name = OsString::from(format!(".aimio-{}-{seq}{TMP_SUFFIX}", std::process::id()));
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
    // Windows 上杀软/索引器/其它句柄瞬时占用目录或目标时，建目录、建临时文件、rename
    // 覆盖都可能返回 PermissionDenied (os error 5)。整段流程退避重试（每轮新临时文件），
    // 最长约 2.5s：覆盖首次运行新构建 exe 被安全软件扫描/占用的窗口，避免偶发拒绝就判失败。
    let mut attempt = 0u32;
    loop {
        match write_once(path, bytes) {
            Ok(()) => return Ok(()),
            Err(error)
                if cfg!(windows)
                    && error.kind() == std::io::ErrorKind::PermissionDenied
                    && attempt < 6 =>
            {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(20 << attempt));
            }
            Err(error) => return Err(error),
        }
    }
}

fn write_once(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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

/// 清扫目录里崩溃残留的临时文件（发现 20d）：进程死在 `File::create` 与 `rename`
/// 之间时，`*.aimio-tmp` 无人认领、永久残留。挂在配置目录首次创建 / 应用启动路径
/// 调一次，**不要**挂进每次 [`write_atomic`]——一次 O(1) 写盘不该附带一次目录遍历。
/// 审计 16·19：译文/缩略等缓存写在配置根的子目录（`cache/translation/` 等），
/// 再下探一层子目录；只删匹配 [`TMP_SUFFIX`] 的文件，删不掉的下次启动再清。
/// 返回删除的文件数（供测试断言）。
pub(crate) fn sweep_temp_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(TMP_SUFFIX) {
            removed += std::fs::remove_file(entry.path()).is_ok() as usize;
        } else if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            removed += sweep_flat(&entry.path());
        }
    }
    removed
}

/// 单层清扫（子目录不再下探）。
fn sweep_flat(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(TMP_SUFFIX))
        .filter_map(|entry| std::fs::remove_file(entry.path()).ok())
        .count()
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
        let name = c.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with(TMP_SUFFIX), "{name}");
        assert!(
            name.len() < 48,
            "temp name must not embed full target name: {name}"
        );
    }

    #[test]
    fn long_valid_filename_saves_atomically() {
        // 审计 45·10：240 字符合法长文件名加旧临时名后缀会超单组件上限保存失败。
        let dir = std::env::temp_dir().join(format!("aimio-long-name-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let name = format!("{}.md", "a".repeat(237));
        let path = dir.join(&name);
        write_atomic(&path, b"long name content").expect("long filename saves");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "long name content");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(TMP_SUFFIX))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        std::fs::remove_dir_all(&dir).ok();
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
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(TMP_SUFFIX))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sweep_removes_crash_leftover_tmp_files_and_keeps_others() {
        // 发现 20d:进程死在 create 与 rename 之间时 `*.aimio-tmp` 无人认领,
        // 目录初始化时清一次;非临时文件绝不能误删。
        let dir = std::env::temp_dir().join(format!("aimio-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let leftover = dir.join(".config.json.4242.7.aimio-tmp");
        let plain = dir.join("config.json");
        std::fs::write(&leftover, b"half written").expect("seed tmp");
        std::fs::write(&plain, b"{}").expect("seed file");

        assert_eq!(sweep_temp_files(&dir), 1);
        assert!(!leftover.exists(), "tmp leftover must be removed");
        assert!(plain.exists(), "regular files must survive the sweep");
        assert_eq!(sweep_temp_files(&dir), 0, "second sweep finds nothing");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 审计 16·19：缓存的原子写残片落在配置根的子目录（`cache/translation/` 等），
    /// 清扫要下探一层才能收到。
    #[test]
    fn sweep_reaches_one_level_of_subdirectories() {
        let dir = std::env::temp_dir().join(format!("aimio-sweep-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("translation");
        std::fs::create_dir_all(&sub).unwrap();
        let leftover = sub.join(".doc.99.1.aimio-tmp");
        std::fs::write(&leftover, b"partial").unwrap();
        assert_eq!(sweep_temp_files(&dir), 1, "subdir residue is collected");
        assert!(!leftover.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

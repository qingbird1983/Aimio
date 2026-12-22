//! 译文导出与缓存清理纯逻辑：导出目标判定、本次导出时间戳校验、缓存目录清理。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 导出目标是当前文档本身 → 拒绝（导出只产出派生文件，原文仅由保存写回）。
pub fn is_source_target(target: &Path, document: Option<&Path>) -> bool {
    document == Some(target)
}

/// 目标是不是本次会话刚导出、且之后没被外部改过的文件（是则不重复确认）。
pub fn export_is_expected(target: &Path, last_export: Option<&(PathBuf, SystemTime)>) -> bool {
    let Some((path, stamp)) = last_export else {
        return false;
    };
    path == target
        && std::fs::metadata(target)
            .and_then(|meta| meta.modified())
            .ok()
            .as_ref()
            == Some(stamp)
}

/// 删除缓存目录里的译文缓存：清散落的历史 `*.json`（Q-076 之前的部分）、
/// `translation/` 子目录（Q-076 起的实际位置）；`models-dev.json`（目录缓存）
/// 不归缓存管，保留。
pub fn clear_cache_directory(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name() == Some(std::ffi::OsStr::new("translation")) {
                clear_cache_directory(&path)?;
            }
            continue;
        }
        if path.file_name() == Some(std::ffi::OsStr::new("models-dev.json")) {
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_cache_removes_translation_subdir_and_stray_json() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-clear-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("translation")).expect("layout");
        std::fs::write(dir.join("translation").join("doc-hash.json"), "{}").expect("real cache");
        std::fs::write(dir.join("doc-hash.json"), "{}").expect("stray legacy cache");
        std::fs::write(dir.join("models-dev.json"), "{}").expect("catalog");
        clear_cache_directory(&dir).expect("clear");

        assert!(dir.join("models-dev.json").exists(), "catalog must survive");
        assert!(
            !dir.join("translation").join("doc-hash.json").exists(),
            "real cache (translation/) must go"
        );
        assert!(!dir.join("doc-hash.json").exists(), "stray cache must go");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn source_target_and_expected_export_rules() {
        let dir = std::env::temp_dir().join(format!("aimio-export-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("doc.md");
        let target = dir.join("doc.zh.md");
        std::fs::write(&doc, "# a").unwrap();
        std::fs::write(&target, "# 一").unwrap();
        assert!(is_source_target(&doc, Some(&doc)));
        assert!(!is_source_target(&target, Some(&doc)));
        assert!(!is_source_target(&doc, None));

        let stamp = std::fs::metadata(&target)
            .and_then(|meta| meta.modified())
            .unwrap();
        let last = (target.clone(), stamp);
        assert!(export_is_expected(&target, Some(&last)));
        assert!(!export_is_expected(&doc, Some(&last)));
        assert!(!export_is_expected(&target, None));
        std::fs::remove_dir_all(&dir).ok();
    }
}

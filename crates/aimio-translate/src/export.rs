//! 译文导出与缓存清理纯逻辑：导出目标判定、本次导出时间戳校验、缓存目录清理。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 同一路径判定（审计 36·5）：先用统一归一文本（大小写/分隔符/`.`/`..`），
/// 再以 `canonicalize` 兜底（symlink / subst 等文件系统层差异）；两侧都不存在时
/// 仅凭归一文本判定，不把 `None == None` 当作同一文件。
fn same_path(a: &Path, b: &Path) -> bool {
    a == b
        || crate::view::normalized_path_text(a) == crate::view::normalized_path_text(b)
        || matches!(
            (a.canonicalize(), b.canonicalize()),
            (Ok(x), Ok(y)) if x == y
        )
}

/// 导出目标是当前文档本身 → 拒绝（导出只产出派生文件，原文仅由保存写回）。
pub fn is_source_target(target: &Path, document: Option<&Path>) -> bool {
    document.is_some_and(|document| same_path(target, document))
}

/// 目标是不是本次会话刚导出、且之后没被外部改过的文件（是则不重复确认）。
pub fn export_is_expected(target: &Path, last_export: Option<&(PathBuf, SystemTime)>) -> bool {
    let Some((path, stamp)) = last_export else {
        return false;
    };
    same_path(path, target)
        && std::fs::metadata(target)
            .and_then(|meta| meta.modified())
            .ok()
            .as_ref()
            == Some(stamp)
}

/// 删除缓存目录里的译文缓存：清散落的历史 `*.json`（Q-076 之前的部分）、
/// 整个 `translation/` 子目录（含工作区桶与免费源/大模型分域；分域布局后
/// 桶/域下全是嵌套目录，逐层递归会漏删，整目录删除与 `clear_all_caches` 同口径）；
/// `models-dev.json`（目录缓存）与 `remote-images/` 不归本函数管，保留。
pub fn clear_cache_directory(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name() == Some(std::ffi::OsStr::new("translation")) {
                std::fs::remove_dir_all(path)?;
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

/// 只清某一引擎域的译文缓存（`free` 或 `model`），保留另一域：
/// 遍历 `translation/<桶>/<domain>/`，删除对应域目录（桶目录空不删，无文件也无妨）。
pub fn clear_domain_cache(cache_dir: &Path, domain: &str) -> std::io::Result<()> {
    let translation = cache_dir.join(crate::view::TRANSLATION_DIR);
    let entries = match std::fs::read_dir(&translation) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let bucket = entry?.path();
        if !bucket.is_dir() {
            continue;
        }
        let target = bucket.join(domain);
        if target.is_dir() {
            std::fs::remove_dir_all(&target)?;
        }
    }
    Ok(())
}

/// 清旧版平铺译文缓存（一次性）：`cache/translation/*.json` 旧文件与新分域布局不兼容，
/// 直接删掉（可重建）；新布局只认桶/域子目录，不受影响。
pub fn clear_legacy_translation_cache(cache_dir: &Path) -> std::io::Result<()> {
    let translation = cache_dir.join(crate::view::TRANSLATION_DIR);
    let entries = match std::fs::read_dir(&translation) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let path = entry?.path();
        if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_domain_removes_only_that_domain_across_buckets() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-clear-domain-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        for (bucket, domain) in [("ws-a", "free"), ("ws-a", "model"), ("_loose", "free")] {
            let bucket_dir = dir.join("translation").join(bucket);
            std::fs::create_dir_all(bucket_dir.join(domain)).expect("dir");
            std::fs::write(bucket_dir.join(domain).join("doc.json"), "{}").expect("seed");
        }
        std::fs::write(dir.join("models-dev.json"), "{}").expect("catalog");
        clear_domain_cache(&dir, "free").expect("clear free");
        assert!(!dir.join("translation/ws-a/free/doc.json").exists());
        assert!(!dir.join("translation/_loose/free/doc.json").exists());
        assert!(
            dir.join("translation/ws-a/model/doc.json").exists(),
            "model domain must survive free clear"
        );
        assert!(dir.join("models-dev.json").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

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
    fn clear_cache_removes_workspace_bucket_and_domain_layout() {
        // 分域布局:`translation/<桶>/<free|model>/<hash>.json` 全部要删掉(审计 35·1)。
        let dir = std::env::temp_dir().join(format!(
            "aimio-clear-cache-buckets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        for (bucket, domain) in [
            ("ws-aabbccdd", "free"),
            ("ws-aabbccdd", "model"),
            ("_loose", "free"),
        ] {
            let domain_dir = dir.join("translation").join(bucket).join(domain);
            std::fs::create_dir_all(&domain_dir).expect("bucket layout");
            std::fs::write(domain_dir.join("doc-hash.json"), "{}").expect("cache file");
        }
        clear_cache_directory(&dir).expect("clear");

        assert!(
            !dir.join("translation").exists(),
            "bucket/domain layout must be removed entirely"
        );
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

    #[test]
    fn source_target_guard_handles_dotdot_case_and_missing_aliases() {
        let dir = std::env::temp_dir().join(format!("aimio-export-alias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let doc = dir.join("doc.md");
        let other = dir.join("other.md");
        std::fs::write(&doc, "# a").unwrap();
        std::fs::write(&other, "# b").unwrap();

        let dotted = dir.join("sub").join("..").join("doc.md");
        assert!(
            is_source_target(&dotted, Some(&doc)),
            "`..` alias is the source"
        );
        assert!(!is_source_target(&dotted, Some(&other)));

        let stamp = std::fs::metadata(&other)
            .and_then(|meta| meta.modified())
            .unwrap();
        let last = (other.clone(), stamp);
        let dotted_other = dir.join("sub").join("..").join("other.md");
        assert!(export_is_expected(&dotted_other, Some(&last)));

        #[cfg(windows)]
        {
            assert!(
                is_source_target(&dir.join("DOC.MD"), Some(&doc)),
                "case-only alias is the source"
            );
            assert!(export_is_expected(
                &dir.join("SUb/../OTHER.MD"),
                Some(&last)
            ));
        }

        let missing_a = dir.join("missing-a.md");
        let missing_b = dir.join("missing-b.md");
        assert!(
            !is_source_target(&missing_a, Some(&missing_b)),
            "two missing paths are not the same file"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

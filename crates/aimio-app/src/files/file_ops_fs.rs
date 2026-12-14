//! 文件操作的纯磁盘与路径辅助：命名校验、空闲名、大小写安全重命名与子文档缓存迁移。

use std::path::{Path, PathBuf};

/// 文件名上限：Windows 组件上限 255 字节，中文 3 字节/字，这里按字符数给一个保守值。
const NAME_MAX_CHARS: usize = 100;

/// 取第一个不存在的名字：`base`、`base 2`、`base 3`…（`ext` 为 `None` 时不加扩展名）。
pub(crate) fn next_path(dir: &Path, base: &str, ext: Option<&str>) -> PathBuf {
    for count in 1.. {
        let name = if count == 1 {
            base.to_owned()
        } else {
            format!("{base} {count}")
        };
        let file_name = match ext {
            Some(ext) => format!("{name}.{ext}"),
            None => name,
        };
        let path = dir.join(file_name);
        if !path.exists() {
            return path;
        }
    }
    unreachable!("an unused name always exists")
}

/// 文件名合法性：非空、不含 Windows 保留字符与控制字符、不以空格 / 点结尾。
pub(crate) fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= NAME_MAX_CHARS
        && !name.ends_with(' ')
        && !name.ends_with('.')
        && !name.chars().any(|ch| {
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
        })
}

/// 仅改大小写重命名（两步 rename）：第二步失败时把临时文件回滚回原路径。
pub(crate) fn rename_case_only_with<F>(
    path: &Path,
    target: &Path,
    temp: &Path,
    mut rename_fn: F,
) -> std::io::Result<()>
where
    F: FnMut(&Path, &Path) -> std::io::Result<()>,
{
    rename_fn(path, temp)?;
    if let Err(error) = rename_fn(temp, target) {
        let _ = rename_fn(temp, path);
        return Err(error);
    }
    Ok(())
}

/// 枚举路径对应的 Markdown 文档（文件返回自身，目录递归收集 `.md` / `.markdown`）。
pub(crate) fn markdown_targets(root: &Path) -> Vec<PathBuf> {
    if !root.is_dir() {
        return vec![root.to_path_buf()];
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
                    })
            {
                out.push(path);
            }
        }
    }
    out
}

/// 迁移单个路径或整个目录下所有 Markdown 文档的译文缓存（纯路径映射，不读 JSON）。
pub(crate) fn migrate_caches_in(cache_dir: Option<&Path>, from: &Path, to: &Path) {
    let move_one = |old_doc: &Path, new_doc: &Path| {
        let old_dir = cache_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| crate::workspace::document::cache_dir_for(old_doc));
        let new_dir = cache_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| crate::workspace::document::cache_dir_for(new_doc));
        let old_file = aimio_translate::cache_path(&old_dir, old_doc);
        let new_file = aimio_translate::cache_path(&new_dir, new_doc);
        if old_file != new_file && old_file.exists() {
            if let Some(parent) = new_file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::rename(&old_file, &new_file);
        }
    };
    if to.is_dir() {
        for new_doc in markdown_targets(to) {
            if let Ok(rel) = new_doc.strip_prefix(to) {
                move_one(&from.join(rel), &new_doc);
            }
        }
    } else {
        move_one(from, to);
    }
}

pub(crate) fn is_cross_device(error: &std::io::Error) -> bool {
    // EXDEV（Unix 18）/ ERROR_NOT_SAME_DEVICE（Windows 17）；ErrorKind 在 1.85 起有稳定变体。
    if matches!(error.kind(), std::io::ErrorKind::CrossesDevices) {
        return true;
    }
    matches!(error.raw_os_error(), Some(17) | Some(18))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_rejected_when_they_could_break_a_path() {
        assert!(valid_component("notes"));
        assert!(valid_component("笔记 2"));
        assert!(!valid_component(""));
        assert!(!valid_component("a/b"));
        assert!(!valid_component("a\\b"));
        assert!(!valid_component("a:b"));
        assert!(!valid_component("name."));
        assert!(!valid_component("name "));
        assert!(!valid_component("a\nb"));
    }

    #[test]
    fn next_path_skips_taken_names() {
        let dir = std::env::temp_dir().join(format!("aimio-file-ops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let first = next_path(&dir, "未命名", Some("md"));
        assert_eq!(first.file_name().unwrap(), "未命名.md");
        std::fs::write(&first, "").expect("seed");
        let second = next_path(&dir, "未命名", Some("md"));
        assert_eq!(second.file_name().unwrap(), "未命名 2.md");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cross_device_is_recognised_by_os_code() {
        let error = std::io::Error::from_raw_os_error(17);
        assert!(is_cross_device(&error));
        let error = std::io::Error::other("boom");
        assert!(!is_cross_device(&error));
    }

    #[test]
    fn rename_directory_migrates_child_document_caches() {
        let base = std::env::temp_dir().join(format!("aimio-dir-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let old_dir = base.join("old");
        let new_dir = base.join("new");
        let cache_dir = base.join("cache");
        std::fs::create_dir_all(old_dir.join("sub")).unwrap();
        let old_doc = old_dir.join("sub").join("note.md");
        std::fs::write(&old_doc, "# hi").unwrap();
        let old_cache = aimio_translate::cache_path(&cache_dir, &old_doc);
        // 缓存文件用真实写入路径建（write_atomic 自动建父目录，Q-076 起在
        // translation/ 子目录下）。
        aimio_config::write_atomic(&old_cache, br#"{"version":1,"entries":{}}"#).unwrap();

        std::fs::rename(&old_dir, &new_dir).unwrap();
        migrate_caches_in(Some(&cache_dir), &old_dir, &new_dir);

        let new_doc = new_dir.join("sub").join("note.md");
        let new_cache = aimio_translate::cache_path(&cache_dir, &new_doc);
        assert!(new_cache.exists(), "child cache should migrate to new path");
        assert!(!old_cache.exists());
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn case_only_rename_rolls_back_when_second_step_fails() {
        let base = std::env::temp_dir().join(format!("aimio-case-rb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let src = base.join("note.md");
        let dst = base.join("Note.md");
        let tmp = base.join(".aimio-rename-test");
        std::fs::write(&src, "hello").unwrap();

        let err = rename_case_only_with(&src, &dst, &tmp, |a, b| {
            if b == dst {
                Err(std::io::Error::other("injected failure"))
            } else {
                std::fs::rename(a, b)
            }
        });
        assert!(err.is_err());
        assert!(src.exists(), "original file must be restored");
        assert!(!tmp.exists(), "temp file must not remain");
        std::fs::remove_dir_all(&base).ok();
    }
}

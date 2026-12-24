//! 文件操作的纯磁盘与路径辅助：命名校验、空闲名、大小写安全重命名与子文档缓存迁移。

use std::path::{Path, PathBuf};

use crate::scan::{Entry, Kind, ScanOutcome};

/// 文件动作失败原因（文案由 App 映射，不在这里本地化）。
#[derive(Debug)]
pub enum FileError {
    EmptyName,
    InvalidName,
    AlreadyExists,
    CrossDevice,
    Delete(String),
    Io(std::io::Error),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyName => write!(f, "name is empty"),
            Self::InvalidName => write!(f, "invalid file name"),
            Self::AlreadyExists => write!(f, "target already exists"),
            Self::CrossDevice => write!(f, "cross-device move is not supported"),
            Self::Delete(error) => write!(f, "delete failed: {error}"),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl From<std::io::Error> for FileError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// 工作区根 + 所有子目录的数量(菜单据此决定「移动到…」是否出现)。
pub fn dir_count(workspaces: &[PathBuf], scanned: &[(PathBuf, ScanOutcome)]) -> usize {
    let mut count = workspaces.len();
    for (_, outcome) in scanned {
        count += count_dirs(&outcome.entries);
    }
    count
}

/// 可移动到的目录:工作区根 + 扫描到的所有子目录;排除自身与自身子孙(文件夹)。
pub fn move_targets(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
    exclude: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs = workspaces.to_vec();
    for (_, outcome) in scanned {
        collect_dirs(&outcome.entries, &mut dirs);
    }
    dirs.sort();
    dirs.dedup();
    dirs.retain(|dir| match exclude {
        Some(excluded) => dir != excluded && !dir.starts_with(excluded),
        None => true,
    });
    dirs
}

fn count_dirs(entries: &[Entry]) -> usize {
    entries
        .iter()
        .filter(|entry| entry.kind == Kind::Directory)
        .map(|entry| 1 + count_dirs(&entry.children))
        .sum()
}

fn collect_dirs(entries: &[Entry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        if entry.kind == Kind::Directory {
            out.push(entry.path.clone());
            collect_dirs(&entry.children, out);
        }
    }
}

/// 新建空文档（`base`、`base 2`… 加 `.md`），返回创建的路径。
pub fn create_document(dir: &Path, base: &str) -> Result<PathBuf, FileError> {
    let path = next_path(dir, base, Some("md"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    Ok(path)
}

/// 新建文件夹（`base`、`base 2`…），返回创建的路径。
pub fn create_folder(dir: &Path, base: &str) -> Result<PathBuf, FileError> {
    let path = next_path(dir, base, None);
    std::fs::create_dir(&path)?;
    Ok(path)
}

/// 创建副本：`主名 {suffix}.ext`、`主名 {suffix} 2.ext`…；只复制磁盘字节，不含译文缓存。
pub fn duplicate(path: &Path, suffix: &str) -> Result<PathBuf, FileError> {
    let Some(parent) = path.parent() else {
        return Err(FileError::Io(std::io::Error::other("path has no parent")));
    };
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let base = format!("{stem} {suffix}");
    let ext = path.extension().and_then(|ext| ext.to_str());
    let target = next_path(parent, &base, ext);
    std::fs::copy(path, &target)?;
    Ok(target)
}

/// 校验并执行重命名。文档保留原扩展名（已带扩展名不重复追加）；仅大小写变化时走
/// 两步 rename（Windows 大小写不敏感，失败自动回滚）；`target == path` 返回原路径（无操作）。
pub fn rename(path: &Path, name: &str) -> Result<PathBuf, FileError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(FileError::EmptyName);
    }
    if !valid_component(name) {
        return Err(FileError::InvalidName);
    }
    let is_document = path.is_file();
    let file_name = if is_document {
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("md");
        // 预填是 stem，但粘贴/手输可能带扩展名——已以 `.{ext}` 结尾时不再追加，
        // 否则 `notes.md` 会变成 `notes.md.md`（审计 16·19）。
        let dotted = format!(".{ext}");
        if name
            .to_ascii_lowercase()
            .ends_with(&dotted.to_ascii_lowercase())
        {
            name.to_owned()
        } else {
            format!("{name}.{ext}")
        }
    } else {
        name.to_owned()
    };
    let Some(parent) = path.parent() else {
        return Err(FileError::Io(std::io::Error::other("path has no parent")));
    };
    let target = parent.join(file_name);
    if target == path {
        return Ok(target);
    }
    let same_ignore_case = target
        .to_string_lossy()
        .eq_ignore_ascii_case(&path.to_string_lossy());
    if target.exists() && !same_ignore_case {
        return Err(FileError::AlreadyExists);
    }
    if same_ignore_case {
        // Windows 不区分大小写:先改到空闲临时名,第二步失败自动回滚到原名。
        let temp = next_path(
            parent,
            &format!(".aimio-rename-{}", std::process::id()),
            None,
        );
        rename_case_only_with(path, &target, &temp, |from, to| std::fs::rename(from, to))?;
    } else {
        std::fs::rename(path, &target)?;
    }
    Ok(target)
}

/// 执行移动:同名不覆盖;跨盘返回 [`FileError::CrossDevice`]（不做「复制 + 删除」的半成品）。
pub fn move_to(path: &Path, target_dir: &Path) -> Result<PathBuf, FileError> {
    let Some(name) = path.file_name() else {
        return Err(FileError::Io(std::io::Error::other(
            "path has no file name",
        )));
    };
    let target = target_dir.join(name);
    if target.exists() {
        return Err(FileError::AlreadyExists);
    }
    match std::fs::rename(path, &target) {
        Ok(()) => Ok(target),
        Err(error) if is_cross_device(&error) => Err(FileError::CrossDevice),
        Err(error) => Err(FileError::Io(error)),
    }
}

/// 删除到系统回收站（可注入删除函数用于测试）。
pub fn delete_with<F>(path: &Path, mut delete_fn: F) -> Result<(), FileError>
where
    F: FnMut(&Path) -> Result<(), String>,
{
    delete_fn(path).map_err(FileError::Delete)
}

/// 删除到系统回收站（`trash`，Windows 上是 `IFileOperation`）——没有版本历史，
/// `fs::remove_file` 不可恢复。
pub fn delete(path: &Path) -> Result<(), FileError> {
    delete_with(path, |path| {
        trash::delete(path).map_err(|error| error.to_string())
    })
}

/// 删除指定文档列表对应的译文缓存文件（两域都删；不读取缓存 JSON）。
pub fn drop_cache_files(docs: &[PathBuf], workspaces: &[PathBuf]) {
    for doc in docs {
        let root = crate::document::cache_dir_for(doc);
        for domain in [
            crate::document::TranslationDomain::Free,
            crate::document::TranslationDomain::Model,
        ] {
            let file = crate::document::translation_cache_path(&root, doc, workspaces, domain);
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// 文件名上限：Windows 组件上限 255 字节，中文 3 字节/字，这里按字符数给一个保守值。
const NAME_MAX_CHARS: usize = 100;

/// 取第一个不存在的名字：`base`、`base 2`、`base 3`…（`ext` 为 `None` 时不加扩展名）。
pub fn next_path(dir: &Path, base: &str, ext: Option<&str>) -> PathBuf {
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
pub fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= NAME_MAX_CHARS
        && !name.ends_with(' ')
        && !name.ends_with('.')
        && !name.chars().any(|ch| {
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
        })
}

/// 仅改大小写重命名（两步 rename）：第二步失败时把临时文件回滚回原路径。
pub fn rename_case_only_with<F>(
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
pub fn markdown_targets(root: &Path) -> Vec<PathBuf> {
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
            } else if kind.is_file() && crate::scan::is_markdown(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// 迁移单个路径或整个目录下所有 Markdown 文档的译文缓存（纯路径映射，不读 JSON；
/// 免费源与大模型两域分别迁移）。
pub fn migrate_caches_in(cache_dir: Option<&Path>, workspaces: &[PathBuf], from: &Path, to: &Path) {
    let move_one = |old_doc: &Path, new_doc: &Path| {
        let old_root = cache_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| crate::document::cache_dir_for(old_doc));
        let new_root = cache_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| crate::document::cache_dir_for(new_doc));
        for domain in [
            crate::document::TranslationDomain::Free,
            crate::document::TranslationDomain::Model,
        ] {
            let old_file =
                crate::document::translation_cache_path(&old_root, old_doc, workspaces, domain);
            let new_file =
                crate::document::translation_cache_path(&new_root, new_doc, workspaces, domain);
            if old_file != new_file && old_file.exists() {
                if let Some(parent) = new_file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::rename(&old_file, &new_file);
            }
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

pub fn is_cross_device(error: &std::io::Error) -> bool {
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
        let old_cache = crate::document::translation_cache_path(
            &cache_dir,
            &old_doc,
            &[],
            crate::document::TranslationDomain::Model,
        );
        // 缓存文件用真实写入路径建（write_atomic 自动建父目录，新布局在
        // translation/<桶>/<域>/ 子目录下）。
        aimio_config::write_atomic(&old_cache, br#"{"version":1,"entries":{}}"#).unwrap();

        std::fs::rename(&old_dir, &new_dir).unwrap();
        migrate_caches_in(Some(&cache_dir), &[], &old_dir, &new_dir);

        let new_doc = new_dir.join("sub").join("note.md");
        let new_cache = crate::document::translation_cache_path(
            &cache_dir,
            &new_doc,
            &[],
            crate::document::TranslationDomain::Model,
        );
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

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aimio-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rename_validates_names_keeps_extension_and_avoids_double_extension() {
        let dir = scratch("rename-rules");
        let doc = dir.join("notes.md");
        std::fs::write(&doc, "hi").unwrap();

        assert!(matches!(rename(&doc, "  "), Err(FileError::EmptyName)));
        assert!(matches!(rename(&doc, "a/b"), Err(FileError::InvalidName)));

        // 输入已带扩展名不重复追加；输入无扩展名保留原扩展名。
        let same = rename(&doc, "notes.md").unwrap();
        assert_eq!(same, doc, "unchanged name is a no-op");
        let renamed = rename(&doc, "Memo").unwrap();
        assert_eq!(renamed.file_name().unwrap(), "Memo.md");
        let kept = rename(&renamed, "Memo.md").unwrap();
        assert_eq!(kept.file_name().unwrap(), "Memo.md");

        // 目标已存在时拒绝，原文件不动。
        let other = dir.join("other.md");
        std::fs::write(&other, "x").unwrap();
        assert!(matches!(
            rename(&kept, "other"),
            Err(FileError::AlreadyExists)
        ));
        assert!(kept.exists());

        // 目录重命名不追加扩展名。
        let folder = dir.join("old");
        std::fs::create_dir(&folder).unwrap();
        let moved = rename(&folder, "new").unwrap();
        assert_eq!(moved.file_name().unwrap(), "new");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_duplicate_and_move_pick_free_names_and_refuse_overwrite() {
        let dir = scratch("file-actions");
        let created = create_document(&dir, "untitled").unwrap();
        assert_eq!(created.file_name().unwrap(), "untitled.md");
        let second = create_document(&dir, "untitled").unwrap();
        assert_eq!(second.file_name().unwrap(), "untitled 2.md");

        let folder = create_folder(&dir, "new folder").unwrap();
        assert!(folder.is_dir());
        let folder2 = create_folder(&dir, "new folder").unwrap();
        assert_eq!(folder2.file_name().unwrap(), "new folder 2");

        std::fs::write(&created, "body").unwrap();
        let copy = duplicate(&created, "copy").unwrap();
        assert_eq!(copy.file_name().unwrap(), "untitled copy.md");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "body");

        let moved = move_to(&copy, &folder).unwrap();
        assert_eq!(moved, folder.join("untitled copy.md"));
        assert!(moved.exists());
        assert!(!copy.exists());

        // 目标目录已有同名文件：拒绝覆盖。
        std::fs::write(folder.join("untitled.md"), "old").unwrap();
        assert!(matches!(
            move_to(&created, &folder),
            Err(FileError::AlreadyExists)
        ));
        assert!(created.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn delete_with_maps_success_and_failure_without_touching_trash() {
        let dir = scratch("delete-with");
        let target = dir.join("a.md");
        std::fs::write(&target, "x").unwrap();
        delete_with(&target, |_| Ok(())).unwrap();
        assert!(
            target.exists(),
            "injected delete keeps the file for the test"
        );
        let err = delete_with(&target, |_| Err("boom".into())).unwrap_err();
        assert!(matches!(err, FileError::Delete(message) if message == "boom"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dir_count_and_move_targets_cover_workspaces_and_subdirectories() {
        let root = PathBuf::from("ws");
        let sub = Entry {
            path: root.join("sub"),
            name: "sub".into(),
            kind: Kind::Directory,
            children: vec![Entry {
                path: root.join("sub").join("deep"),
                name: "deep".into(),
                kind: Kind::Directory,
                children: Vec::new(),
                modified: None,
                created: None,
                unloaded: false,
            }],
            modified: None,
            created: None,
            unloaded: false,
        };
        let scanned = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![sub],
                truncated: false,
            },
        )];
        let roots = std::slice::from_ref(&root);
        assert_eq!(dir_count(roots, &scanned), 3);
        let targets = move_targets(roots, &scanned, None);
        assert_eq!(targets.len(), 3);
        let excluded = move_targets(roots, &scanned, Some(&root.join("sub")));
        assert_eq!(excluded, vec![root]);
    }
}

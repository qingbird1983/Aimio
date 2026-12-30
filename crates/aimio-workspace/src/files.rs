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
    // Windows 文件系统的大小写折叠是全 Unicode（NTFS upcase），与
    // path::component_eq 同口径；`eq_ignore_ascii_case` 会把非 ASCII 纯大小写
    // 改名（café.md → CAFÉ.md）误判为「不同文件已存在」而拒绝（审计 43·10）。
    let same_ignore_case =
        target.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    // 仅当目标与源确为同一文件时才走大小写两步 rename；大小写敏感目录中
    // `a.md` 与 `A.md` 并存时不得绕过冲突检查覆盖另一文件（审计 45 附录）。
    let case_only_same_file =
        same_ignore_case && target.exists() && same_file_identity(path, &target);
    if target.exists() && !case_only_same_file {
        return Err(FileError::AlreadyExists);
    }
    if case_only_same_file {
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

/// 两个路径是否指向同一文件（规范化后相等；大小写敏感目录中不同大小写文件不等）。
fn same_file_identity(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

/// 执行移动:同名不覆盖;跨盘返回 [`FileError::CrossDevice`]（不做「复制 + 删除」的半成品）。
///
/// `exists` 检查与 `rename` 之间存在 TOCTOU 窗口（并发创建同名目标时 rename
/// 在 Windows 上仍会失败报错，不会覆盖；取舍留档，审计 43·32——单用户桌面
/// 场景窗口极小，加锁不值得）。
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

/// Windows 保留设备名（DOS 设备）：带任意扩展名的形态（`con.md`）同样解析为
/// 设备——写入看似成功但内容不可读（审计 43·34）。尾随空格在旧式 DOS 名里
/// 被忽略（`con .md` 同样保留），判定前裁掉。
const RESERVED_DEVICE_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

fn is_reserved_device_name(name: &str) -> bool {
    // `NUL.tar.gz` / `con.tar.gz`：Windows 保留设备名看首个点前的分段（审计 45 附录）；
    // 同时保留末段检查（`name.con` 之类带尾扩展形态）。
    let first = name
        .split_once('.')
        .map_or(name, |(stem, _)| stem)
        .trim_end_matches(' ');
    let last = name
        .rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .trim_end_matches(' ');
    RESERVED_DEVICE_NAMES.contains(&first.to_ascii_lowercase().as_str())
        || RESERVED_DEVICE_NAMES.contains(&last.to_ascii_lowercase().as_str())
}

/// 文件名合法性：非空、不含 Windows 保留字符与控制字符、不以空格 / 点结尾、
/// 不是保留设备名（含带扩展名形态）。
pub fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= NAME_MAX_CHARS
        && !name.ends_with(' ')
        && !name.ends_with('.')
        && !is_reserved_device_name(name)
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
#[path = "files_tests.rs"]
mod tests;

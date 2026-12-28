//! 分层树形目录缓存（Phase-21 修订；零 UI）：每个目录一个节点文件，只存直接子项，
//! 并附带每个直接子目录的轻量摘要（直接项数、按内容格式分类的已开放格式文件数、第一份 `.md` 文档名）。
//! 进入某目录只需读该目录自己的节点（缺失时读当前层 + 直接子目录摘要），不读子目录完整节点/孙层。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_config::ContentFormat;
use serde::{Deserialize, Serialize};

use crate::scan::{Entry, Kind, is_open_format};

const NODE_VERSION: u32 = 5;
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];
const NODE_MAX_ENTRIES: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEntry {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 一个目录节点里的直接子目录（只存名称/时间；项数与首文档摘要按页面可见卡按需读取，
/// 不在进入目录时批量扫描子目录）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeFolder {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 一个目录节点：本层直接子目录与本层直接支持格式文档（不存内容、不预存子目录摘要）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirNode {
    pub version: u32,
    pub workspace: String,
    pub dir: String,
    pub generated_at: u64,
    pub truncated: bool,
    /// 目录自身的 mtime 基线（Unix 秒）：外部增删子项会更新目录 mtime，
    /// 命中校验比对不一致时走 live 重读（审计 35·4，无 watcher 的最小自愈）。
    #[serde(default)]
    pub dir_mtime: Option<u64>,
    /// 目录自身 mtime 的完整精度（Unix 纳秒；审计 36 Nice：秒级截断会漏掉同秒改动）。
    /// 旧节点缺该字段（None）时命中校验判为过时并重读一次，写入新精度。
    #[serde(default)]
    pub dir_mtime_nanos: Option<u64>,
    pub folders: Vec<NodeFolder>,
    pub files: Vec<NodeEntry>,
}

/// 渲染某目录卡片所需的直接文档摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowDoc {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 子文件夹摘要：直接子目录数、直接已开放格式文件数（合计与按格式分类）、第一份 `.md` 文档名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowFolder {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub folder_count: usize,
    /// 直接已开放格式文件数（= `by_format` 之和）。
    pub file_count: usize,
    /// 按 `ContentFormat::index()` 分类的直接文件数（Phase-28：应用层按所选格式求和）。
    pub by_format: [usize; ContentFormat::COUNT],
    /// 名称最小的直接 `.md` 文档（纸源只取 Markdown）。
    pub first_doc: Option<ShallowDoc>,
    /// 摘要是否已按需读取（false = 卡片占位中，只显示名称/空白纸，可见后再后台补）。
    pub summary_loaded: bool,
}

impl ShallowFolder {
    pub fn child_count(&self) -> usize {
        self.folder_count + self.file_count
    }

    /// 按所选内容格式统计的直接文件数（不含子目录）。
    pub fn count_for(&self, formats: &[ContentFormat]) -> usize {
        formats
            .iter()
            .map(|format| self.by_format[format.index()])
            .sum()
    }

    /// 直接 `.md` 文档数（纸叠层数用）。
    pub fn md_count(&self) -> usize {
        self.by_format[ContentFormat::Md.index()]
    }
}

/// 单个子目录的按需摘要（读一层文件名；不递归、不读内容）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummary {
    pub folder_count: usize,
    pub file_count: usize,
    pub by_format: [usize; ContentFormat::COUNT],
    pub first_doc: Option<ShallowDoc>,
}

/// 工作区根视图卡片所需轻摘要：只读工作区根直接层，不进入任何子目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSummary {
    pub dir: PathBuf,
    pub item_count: usize,
    pub docs: Vec<ShallowDoc>,
    /// 按 `ContentFormat::index()` 分类的直接文件数（Phase-28：根视图按所选格式计数）。
    pub by_format: [usize; ContentFormat::COUNT],
    pub truncated: bool,
}

impl RootSummary {
    /// 按所选内容格式统计的直接文件数。
    pub fn count_for(&self, formats: &[ContentFormat]) -> usize {
        formats
            .iter()
            .map(|format| self.by_format[format.index()])
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowFile {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 当前目录的渲染视图：本层直接子项 + 每个直接子目录的轻量摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirListing {
    pub dir: PathBuf,
    pub folders: Vec<ShallowFolder>,
    pub files: Vec<ShallowFile>,
    pub truncated: bool,
}

fn unix_secs(time: Option<SystemTime>) -> Option<u64> {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

fn unix_nanos(time: Option<SystemTime>) -> Option<u64> {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| u64::try_from(d.as_nanos()).ok())
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || IGNORED_DIRS.contains(&name)
}

fn sort_entries(entries: &mut [NodeEntry]) {
    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
}

fn sort_folders(entries: &mut [NodeFolder]) {
    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
}

fn name_before(candidate: &str, current: &str) -> bool {
    candidate
        .to_lowercase()
        .cmp(&current.to_lowercase())
        .then_with(|| candidate.cmp(current))
        .is_lt()
}

fn normalized_text(path: &Path) -> String {
    aimio_translate::normalized_path_text(path)
}

/// 按需读一个子目录的直接项统计：子目录数、按格式分类的已开放格式文件数、名称最小的第一份 `.md` 文档名。
/// 不为每个条目做 `metadata`、不保存完整文件列表，也不进入孙层。
pub fn load_folder_summary(dir: &Path) -> FolderSummary {
    let (folder_count, by_format, first_doc) = read_folder_summary(dir);
    FolderSummary {
        folder_count,
        file_count: by_format.iter().sum(),
        by_format,
        first_doc: first_doc.map(|name| ShallowDoc {
            name,
            modified: None,
            created: None,
        }),
    }
}

fn read_folder_summary(dir: &Path) -> (usize, [usize; ContentFormat::COUNT], Option<String>) {
    let mut folder_count = 0usize;
    let mut by_format = [0usize; ContentFormat::COUNT];
    let mut first_doc: Option<String> = None;
    let Ok(reader) = std::fs::read_dir(dir) else {
        return (0, by_format, None);
    };
    for item in reader.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if !skip_dir(&name) {
                folder_count += 1;
            }
        } else if file_type.is_file()
            && let Some(format) = ContentFormat::of_path(&item.path())
        {
            by_format[format.index()] += 1;
            // 纸源只取 Markdown；shortcut: 子目录首文档按名称序取第一份（不读时间 metadata）。
            if format == ContentFormat::Md
                && first_doc
                    .as_ref()
                    .is_none_or(|current| name_before(&name, current))
            {
                first_doc = Some(name);
            }
        }
    }
    (folder_count, by_format, first_doc)
}

/// 读工作区根直接层作为根视图卡片轻摘要：不进入任何子目录、不算子目录摘要。
pub fn read_root_summary(workspace_root: &Path) -> RootSummary {
    let mut item_count = 0usize;
    let mut docs = Vec::new();
    let mut truncated = false;
    let mut by_format = [0usize; ContentFormat::COUNT];
    let Ok(reader) = std::fs::read_dir(workspace_root) else {
        return RootSummary {
            dir: workspace_root.to_path_buf(),
            item_count: 0,
            docs,
            by_format,
            truncated: false,
        };
    };
    let mut budget = NODE_MAX_ENTRIES;
    for item in reader.flatten() {
        let path = item.path();
        let Some(name) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if skip_dir(&name) {
                continue;
            }
            if budget == 0 {
                truncated = true;
                break;
            }
            budget -= 1;
            item_count += 1;
        } else if file_type.is_file()
            && let Some(format) = ContentFormat::of_path(&path)
        {
            if budget == 0 {
                truncated = true;
                break;
            }
            budget -= 1;
            item_count += 1;
            by_format[format.index()] += 1;
            let modified = unix_secs(metadata.modified().ok());
            let created = unix_secs(metadata.created().ok()).or(modified);
            // 纸源只取 Markdown。
            if format == ContentFormat::Md {
                docs.push(ShallowDoc {
                    name,
                    modified,
                    created,
                });
            }
        }
    }
    RootSummary {
        dir: workspace_root.to_path_buf(),
        item_count,
        docs,
        by_format,
        truncated,
    }
}

/// 直接读本层项生成节点并记录 mtime 基线；`read_dir` 失败返回不可持久化的空节点。
pub fn read_node(workspace_root: &Path, dir: &Path) -> DirNode {
    try_read_node(workspace_root, dir).unwrap_or_else(|| empty_node(workspace_root, dir))
}

/// 读目录节点；`read_dir` 失败返回 `None`（调用方不写节点，留待下次重试）。
fn try_read_node(workspace_root: &Path, dir: &Path) -> Option<DirNode> {
    let modified = std::fs::symlink_metadata(dir)
        .ok()
        .and_then(|meta| meta.modified().ok());
    let dir_mtime = unix_secs(modified);
    let dir_mtime_nanos = unix_nanos(modified);
    let mut folders = Vec::new();
    let mut files = Vec::new();
    let mut truncated = false;
    let mut budget = NODE_MAX_ENTRIES;
    let reader = std::fs::read_dir(dir).ok()?;
    for item in reader.flatten() {
        let path = item.path();
        let Some(name) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        let modified = unix_secs(metadata.modified().ok());
        let created = unix_secs(metadata.created().ok()).or(modified);
        if file_type.is_dir() {
            if skip_dir(&name) {
                continue;
            }
            if budget == 0 {
                truncated = true;
                break;
            }
            budget -= 1;
            folders.push(NodeFolder {
                name,
                modified,
                created,
            });
        } else if file_type.is_file() && is_open_format(&path) {
            if budget == 0 {
                truncated = true;
                break;
            }
            budget -= 1;
            files.push(NodeEntry {
                name,
                modified,
                created,
            });
        }
    }
    sort_folders(&mut folders);
    sort_entries(&mut files);
    Some(DirNode {
        version: NODE_VERSION,
        workspace: workspace_root.display().to_string(),
        dir: dir.display().to_string(),
        generated_at: unix_secs(Some(SystemTime::now())).unwrap_or(0),
        truncated,
        dir_mtime,
        dir_mtime_nanos,
        folders,
        files,
    })
}

/// 读取失败时的空节点：不带 mtime 基线，不会被当成有效缓存命中/写回。
fn empty_node(workspace_root: &Path, dir: &Path) -> DirNode {
    DirNode {
        version: NODE_VERSION,
        workspace: workspace_root.display().to_string(),
        dir: dir.display().to_string(),
        generated_at: unix_secs(Some(SystemTime::now())).unwrap_or(0),
        truncated: false,
        dir_mtime: None,
        dir_mtime_nanos: None,
        folders: Vec::new(),
        files: Vec::new(),
    }
}

mod cache;
pub use cache::*;

/// 把目录渲染视图转成侧栏/过滤用的浅层 `Entry` 列表：文件直接项 + 子目录占位（unloaded）。
pub fn listing_entries(dir: &Path, listing: &DirListing) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::with_capacity(listing.folders.len() + listing.files.len());
    for folder in &listing.folders {
        entries.push(Entry {
            path: dir.join(&folder.name),
            name: folder.name.clone(),
            kind: Kind::Directory,
            children: Vec::new(),
            modified: folder.modified,
            created: folder.created,
            unloaded: true,
        });
    }
    for file in &listing.files {
        entries.push(Entry {
            path: dir.join(&file.name),
            name: file.name.clone(),
            kind: Kind::File,
            children: Vec::new(),
            modified: file.modified,
            created: file.created,
            unloaded: false,
        });
    }
    crate::scan::sort_entries(&mut entries);
    entries
}

/// 删除某工作区的全部目录节点（移除工作区级联清理）。
pub fn remove_workspace_nodes(node_root: &Path, workspace_root: &Path) {
    let dir = node_root.join(aimio_translate::workspace_cache_bucket(workspace_root));
    if dir.is_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// 清理旧版「整工作区单文件快照」遗留（`data/workspaces/ws-*.json` 文件），保留新目录节点。
pub fn cleanup_legacy_workspace_snapshots(node_root: &Path) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(node_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().and_then(|ext| ext.to_str()) == Some("json")
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("ws-"))
        {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "dir_view_tests.rs"]
mod tests;

//! 分层树形目录缓存（Phase-21 修订；零 UI）：每个目录一个节点文件，只存直接子项，
//! 并附带每个直接子目录的轻量摘要（直接项数、支持格式文档数、第一份文档名）。
//! 进入某目录只需读该目录自己的节点（缺失时读当前层 + 直接子目录摘要），不读子目录完整节点/孙层。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::scan::{Entry, Kind, is_markdown};

const NODE_VERSION: u32 = 4;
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

/// 子文件夹摘要：直接子目录数、直接支持格式文档数、第一份文档名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowFolder {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub folder_count: usize,
    pub file_count: usize,
    pub first_doc: Option<ShallowDoc>,
    /// 摘要是否已按需读取（false = 卡片占位中，只显示名称/空白纸，可见后再后台补）。
    pub summary_loaded: bool,
}

impl ShallowFolder {
    pub fn child_count(&self) -> usize {
        self.folder_count + self.file_count
    }
}

/// 单个子目录的按需摘要（读一层文件名；不递归、不读内容）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummary {
    pub folder_count: usize,
    pub file_count: usize,
    pub first_doc: Option<ShallowDoc>,
}

/// 工作区根视图卡片所需轻摘要：只读工作区根直接层，不进入任何子目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSummary {
    pub dir: PathBuf,
    pub item_count: usize,
    pub docs: Vec<ShallowDoc>,
    pub truncated: bool,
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

/// 按需读一个子目录的直接项统计：子目录数、支持格式文档数、名称最小的第一份文档名。
/// 不为每个条目做 `metadata`、不保存完整文件列表，也不进入孙层。
pub fn load_folder_summary(dir: &Path) -> FolderSummary {
    let (folder_count, file_count, first_doc) = read_folder_summary(dir);
    FolderSummary {
        folder_count,
        file_count,
        first_doc: first_doc.map(|name| ShallowDoc {
            name,
            modified: None,
            created: None,
        }),
    }
}

fn read_folder_summary(dir: &Path) -> (usize, usize, Option<String>) {
    let mut folder_count = 0usize;
    let mut file_count = 0usize;
    let mut first_doc: Option<String> = None;
    let Ok(reader) = std::fs::read_dir(dir) else {
        return (0, 0, None);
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
        } else if file_type.is_file() && is_markdown(&item.path()) {
            file_count += 1;
            // shortcut: 子目录首文档按名称序取第一份（不读时间 metadata）；非标题排序下前纸可能不是严格排序第一，后台补全时再精化。
            if first_doc
                .as_ref()
                .is_none_or(|current| name_before(&name, current))
            {
                first_doc = Some(name);
            }
        }
    }
    (folder_count, file_count, first_doc)
}

/// 读工作区根直接层作为根视图卡片轻摘要：不进入任何子目录、不算子目录摘要。
pub fn read_root_summary(workspace_root: &Path) -> RootSummary {
    let mut item_count = 0usize;
    let mut docs = Vec::new();
    let mut truncated = false;
    let Ok(reader) = std::fs::read_dir(workspace_root) else {
        return RootSummary {
            dir: workspace_root.to_path_buf(),
            item_count: 0,
            docs,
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
        } else if file_type.is_file() && is_markdown(&path) {
            if budget == 0 {
                truncated = true;
                break;
            }
            budget -= 1;
            item_count += 1;
            let modified = unix_secs(metadata.modified().ok());
            let created = unix_secs(metadata.created().ok()).or(modified);
            docs.push(ShallowDoc {
                name,
                modified,
                created,
            });
        }
    }
    RootSummary {
        dir: workspace_root.to_path_buf(),
        item_count,
        docs,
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
        } else if file_type.is_file() && is_markdown(&path) {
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

/// 节点文件路径：`<node_root>/<ws-hash>/<dir-hash>.json`。
pub fn node_path(node_root: &Path, workspace_root: &Path, dir: &Path) -> PathBuf {
    node_root
        .join(aimio_translate::workspace_cache_bucket(workspace_root))
        .join(format!(
            "{}.json",
            aimio_translate::directory_cache_bucket(dir)
        ))
}

/// 以纳秒精度比对目录 mtime（审计 36 Nice）；无基线（旧节点/失败节点）或读不到当前状态视为过时。
fn node_matches_dir_mtime(node: &DirNode, dir: &Path) -> bool {
    let Some(recorded) = node.dir_mtime_nanos else {
        return false;
    };
    let current = std::fs::symlink_metadata(dir)
        .ok()
        .and_then(|meta| meta.modified().ok());
    unix_nanos(current) == Some(recorded)
}

/// 读节点文件命中，或 live 读当前层；返回 `(节点, 是否需要持久化)`。
///
/// 命中除 version/工作区/路径校验外还比对目录自身 mtime（审计 35·4）：外部编辑器
/// 在已浏览目录增删文件后，节点不再永远 stale；删除/重建同名目录也会因 mtime 变化
/// 走 live 重读，不再命中"幽灵"内容（审计 35·3 的自愈兜底）。
fn read_node_or_live(
    node_root: Option<&Path>,
    workspace_root: &Path,
    dir: &Path,
) -> (DirNode, bool) {
    let path = node_root.map(|root| node_path(root, workspace_root, dir));
    if let Some(path) = &path
        && let Ok(bytes) = std::fs::read(path)
        && let Ok(node) = serde_json::from_slice::<DirNode>(&bytes)
        && node.version == NODE_VERSION
        && normalized_text(Path::new(&node.workspace)) == normalized_text(workspace_root)
        && normalized_text(Path::new(&node.dir)) == normalized_text(dir)
        && node_matches_dir_mtime(&node, dir)
    {
        return (node, false);
    }
    // 读目录失败：不写节点文件（下次仍重试），也不返回带有效 mtime 的可命中空节点。
    try_read_node(workspace_root, dir)
        .map(|node| (node, true))
        .unwrap_or_else(|| (empty_node(workspace_root, dir), false))
}

fn listing_from_node(dir: &Path, node: DirNode) -> DirListing {
    let folders = node
        .folders
        .into_iter()
        .map(|folder| ShallowFolder {
            name: folder.name,
            modified: folder.modified,
            created: folder.created,
            folder_count: 0,
            file_count: 0,
            first_doc: None,
            summary_loaded: false,
        })
        .collect();
    let files = node
        .files
        .into_iter()
        .map(|file| ShallowFile {
            name: file.name,
            modified: file.modified,
            created: file.created,
        })
        .collect();
    DirListing {
        dir: dir.to_path_buf(),
        folders,
        files,
        truncated: node.truncated,
    }
}

fn load_or_read_node(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) -> DirNode {
    let (node, missing) = read_node_or_live(node_root, workspace_root, dir);
    if missing
        && let Some(root) = node_root
        && let Ok(bytes) = serde_json::to_vec(&node)
    {
        let _ = aimio_config::write_atomic(&node_path(root, workspace_root, dir), &bytes);
    }
    node
}

/// 读一个目录的渲染视图（本层节点；只读该目录自己的节点文件，缺失时 live 读本层 + 直接子目录摘要）。
pub fn load_dir_listing(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) -> DirListing {
    listing_from_node(dir, load_or_read_node(node_root, workspace_root, dir))
}

/// 不写盘的目录视图读取（UI 动作帧用）：节点命中直接返回；缺失时 live 读本层 + 子摘要，
/// 并返回待持久化节点，由调用方放到后台线程写盘（规范 12：动作帧不写盘）。
pub fn load_dir_listing_deferred(
    node_root: Option<&Path>,
    workspace_root: &Path,
    dir: &Path,
) -> (DirListing, Option<DirNode>) {
    let (node, missing) = read_node_or_live(node_root, workspace_root, dir);
    let pending = (missing && node_root.is_some()).then(|| node.clone());
    (listing_from_node(dir, node), pending)
}

/// 后台持久化一个目录节点（原子写；失败忽略）。
pub fn persist_dir_node(node_root: &Path, workspace_root: &Path, dir: &Path, node: &DirNode) {
    if let Ok(bytes) = serde_json::to_vec(node) {
        let _ = aimio_config::write_atomic(&node_path(node_root, workspace_root, dir), &bytes);
    }
}

/// 从文件系统重读一个目录的直接项并写入其节点文件，返回写入的节点。
/// 读取失败时返回空节点但不落盘（不覆盖既有节点）。
pub fn write_dir_node(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) -> DirNode {
    let Some(node) = try_read_node(workspace_root, dir) else {
        return empty_node(workspace_root, dir);
    };
    if let Some(root) = node_root
        && let Ok(bytes) = serde_json::to_vec(&node)
    {
        let _ = aimio_config::write_atomic(&node_path(root, workspace_root, dir), &bytes);
    }
    node
}

/// 只读已落盘的节点文件（不 live 兜底）；缺失 / 损坏返回 `None`。
pub fn read_saved_node(node_root: &Path, workspace_root: &Path, dir: &Path) -> Option<DirNode> {
    let bytes = std::fs::read(node_path(node_root, workspace_root, dir)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// 删除单个目录的节点文件（应用内删除 / 移动目录后调用）。
pub fn remove_dir_node(node_root: &Path, workspace_root: &Path, dir: &Path) {
    let _ = std::fs::remove_file(node_path(node_root, workspace_root, dir));
}

/// 应用内文件操作后重写目录节点，并剪除已从本层消失的子目录节点文件（一层；审计 35·3）。
///
/// 只重写父目录节点、不删被移除目录自己的节点文件时，删除 → 重建同名目录会命中
/// 三项校验全过的"幽灵"内容且永不修正。
pub fn write_dir_node_pruning_gone_children(
    node_root: Option<&Path>,
    workspace_root: &Path,
    dir: &Path,
) {
    let Some(root) = node_root else {
        return;
    };
    let old = read_saved_node(root, workspace_root, dir);
    let node = write_dir_node(Some(root), workspace_root, dir);
    let Some(old) = old else {
        return;
    };
    let alive: std::collections::HashSet<String> = node
        .folders
        .iter()
        .map(|folder| normalized_text(Path::new(&folder.name)))
        .collect();
    for folder in old.folders {
        if !alive.contains(&normalized_text(Path::new(&folder.name))) {
            remove_dir_node(root, workspace_root, &dir.join(&folder.name));
        }
    }
}

/// 重新从磁盘列一个目录并重写其节点文件，再返回视图（文件操作后刷新用）。
pub fn refresh_dir_listing(
    node_root: Option<&Path>,
    workspace_root: &Path,
    dir: &Path,
) -> DirListing {
    write_dir_node(node_root, workspace_root, dir);
    load_dir_listing(node_root, workspace_root, dir)
}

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

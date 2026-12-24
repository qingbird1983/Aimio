//! 分层树形目录缓存（Phase-21 修订；零 UI）：每个目录一个节点文件，只存直接子项，
//! 并附带每个直接子目录的轻量摘要（直接项数、支持格式文档数、第一份文档名）。
//! 进入某目录只需读该目录自己的节点（缺失时读当前层 + 直接子目录摘要），不读子目录完整节点/孙层。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::scan::{Entry, Kind, is_markdown};

const NODE_VERSION: u32 = 2;
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];
const NODE_MAX_ENTRIES: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEntry {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 一个直接子目录的渲染摘要（不保存子目录的完整直接项列表；缩略显示只需这些）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeFolder {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    /// 该子目录直接子目录数（忽略隐藏/node_modules/target）。
    pub folder_count: usize,
    /// 该子目录直接支持格式文档数。
    pub file_count: usize,
    /// 该子目录第一份支持格式文档名（名称顺序最小；用于前纸/缩略图任务）。
    pub first_doc: Option<String>,
}

/// 一个目录节点：本层直接子目录（带摘要）与本层直接支持格式文档（不存内容）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirNode {
    pub version: u32,
    pub workspace: String,
    pub dir: String,
    pub generated_at: u64,
    pub truncated: bool,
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
}

impl ShallowFolder {
    pub fn child_count(&self) -> usize {
        self.folder_count + self.file_count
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
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if cfg!(windows) {
        text.to_ascii_lowercase()
    } else {
        text.to_owned()
    }
}

/// 只读一个子目录的直接项统计：子目录数、支持格式文档数、名称最小的第一份文档名。
/// 不为每个条目做 `metadata`、不保存完整文件列表，也不进入孙层。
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

/// 直接读文件系统生成一个目录节点：本层直接项 + 直接子目录的轻量摘要（不递归、不 metadata 子目录成员）。
pub fn read_node(workspace_root: &Path, dir: &Path) -> DirNode {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    let mut truncated = false;
    let mut budget = NODE_MAX_ENTRIES;
    let Ok(reader) = std::fs::read_dir(dir) else {
        return empty_node(workspace_root, dir, false);
    };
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
            let (folder_count, file_count, first_doc) = read_folder_summary(&path);
            folders.push(NodeFolder {
                name,
                modified,
                created,
                folder_count,
                file_count,
                first_doc,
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
    DirNode {
        version: NODE_VERSION,
        workspace: workspace_root.display().to_string(),
        dir: dir.display().to_string(),
        generated_at: unix_secs(Some(SystemTime::now())).unwrap_or(0),
        truncated,
        folders,
        files,
    }
}

fn empty_node(workspace_root: &Path, dir: &Path, truncated: bool) -> DirNode {
    DirNode {
        version: NODE_VERSION,
        workspace: workspace_root.display().to_string(),
        dir: dir.display().to_string(),
        generated_at: unix_secs(Some(SystemTime::now())).unwrap_or(0),
        truncated,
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

/// 读节点文件命中，或 live 读当前层；返回 `(节点, 是否需要持久化)`。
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
    {
        return (node, false);
    }
    (read_node(workspace_root, dir), true)
}

fn listing_from_node(dir: &Path, node: DirNode) -> DirListing {
    let folders = node
        .folders
        .into_iter()
        .map(|folder| ShallowFolder {
            name: folder.name,
            modified: folder.modified,
            created: folder.created,
            folder_count: folder.folder_count,
            file_count: folder.file_count,
            first_doc: folder.first_doc.map(|name| ShallowDoc {
                name,
                modified: None,
                created: None,
            }),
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

/// 从文件系统重读一个目录的直接项与子目录摘要，并写入其节点文件。
pub fn write_dir_node(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) {
    let node = read_node(workspace_root, dir);
    if let Some(root) = node_root
        && let Ok(bytes) = serde_json::to_vec(&node)
    {
        let _ = aimio_config::write_atomic(&node_path(root, workspace_root, dir), &bytes);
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
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "aimio-dirview-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn summary_has_direct_counts_and_first_doc_without_reading_grandchildren() {
        let base = scratch("summary");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("sub/deep")).unwrap();
        std::fs::write(root.join("a.md"), "# a").unwrap();
        std::fs::write(root.join("sub/one.md"), "# one").unwrap();
        std::fs::write(root.join("sub/two.md"), "# two").unwrap();
        std::fs::write(root.join("sub/note.txt"), "ignored").unwrap();
        std::fs::write(root.join("sub/deep/three.md"), "# three").unwrap();
        let nodes = base.join("data/workspaces");

        let listing = load_dir_listing(Some(&nodes), &root, &root);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.folders.len(), 1);
        let sub = &listing.folders[0];
        assert_eq!(sub.name, "sub");
        assert_eq!(sub.folder_count, 1, "sub has deep dir");
        assert_eq!(sub.file_count, 2, "sub has one.md + two.md");
        assert_eq!(sub.child_count(), 3);
        assert_eq!(
            sub.first_doc.as_ref().map(|doc| doc.name.as_str()),
            Some("one.md")
        );

        // 只写入当前目录节点一个文件；子目录/孙目录节点按需生成，不读孙层。
        assert!(node_path(&nodes, &root, &root).exists());
        assert!(!node_path(&nodes, &root, &root.join("sub")).exists());
        assert!(!node_path(&nodes, &root, &root.join("sub/deep")).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn persisted_node_round_trips_and_corrupt_node_falls_back_to_live_read() {
        let base = scratch("roundtrip");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("note.md"), "# n").unwrap();
        std::fs::write(root.join("docs/guide.md"), "# g").unwrap();
        let nodes = base.join("wsnodes");

        let first = load_dir_listing(Some(&nodes), &root, &root);
        let second = load_dir_listing(Some(&nodes), &root, &root);
        assert_eq!(first, second, "persisted node matches live read");

        let path = node_path(&nodes, &root, &root);
        std::fs::write(&path, "{bad").unwrap();
        let listing = load_dir_listing(Some(&nodes), &root, &root);
        assert_eq!(
            listing.folders[0]
                .first_doc
                .as_ref()
                .map(|doc| doc.name.as_str()),
            Some("guide.md"),
            "corrupt node re-read live"
        );
        assert!(path.exists(), "live read rewrites valid node");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn deferred_read_does_not_write_on_the_calling_frame_and_persists_separately() {
        let base = scratch("deferred");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("note.md"), "# n").unwrap();
        std::fs::write(root.join("docs/guide.md"), "# g").unwrap();
        let nodes = base.join("nodes");

        let (listing, pending) = load_dir_listing_deferred(Some(&nodes), &root, &root);
        assert!(
            !node_path(&nodes, &root, &root).exists(),
            "UI 动作帧读目录不写盘"
        );
        let node = pending.expect("missing node is returned for background persistence");
        persist_dir_node(&nodes, &root, &root, &node);
        assert!(node_path(&nodes, &root, &root).exists());

        let (again, pending_again) = load_dir_listing_deferred(Some(&nodes), &root, &root);
        assert_eq!(listing, again);
        assert!(pending_again.is_none(), "persisted node needs no re-write");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_workspace_nodes_drops_its_tree_and_legacy_snapshot_files() {
        let base = scratch("remove");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("a/x.md"), "# x").unwrap();
        let nodes = base.join("nodes");
        load_dir_listing(Some(&nodes), &root, &root);
        assert!(node_path(&nodes, &root, &root).exists());

        std::fs::write(nodes.join("ws-legacy.json"), "{}").unwrap();
        cleanup_legacy_workspace_snapshots(&nodes).expect("cleanup");
        assert!(!nodes.join("ws-legacy.json").exists());
        assert!(node_path(&nodes, &root, &root).exists());

        remove_workspace_nodes(&nodes, &root);
        assert!(!node_path(&nodes, &root, &root).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn deep_tree_reads_only_entered_layer() {
        let base = scratch("deep");
        let root = base.join("ws");
        let mut dir = root.clone();
        std::fs::create_dir_all(&dir).unwrap();
        for level in 0..40 {
            let next = dir.join(format!("d{level}"));
            std::fs::create_dir(&next).unwrap();
            dir = next;
        }
        let nodes = base.join("data/workspaces");

        let _ = load_dir_listing(Some(&nodes), &root, &root);
        assert!(node_path(&nodes, &root, &root).exists());
        assert!(!node_path(&nodes, &root, &root.join("d0")).exists());

        let mut current = root.clone();
        for level in 0..3 {
            let child = current.join(format!("d{level}"));
            let listing = load_dir_listing(Some(&nodes), &root, &child);
            assert_eq!(listing.dir, child);
            assert_eq!(listing.folders.len(), 1);
            assert!(node_path(&nodes, &root, &child).exists());
            let next = child.join(format!("d{}", level + 1));
            assert!(
                !node_path(&nodes, &root, &next).exists(),
                "third layer under {child:?} must stay unread regardless of depth"
            );
            current = child;
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

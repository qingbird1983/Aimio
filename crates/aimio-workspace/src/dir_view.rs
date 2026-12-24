//! 分层树形目录缓存（Phase-21 修订；零 UI）：每目录一个节点文件，只存直接子项；
//! 进入某目录时只读「该目录节点 + 直接子目录节点」两层，第 3 层不读（显示不到）。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::scan::{Entry, Kind, is_markdown};

const NODE_VERSION: u32 = 1;
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];
const NODE_MAX_ENTRIES: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEntry {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 一个目录节点：只存直接子目录名与直接支持格式文档名/时间（不存任何更深层）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirNode {
    pub version: u32,
    pub workspace: String,
    pub dir: String,
    pub generated_at: u64,
    pub truncated: bool,
    pub folders: Vec<NodeEntry>,
    pub files: Vec<NodeEntry>,
}

/// 渲染某目录卡片所需的直接文档摘要（来自子目录节点，只读一层）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowDoc {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

/// 子文件夹摘要：节点层 2 读到的它自己的直接项（数量 + 直接文档列表）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShallowFolder {
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    /// 该子目录直接子目录数量。
    pub folder_count: usize,
    /// 该子目录直接支持格式文档数量。
    pub file_count: usize,
    /// 该子目录直接支持格式文档（用于纸叠层数 0/1/2/3+ 与前纸选择）。
    pub docs: Vec<ShallowDoc>,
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

/// 当前目录的渲染视图：本目录直接项 + 直接子目录摘要（只读两层）。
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

fn node_name(name: &str) -> std::ffi::OsString {
    std::ffi::OsString::from(name)
}

fn sort_entries(entries: &mut [NodeEntry]) {
    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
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

/// 直接读文件系统生成一个目录节点（只 read_dir 本目录，不进入子目录）。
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
            folders.push(NodeEntry {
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
    sort_entries(&mut folders);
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

/// 节点文件路径：`<node_root>/<ws-hash>/<dir-hash>.json`（分层树：工作区目录下按目录节点分文件）。
pub fn node_path(node_root: &Path, workspace_root: &Path, dir: &Path) -> PathBuf {
    node_root
        .join(aimio_translate::workspace_cache_bucket(workspace_root))
        .join(format!(
            "{}.json",
            aimio_translate::directory_cache_bucket(dir)
        ))
}

fn load_or_read_node(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) -> DirNode {
    let path = node_root.map(|root| node_path(root, workspace_root, dir));
    if let Some(path) = &path
        && let Ok(bytes) = std::fs::read(path)
        && let Ok(node) = serde_json::from_slice::<DirNode>(&bytes)
        && node.version == NODE_VERSION
        && normalized_text(Path::new(&node.workspace)) == normalized_text(workspace_root)
        && normalized_text(Path::new(&node.dir)) == normalized_text(dir)
    {
        return node;
    }
    let node = read_node(workspace_root, dir);
    if let Some(path) = &path
        && let Ok(bytes) = serde_json::to_vec(&node)
    {
        let _ = aimio_config::write_atomic(path, &bytes);
    }
    node
}

/// 读一个目录的两层渲染视图：本目录节点 + 每个直接子目录节点（不再读第 3 层）。
/// `node_root` 为 `data/workspaces`（None 时不落盘，仅内存/live 读取）。
pub fn load_dir_listing(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) -> DirListing {
    let node = load_or_read_node(node_root, workspace_root, dir);
    let mut truncated = node.truncated;
    let folders: Vec<ShallowFolder> = node
        .folders
        .iter()
        .map(|folder| {
            let child = load_or_read_node(node_root, workspace_root, &dir.join(&folder.name));
            truncated |= child.truncated;
            let folder_count = child.folders.len();
            let file_count = child.files.len();
            ShallowFolder {
                name: folder.name.clone(),
                modified: folder.modified,
                created: folder.created,
                folder_count,
                file_count,
                docs: child
                    .files
                    .into_iter()
                    .map(|file| ShallowDoc {
                        name: file.name,
                        modified: file.modified,
                        created: file.created,
                    })
                    .collect(),
            }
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
        truncated,
    }
}

/// 从文件系统重读一个目录的直接项并写入其节点文件（不读子目录节点）。
pub fn write_dir_node(node_root: Option<&Path>, workspace_root: &Path, dir: &Path) {
    let node = read_node(workspace_root, dir);
    if let Some(root) = node_root
        && let Ok(bytes) = serde_json::to_vec(&node)
    {
        let _ = aimio_config::write_atomic(&node_path(root, workspace_root, dir), &bytes);
    }
}

/// 重新从磁盘列一个目录（更新其节点文件），再读取两层渲染视图（文件操作后刷新用）。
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
            path: dir.join(node_name(&folder.name)),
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
            path: dir.join(node_name(&file.name)),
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
    fn listing_reads_only_two_layers_and_never_opens_grandchildren() {
        let base = scratch("two-layer");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("sub/deep")).unwrap();
        std::fs::write(root.join("a.md"), "# a").unwrap();
        std::fs::write(root.join("sub/one.md"), "# one").unwrap();
        std::fs::write(root.join("sub/deep/two.md"), "# two").unwrap();
        let nodes = base.join("data/workspaces");

        let listing = load_dir_listing(Some(&nodes), &root, &root);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.folders.len(), 1);
        let sub = &listing.folders[0];
        assert_eq!(sub.name, "sub");
        assert_eq!(sub.folder_count, 1, "sub has deep dir");
        assert_eq!(sub.file_count, 1, "sub has one.md");
        assert_eq!(sub.child_count(), 2);
        assert_eq!(sub.docs.len(), 1, "only sub's direct doc read");
        assert_eq!(sub.docs[0].name, "one.md");

        // 只写入了根与直接子目录的节点；第 3 层 deep 节点没有被读取/生成。
        assert!(node_path(&nodes, &root, &root).exists());
        assert!(node_path(&nodes, &root, &root.join("sub")).exists());
        assert!(
            !node_path(&nodes, &root, &root.join("sub/deep")).exists(),
            "third layer must not be read until entered"
        );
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

        let path = node_path(&nodes, &root, &root.join("docs"));
        std::fs::write(&path, "{bad").unwrap();
        let listing = load_dir_listing(Some(&nodes), &root, &root);
        assert_eq!(
            listing.folders[0].docs.len(),
            1,
            "corrupt node re-read live"
        );
        assert!(path.exists(), "live read rewrites valid node");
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
        assert!(node_path(&nodes, &root, &root.join("a")).exists());

        std::fs::write(nodes.join("ws-legacy.json"), "{}").unwrap();
        cleanup_legacy_workspace_snapshots(&nodes).expect("cleanup");
        assert!(!nodes.join("ws-legacy.json").exists());
        assert!(node_path(&nodes, &root, &root.join("a")).exists());

        remove_workspace_nodes(&nodes, &root);
        assert!(!node_path(&nodes, &root, &root).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn deep_tree_only_reads_current_layer_and_its_direct_children_on_each_entry() {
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
        assert!(node_path(&nodes, &root, &root.join("d0")).exists());
        assert!(!node_path(&nodes, &root, &root.join("d0/d1")).exists());

        let mut current = root.clone();
        for level in 0..3 {
            let child = current.join(format!("d{level}"));
            let listing = load_dir_listing(Some(&nodes), &root, &child);
            assert_eq!(listing.dir, child);
            assert_eq!(listing.folders.len(), 1);
            let next = child.join(format!("d{}", level + 1));
            assert!(node_path(&nodes, &root, &next).exists());
            let deeper = next.join(format!("d{}", level + 2));
            assert!(
                !node_path(&nodes, &root, &deeper).exists(),
                "third layer under {child:?} must stay unread regardless of depth"
            );
            current = child;
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

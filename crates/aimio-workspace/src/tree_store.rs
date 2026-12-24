//! 目录树快照持久化与内存树增量更新（Phase-21；零 UI）。
//!
//! - 每个工作区一份 `data/workspaces/ws-<根路径哈希>.json`，只存名称层级 + 类型 +
//!   修改/创建时间 + 截断标记与格式版本，不存完整路径串与文档内容。
//! - 快照可重建：缺失/损坏/根不匹配时返回 `None`，由调用方重扫覆盖。
//! - 应用内文件操作（新建/重命名/移动/删除/首次保存）走增量更新，不再全工作区重扫。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::scan::{Entry, Kind, ScanOutcome, sort};

const SNAPSHOT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SnapshotFile {
    version: u32,
    root: String,
    truncated: bool,
    generated_at: u64,
    entries: Vec<SnapshotEntry>,
}

#[derive(Serialize, Deserialize)]
struct SnapshotEntry {
    name: String,
    kind: KindWire,
    modified: Option<u64>,
    created: Option<u64>,
    #[serde(default)]
    children: Vec<SnapshotEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum KindWire {
    Directory,
    File,
}

impl SnapshotEntry {
    fn from_entry(entry: &Entry) -> Self {
        Self {
            name: entry.name.clone(),
            kind: match entry.kind {
                Kind::Directory => KindWire::Directory,
                Kind::File => KindWire::File,
            },
            modified: entry.modified,
            created: entry.created,
            children: entry.children.iter().map(Self::from_entry).collect(),
        }
    }

    fn into_entry(self, parent: &Path) -> Entry {
        let path = parent.join(&self.name);
        let kind = match self.kind {
            KindWire::Directory => Kind::Directory,
            KindWire::File => Kind::File,
        };
        let children = if matches!(kind, Kind::Directory) {
            self.children
                .into_iter()
                .map(|child| child.into_entry(&path))
                .collect()
        } else {
            Vec::new()
        };
        Entry {
            path,
            name: self.name,
            kind,
            children,
            modified: self.modified,
            created: self.created,
        }
    }
}

/// 工作区快照文件路径：`<snapshot_dir>/ws-<hash>.json`。
pub fn tree_snapshot_path(snapshot_dir: &Path, root: &Path) -> PathBuf {
    snapshot_dir.join(format!(
        "{}.json",
        aimio_translate::workspace_cache_bucket(root)
    ))
}

fn normalized_root(root: &Path) -> String {
    let text = root.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if cfg!(windows) {
        text.to_ascii_lowercase()
    } else {
        text.to_owned()
    }
}

fn unix_secs(time: Option<SystemTime>) -> Option<u64> {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// 原子写入某工作区的目录树快照（父目录自动创建）。
pub fn save_tree_snapshot(
    snapshot_dir: &Path,
    root: &Path,
    outcome: &ScanOutcome,
) -> std::io::Result<()> {
    let file = SnapshotFile {
        version: SNAPSHOT_VERSION,
        root: root.display().to_string(),
        truncated: outcome.truncated,
        generated_at: unix_secs(Some(SystemTime::now())).unwrap_or(0),
        entries: outcome
            .entries
            .iter()
            .map(SnapshotEntry::from_entry)
            .collect(),
    };
    let bytes =
        serde_json::to_vec(&file).map_err(|error| std::io::Error::other(error.to_string()))?;
    aimio_config::write_atomic(&tree_snapshot_path(snapshot_dir, root), &bytes)
}

/// 读取某工作区的目录树快照；缺失/损坏/版本或根不匹配返回 `None`（调用方可重扫）。
pub fn load_tree_snapshot(snapshot_dir: &Path, root: &Path) -> Option<ScanOutcome> {
    let bytes = std::fs::read(tree_snapshot_path(snapshot_dir, root)).ok()?;
    let file: SnapshotFile = serde_json::from_slice(&bytes).ok()?;
    if file.version != SNAPSHOT_VERSION
        || normalized_root(Path::new(&file.root)) != normalized_root(root)
    {
        return None;
    }
    let entries = file
        .entries
        .into_iter()
        .map(|entry| entry.into_entry(root))
        .collect();
    Some(ScanOutcome {
        entries,
        truncated: file.truncated,
    })
}

/// 删除某工作区的目录树快照（不存在视为成功）。
pub fn remove_tree_snapshot(snapshot_dir: &Path, root: &Path) {
    let _ = std::fs::remove_file(tree_snapshot_path(snapshot_dir, root));
}

fn relative_components(path: &Path, root: &Path) -> Option<Vec<String>> {
    let relative = crate::path::strip_path_prefix(path, root)?;
    let components: Vec<String> = relative
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => part.to_str().map(str::to_owned),
            _ => None,
        })
        .collect();
    (!components.is_empty()).then_some(components)
}

fn find_children_mut<'a>(
    entries: &'a mut Vec<Entry>,
    directories: &[String],
) -> Option<&'a mut Vec<Entry>> {
    let mut current = entries;
    for name in directories {
        let entry = current
            .iter_mut()
            .find(|entry| entry.name == *name && matches!(entry.kind, Kind::Directory))?;
        current = &mut entry.children;
    }
    Some(current)
}

fn remove_from(entries: &mut Vec<Entry>, directories: &[String], leaf: &str) -> Option<Entry> {
    let children = find_children_mut(entries, directories)?;
    let index = children.iter().position(|entry| entry.name == leaf)?;
    Some(children.remove(index))
}

fn entry_from_fs(path: &Path, kind: Kind) -> Option<Entry> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)?;
    let modified = unix_secs(metadata.modified().ok());
    let created = unix_secs(metadata.created().ok()).or(modified);
    Some(Entry {
        path: path.to_path_buf(),
        name,
        kind,
        children: Vec::new(),
        modified,
        created,
    })
}

fn rebase_entry(entry: &mut Entry, new_path: PathBuf) {
    entry.path = new_path;
    if matches!(entry.kind, Kind::Directory) {
        for child in &mut entry.children {
            let child_path = PathBuf::from(&entry.path).join(&child.name);
            rebase_entry(child, child_path);
        }
    }
}

/// 在内存扫描树里插入一个条目（新建目录 / 首次保存 / 复制 / 移动目标）。
/// 父目录不存在或路径不在工作区根下时返回 `false`，由调用方决定是否回退全量重扫。
pub fn insert_tree_entry(outcome: &mut ScanOutcome, root: &Path, path: &Path, kind: Kind) -> bool {
    let Some(components) = relative_components(path, root) else {
        return false;
    };
    let Some((leaf, parents)) = components.split_last() else {
        return false;
    };
    let Some(children) = find_children_mut(&mut outcome.entries, parents) else {
        return false;
    };
    if children.iter().any(|entry| entry.name == *leaf) {
        return true;
    }
    let Some(entry) = entry_from_fs(path, kind) else {
        return false;
    };
    children.push(entry);
    sort(children);
    true
}

/// 从内存扫描树移除一个文件或整个目录子树（删除到回收站 / 移动源）。
pub fn remove_tree_entry(outcome: &mut ScanOutcome, root: &Path, path: &Path) -> bool {
    let Some(components) = relative_components(path, root) else {
        return false;
    };
    let Some((leaf, parents)) = components.split_last() else {
        return false;
    };
    remove_from(&mut outcome.entries, parents, leaf).is_some()
}

/// 在内存扫描树里改名 / 移动条目（保留目录子树与整条路径重写）。
pub fn move_tree_entry(outcome: &mut ScanOutcome, root: &Path, from: &Path, to: &Path) -> bool {
    let Some(components) = relative_components(from, root) else {
        return false;
    };
    let Some((leaf, parents)) = components.split_last() else {
        return false;
    };
    let Some(mut entry) = remove_from(&mut outcome.entries, parents, leaf) else {
        return false;
    };
    let Some(target) = relative_components(to, root) else {
        return false;
    };
    let Some((new_leaf, new_parents)) = target.split_last() else {
        return false;
    };
    let Some(children) = find_children_mut(&mut outcome.entries, new_parents) else {
        // 目标父目录不在树里：把原条目放回，避免静默丢节点。
        if let Some(original) = find_children_mut(&mut outcome.entries, parents) {
            original.push(entry);
            sort(original);
        }
        return false;
    };
    rebase_entry(&mut entry, to.to_path_buf());
    entry.name = new_leaf.clone();
    if let Some(existing) = children.iter_mut().find(|item| item.name == entry.name) {
        *existing = entry;
    } else {
        children.push(entry);
    }
    sort(children);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("aimio-tree-{tag}-{}-{nanos}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn snapshot_round_trips_names_and_flags_without_absolute_paths() {
        let base = temp_dir("roundtrip");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.md"), "# a").unwrap();
        std::fs::write(root.join("sub/b.md"), "# b").unwrap();
        let outcome = crate::scan::scan(&root);
        let snapshots = base.join("data/workspaces");
        save_tree_snapshot(&snapshots, &root, &outcome).expect("save");

        let loaded = load_tree_snapshot(&snapshots, &root).expect("load");
        assert_eq!(loaded, outcome);
        let text = std::fs::read_to_string(tree_snapshot_path(&snapshots, &root)).unwrap();
        assert!(
            !text.contains(&root.display().to_string()),
            "snapshot only stores names + root"
        );
        assert!(text.contains("truncated"));

        // 根路径不匹配 / 损坏 → 拒绝回放，由调用方重扫。
        assert!(load_tree_snapshot(&snapshots, &base.join("other")).is_none());
        std::fs::write(tree_snapshot_path(&snapshots, &root), "{bad").unwrap();
        assert!(load_tree_snapshot(&snapshots, &root).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn incremental_edits_keep_tree_paths_consistent() {
        let base = temp_dir("edit");
        let root = base.join("ws");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.md"), "# a").unwrap();
        std::fs::write(root.join("sub/b.md"), "# b").unwrap();
        let mut outcome = crate::scan::scan(&root);

        // 新建目录 / 文件插入并按扫描排序规则落位。
        std::fs::create_dir(root.join("new")).unwrap();
        std::fs::write(root.join("new/c.md"), "# c").unwrap();
        assert!(insert_tree_entry(
            &mut outcome,
            &root,
            &root.join("new"),
            Kind::Directory
        ));
        assert!(insert_tree_entry(
            &mut outcome,
            &root,
            &root.join("new/c.md"),
            Kind::File
        ));
        let new = outcome.entries.iter().find(|e| e.name == "new").unwrap();
        assert_eq!(new.children.len(), 1);
        assert_eq!(new.children[0].path, root.join("new/c.md"));

        // 目录整体移动：子树路径与名称一起重写。
        std::fs::rename(root.join("sub"), root.join("moved")).unwrap();
        assert!(move_tree_entry(
            &mut outcome,
            &root,
            &root.join("sub"),
            &root.join("moved")
        ));
        let moved = outcome.entries.iter().find(|e| e.name == "moved").unwrap();
        assert_eq!(moved.children[0].path, root.join("moved/b.md"));

        // 删除子树。
        std::fs::remove_dir_all(root.join("moved")).unwrap();
        assert!(remove_tree_entry(&mut outcome, &root, &root.join("moved")));
        assert!(!outcome.entries.iter().any(|e| e.name == "moved"));
        let _ = std::fs::remove_dir_all(&base);
    }
}

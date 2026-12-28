//! 目录节点缓存读写（自 `dir_view.rs` 外移控体量）：节点文件路径、命中校验与持久化。

use super::*;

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
            by_format: [0; ContentFormat::COUNT],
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

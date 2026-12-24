//! 应用内文件操作后的目录缓存刷新（Phase-21 懒加载版）：不重扫全工作区，
//! 只更新受影响目录（及其父目录摘要）的节点文件与内存两层视图。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace;
use crate::workspace::sidebar::{
    forget_dir_cache_under, node_root, refresh_dir_loaded, workspace_root_for_plain,
};

/// 应用内文件操作后的增量树变更（不触发全工作区重扫）。
pub(crate) enum TreeChange {
    Insert { path: PathBuf },
    Remove { path: PathBuf },
    Move { from: PathBuf, to: PathBuf },
}

/// 真正发生变化的目录（旧目录被移动/删除时遗忘其子树缓存）。
fn removed_prefix(change: &TreeChange) -> Option<&Path> {
    match change {
        TreeChange::Remove { path } => Some(path),
        TreeChange::Move { from, .. } => Some(from),
        TreeChange::Insert { path } => Some(path),
    }
}

/// 需要刷新节点文件的目录（改动路径的父目录；移动时新旧父目录都算）。
fn changed_dirs(change: &TreeChange) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut add_parent = |path: &Path| {
        if let Some(parent) = path.parent() {
            dirs.push(parent.to_path_buf());
        }
    };
    match change {
        TreeChange::Insert { path } | TreeChange::Remove { path } => add_parent(path),
        TreeChange::Move { from, to } => {
            add_parent(from);
            add_parent(to);
        }
    }
    dirs
}

/// 把一次文件操作增量应用到目录节点缓存与扫描占位树；失败时仅留待下次进入重读。
pub(crate) fn apply_tree_change(app: &mut App, change: TreeChange) -> bool {
    if let Some(path) = removed_prefix(&change) {
        forget_dir_cache_under(app, path);
    }
    let nodes = node_root(app);
    // 目录 → 所属工作区根；同时把父目录加入刷新集合（其列表摘要含子目录计数）。
    // 「在侧栏扫描树但 dir_cache 已被水位淘汰」的目录同样要刷新（审计 35 顺手项）：
    // 收起分组后目录失去 trim 保护被淘汰，仍留在扫描树里，删其中文件侧栏不更新。
    let mut refresh: BTreeMap<PathBuf, (PathBuf, bool)> = BTreeMap::new();
    for dir in changed_dirs(&change) {
        let Some(root) = workspace_root_for_plain(app, &dir) else {
            continue;
        };
        let was_cached = app.dir_cache.contains_key(&dir) || app.sidebar_loaded.contains(&dir);
        refresh.insert(dir.clone(), (root.clone(), was_cached));
        if let Some(parent) = dir.parent()
            && workspace::strip_path_prefix(parent, &root).is_some()
        {
            let parent_cached =
                app.dir_cache.contains_key(parent) || app.sidebar_loaded.contains(parent);
            refresh
                .entry(parent.to_path_buf())
                .or_insert((root, parent_cached));
        }
    }
    if refresh.is_empty() {
        // 外部另存等不在工作区内的路径：无需更新目录缓存。
        return false;
    }
    // 先写全部节点（避免父目录重读时读到尚未更新的子目录节点），再重读已缓存视图；
    // 写节点时剪除已消失子目录的节点文件（审计 35·3）：删除/移动目录后旧节点文件
    // 若残留，重建同名目录会命中三项校验全过的"幽灵"内容。
    for (dir, (root, _)) in &refresh {
        aimio_workspace::write_dir_node_pruning_gone_children(nodes.as_deref(), root, dir);
    }
    for (dir, (root, was_cached)) in &refresh {
        if *was_cached {
            refresh_dir_loaded(app, root, dir);
        }
    }
    // 已失效但重读的旧缓存 key 清掉（父目录内存视图由 refresh_dir_loaded 覆盖写入）。
    app.scan_epoch += 1;
    true
}

//! 应用内文件操作后的增量目录树变更（Phase-21）：只改受影响工作区的内存树、
//! 推进扫描代次并写回快照，避免每次新建/改名/移动/删除都全工作区重扫。

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace;

/// 应用内文件操作后的增量树变更（不触发全工作区重扫）。
pub(crate) enum TreeChange {
    Insert {
        path: PathBuf,
        kind: workspace::Kind,
    },
    Remove {
        path: PathBuf,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
    },
}

fn root_for_path(app: &App, path: &Path) -> Option<PathBuf> {
    app.workspaces
        .iter()
        .filter(|root| crate::workspace::strip_path_prefix(path, root).is_some())
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
}

/// 把一次文件操作增量应用到内存扫描树并写回快照；节点定位失败时回退全量重扫。
pub(crate) fn apply_tree_change(app: &mut App, change: TreeChange) -> bool {
    let snapshot = super::snapshot_dir(app);
    let apply = |root: &Path, outcome: &mut workspace::ScanOutcome| match &change {
        TreeChange::Insert { path, kind } => {
            aimio_workspace::insert_tree_entry(outcome, root, path, *kind)
        }
        TreeChange::Remove { path } => aimio_workspace::remove_tree_entry(outcome, root, path),
        TreeChange::Move { from, to } => aimio_workspace::move_tree_entry(outcome, root, from, to),
    };
    let (primary_root, secondary) = match &change {
        TreeChange::Insert { path, .. } | TreeChange::Remove { path } => {
            (root_for_path(app, path), None)
        }
        TreeChange::Move { from, to } => {
            let from_root = root_for_path(app, from);
            let to_root = root_for_path(app, to);
            if from_root.is_some() && from_root == to_root {
                (from_root, None)
            } else {
                (from_root.clone(), to_root)
            }
        }
    };
    let Some(primary_root) = primary_root else {
        // 旧工作区根改名后扫描树还挂旧根键：回退重扫把根键与树对齐；
        // 完全不在任何扫描树内（例如外部另存路径）则不更新树。
        let path = match &change {
            TreeChange::Insert { path, .. } | TreeChange::Remove { path } => path,
            TreeChange::Move { from, .. } => from,
        };
        if app
            .scanned
            .iter()
            .any(|(root, _)| crate::workspace::strip_path_prefix(path, root).is_some())
        {
            super::rescan(app);
        }
        return false;
    };
    let changed: Vec<PathBuf>;
    if let TreeChange::Move { from, to } = &change
        && secondary.is_some()
    {
        // 跨工作区移动：从旧根摘除、在新根插入（两端分别处理）。
        let from_root = primary_root.clone();
        let to_root = secondary.unwrap();
        let from_index = app.scanned.iter().position(|(r, _)| r == &from_root);
        let to_index = app.scanned.iter().position(|(r, _)| r == &to_root);
        let (Some(from_index), Some(to_index)) = (from_index, to_index) else {
            super::rescan(app);
            return false;
        };
        let kind = app.scanned[from_index]
            .1
            .entries
            .iter()
            .find(|entry| crate::workspace::same_path(&entry.path, from))
            .map(|entry| entry.kind);
        let ok =
            aimio_workspace::remove_tree_entry(&mut app.scanned[from_index].1, &from_root, from);
        let ok = ok
            && aimio_workspace::insert_tree_entry(
                &mut app.scanned[to_index].1,
                &to_root,
                to,
                kind.unwrap_or(workspace::Kind::File),
            );
        if !ok {
            super::rescan(app);
            return false;
        }
        changed = vec![from_root, to_root];
    } else {
        let Some(index) = app.scanned.iter().position(|(r, _)| r == &primary_root) else {
            super::rescan(app);
            return false;
        };
        if !apply(&primary_root, &mut app.scanned[index].1) {
            super::rescan(app);
            return false;
        }
        changed = vec![primary_root];
    }
    app.scan_epoch += 1;
    if let Some(dir) = snapshot {
        for root in &changed {
            if let Some((_, outcome)) = app.scanned.iter().find(|(r, _)| r == root) {
                let _ = aimio_workspace::save_tree_snapshot(&dir, root, outcome);
            }
        }
    }
    true
}

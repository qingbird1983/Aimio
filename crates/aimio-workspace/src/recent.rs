//! 最近条目装配与新建文档落点（Phase-17，零 UI）。
//!
//! 主页最近区与快速打开「最近」分组共用同一份装配结果：文档（`config.recent`）与工作区
//! （`config.recent_workspaces`）按时间混排，过滤已不存在的路径，取前 N 条。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_config::{Config, RecentDocument, RecentWorkspace};

use crate::path::same_path;
use crate::scan::root_label;

/// 最近条目种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentKind {
    Document,
    Workspace,
}

/// 主页最近列表 / 快速打开「最近」分组的一条。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentEntry {
    pub kind: RecentKind,
    pub path: PathBuf,
    /// 文档：文件名（含扩展名）；工作区：文件夹名（`root_label`）。
    pub name: String,
    /// 文档：所在目录（父目录显示文本，可为空）；工作区：完整目录路径。
    pub location: String,
    pub opened_at: u64,
}

/// 合并最近文档与最近工作区：过滤不存在的文档/目录与不在 `workspaces` 内的工作区，
/// 按 `opened_at` 降序取前 `limit` 条。
///
/// 同时间排序：`location` 小写升序 → `name` 小写升序 → 文档先于工作区 → 路径原文升序。
pub fn recent_entries(
    workspaces: &[PathBuf],
    recent: &[RecentDocument],
    recent_workspaces: &[RecentWorkspace],
    limit: usize,
) -> Vec<RecentEntry> {
    let mut entries: Vec<RecentEntry> = Vec::new();
    for item in recent {
        let path = PathBuf::from(&item.path);
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| path.display().to_string());
        let location = path
            .parent()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        entries.push(RecentEntry {
            kind: RecentKind::Document,
            path,
            name,
            location,
            opened_at: item.opened_at,
        });
    }
    for item in recent_workspaces {
        let path = PathBuf::from(&item.path);
        if !path.is_dir() || !workspaces.iter().any(|root| same_path(root, &path)) {
            continue;
        }
        entries.push(RecentEntry {
            kind: RecentKind::Workspace,
            name: root_label(&path),
            location: path.display().to_string(),
            path,
            opened_at: item.opened_at,
        });
    }
    entries.sort_by(|a, b| {
        b.opened_at
            .cmp(&a.opened_at)
            .then_with(|| a.location.to_lowercase().cmp(&b.location.to_lowercase()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| kind_order(a.kind).cmp(&kind_order(b.kind)))
            .then_with(|| a.path.cmp(&b.path))
    });
    entries.truncate(limit);
    entries
}

fn kind_order(kind: RecentKind) -> u8 {
    match kind {
        RecentKind::Document => 0,
        RecentKind::Workspace => 1,
    }
}

/// 记一次工作区最近访问（秒级时间戳，与 [`crate::remember_document`] 同口径）。
pub fn remember_workspace(config: &mut Config, path: &Path) {
    let opened_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    config.remember_workspace(&path.display().to_string(), opened_at);
}

/// 新建文档落点：活动工作区（存在且为目录）→ 最近工作区顺序首个存在目录 → `None`。
pub fn new_document_dir(
    active: Option<&Path>,
    recent_workspaces: &[RecentWorkspace],
) -> Option<PathBuf> {
    if let Some(dir) = active.filter(|dir| dir.is_dir()) {
        return Some(dir.to_path_buf());
    }
    recent_workspaces
        .iter()
        .map(|item| PathBuf::from(&item.path))
        .find(|dir| dir.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("aimio-recent-{}-{tag}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn doc(path: &Path, opened_at: u64) -> RecentDocument {
        RecentDocument {
            path: path.display().to_string(),
            opened_at,
        }
    }

    fn ws(path: &Path, opened_at: u64) -> RecentWorkspace {
        RecentWorkspace {
            path: path.display().to_string(),
            opened_at,
        }
    }

    #[test]
    fn entries_mix_documents_and_workspaces_filter_missing_and_limit() {
        let root = temp_root("mix");
        let alpha = root.join("alpha");
        let beta = root.join("beta");
        let gone_ws = root.join("gone-ws");
        std::fs::create_dir_all(&alpha).unwrap();
        std::fs::create_dir_all(&beta).unwrap();
        let a1 = alpha.join("a1.md");
        let b1 = beta.join("b1.md");
        let gone = alpha.join("missing.md");
        std::fs::write(&a1, "a").unwrap();
        std::fs::write(&b1, "b").unwrap();

        let workspaces = vec![alpha.clone(), beta.clone()];
        let recent = vec![doc(&gone, 99), doc(&a1, 10), doc(&b1, 30)];
        let recent_workspaces = vec![
            ws(&alpha, 20),
            ws(&gone_ws, 80),
            ws(&root.join("not-added"), 70),
        ];

        let entries = recent_entries(&workspaces, &recent, &recent_workspaces, 8);
        let got: Vec<(RecentKind, String, u64)> = entries
            .iter()
            .map(|entry| (entry.kind, entry.name.clone(), entry.opened_at))
            .collect();
        assert_eq!(
            got,
            vec![
                (RecentKind::Document, "b1.md".to_owned(), 30),
                (RecentKind::Workspace, "alpha".to_owned(), 20),
                (RecentKind::Document, "a1.md".to_owned(), 10),
            ],
            "missing doc/workspace and non-library dirs are dropped; newest first"
        );
        assert_eq!(entries[1].location, alpha.display().to_string());
        assert_eq!(entries[2].location, alpha.display().to_string());

        let limited = recent_entries(&workspaces, &recent, &recent_workspaces, 1);
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].name, "b1.md");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn same_timestamp_tiebreak_is_location_then_name_then_document_first() {
        let root = temp_root("tie");
        let ws_a = root.join("ws-a");
        let ws_b = root.join("ws-b");
        std::fs::create_dir_all(&ws_a).unwrap();
        std::fs::create_dir_all(&ws_b).unwrap();
        let doc_a = ws_a.join("same.md");
        std::fs::write(&doc_a, "x").unwrap();
        let workspaces = vec![ws_a.clone(), ws_b.clone()];

        // 同 opened_at：location 小写升序优先 → ws-a 的文档（父目录 ws-a）在工作区条目
        //（location 是 ws-a/ws-b 自身路径，字符串更长或相同前缀时按后续比较）之前/后按字典序来。
        let entries = recent_entries(
            &workspaces,
            &[doc(&doc_a, 5)],
            &[ws(&ws_a, 5), ws(&ws_b, 5)],
            8,
        );
        assert_eq!(entries.len(), 3);
        let locations: Vec<String> = entries.iter().map(|e| e.location.to_lowercase()).collect();
        let mut sorted = locations.clone();
        sorted.sort();
        assert_eq!(locations, sorted);
        // 同 location 同时间时文档先于工作区（此处文档父目录与工作区路径不同，只验证确定性）。
        let again = recent_entries(
            &workspaces,
            &[doc(&doc_a, 5)],
            &[ws(&ws_a, 5), ws(&ws_b, 5)],
            8,
        );
        assert_eq!(entries, again);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn remember_workspace_updates_config_and_seeds_new_document_dir() {
        let root = temp_root("remember");
        let dir = root.join("notes");
        std::fs::create_dir_all(&dir).unwrap();

        let mut config = Config::default();
        remember_workspace(&mut config, &dir);
        assert_eq!(config.recent_workspaces.len(), 1);
        assert_eq!(config.recent_workspaces[0].path, dir.display().to_string());
        assert!(config.recent_workspaces[0].opened_at > 0);

        assert_eq!(
            new_document_dir(Some(&dir), &config.recent_workspaces),
            Some(dir.clone()),
            "active workspace wins"
        );
        let missing = root.join("missing");
        assert_eq!(
            new_document_dir(Some(&missing), &config.recent_workspaces),
            Some(dir.clone()),
            "recent workspace is the fallback"
        );
        assert_eq!(new_document_dir(None, &[]), None);

        let _ = std::fs::remove_dir_all(&root);
    }
}

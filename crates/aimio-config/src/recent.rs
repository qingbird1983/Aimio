//! 最近打开历史（Phase-17 起自 `lib.rs` 拆出守体积）：文档与工作区两类记录。
//!
//! 去重/置顶/截断规则相同（Windows 下大小写与斜杠写法视为同一条）；`clear_recent` 同时清空两类。

use serde::{Deserialize, Serialize};

use crate::Config;
use crate::paths::recent_key;

/// 最近打开的文档条数上限。
pub const RECENT_LIMIT: usize = 50;
/// 最近使用的工作区条数上限（Phase-17 主页最近区与快速打开「最近」分组共用）。
pub const RECENT_WORKSPACE_LIMIT: usize = 20;

/// 最近打开的文档。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentDocument {
    /// 文档路径。
    pub path: String,
    /// 打开时刻（Unix 秒）。
    pub opened_at: u64,
}

/// 最近使用的工作区（Phase-17；主页最近区与快速打开「最近」共用）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentWorkspace {
    /// 工作区根目录路径。
    pub path: String,
    /// 访问时刻（Unix 秒）。
    pub opened_at: u64,
}

impl Config {
    /// 记一次打开：同路径去重、移到最前、超出上限截断。
    ///
    /// Windows 下同一路径的大小写 / 斜杠写法视为同一条（发现 18c）。
    pub fn remember_document(&mut self, path: &str, opened_at: u64) {
        self.remember_document_on(path, opened_at, cfg!(windows));
    }

    /// 实现体（`windows` 参数注入便于单测两条平台分支，与 [`config_dir_from`](crate::config_dir) 同款）。
    fn remember_document_on(&mut self, path: &str, opened_at: u64, windows: bool) {
        let key = recent_key(path, windows);
        // 归一键相同的旧条目先摘出：保留已入库的原样写法（命令行小写、对话框大写
        // 不该互相改写显示），只更新打开时刻并移到最前。
        let existing = self
            .recent
            .iter()
            .find(|item| recent_key(&item.path, windows) == key)
            .map(|item| item.path.clone());
        self.recent
            .retain(|item| recent_key(&item.path, windows) != key);
        self.recent.insert(
            0,
            RecentDocument {
                path: existing.unwrap_or_else(|| path.to_owned()),
                opened_at,
            },
        );
        self.recent.truncate(RECENT_LIMIT);
    }

    /// 最近打开的文档。
    pub fn last_document(&self) -> Option<&RecentDocument> {
        self.recent.first()
    }

    /// 记一次工作区访问：同路径去重、移到最前、超出上限截断（Phase-17）。
    ///
    /// 路径归一规则与 [`remember_document`](Self::remember_document) 相同（Windows 大小写/斜杠同一条）。
    pub fn remember_workspace(&mut self, path: &str, opened_at: u64) {
        self.remember_workspace_on(path, opened_at, cfg!(windows));
    }

    /// 实现体（`windows` 参数注入便于单测两条平台分支，与 `remember_document_on` 同款）。
    fn remember_workspace_on(&mut self, path: &str, opened_at: u64, windows: bool) {
        let key = recent_key(path, windows);
        let existing = self
            .recent_workspaces
            .iter()
            .find(|item| recent_key(&item.path, windows) == key)
            .map(|item| item.path.clone());
        self.recent_workspaces
            .retain(|item| recent_key(&item.path, windows) != key);
        self.recent_workspaces.insert(
            0,
            RecentWorkspace {
                path: existing.unwrap_or_else(|| path.to_owned()),
                opened_at,
            },
        );
        self.recent_workspaces.truncate(RECENT_WORKSPACE_LIMIT);
    }

    /// 清空最近历史：同时清空最近文档与最近工作区（不影响工作区列表与文件）。
    pub fn clear_recent(&mut self) {
        self.recent.clear();
        self.recent_workspaces.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_merges_same_document_under_different_path_spellings() {
        // 发现 18c:命令行传小写、对话框回传大写 / 正斜杠,同一文档在 recent 只留一条;
        // 保留首次入库的原样写法(显示不被后一次打开改写),只更新打开时刻。
        let mut config = Config::default();
        config.remember_document_on(r"C:\docs\a.md", 1, true);
        config.remember_document_on(r"c:\DOCS\a.md", 2, true);
        assert_eq!(config.recent.len(), 1, "case-only spelling must dedupe");
        assert_eq!(config.recent[0].path, r"C:\docs\a.md");
        assert_eq!(config.recent[0].opened_at, 2);

        // 正斜杠写法同样归并。
        config.remember_document_on("c:/docs/a.md", 3, true);
        assert_eq!(config.recent.len(), 1);

        // 不同文档照常各占一条。
        config.remember_document_on(r"C:\docs\b.md", 4, true);
        assert_eq!(config.recent.len(), 2);

        // 非 Windows 分支保持旧口径:大小写敏感,两条并存。
        let mut config = Config::default();
        config.remember_document_on("/docs/a.md", 1, false);
        config.remember_document_on("/docs/A.md", 2, false);
        assert_eq!(config.recent.len(), 2);
        assert_eq!(config.recent[0].path, "/docs/A.md");
    }
}

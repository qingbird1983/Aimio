//! 资料库根视图数据装配（Q-187 / ADR-0018）：工作区根轻摘要 → 文件夹卡条目。
//!
//! 每个已添加工作区 = 一条 `GalleryEntry`（kind = 目录），排序走共用 [`sort_entries`]；
//! 「N 项」计数 = 根目录当前层直接支持格式文件数（不含子目录、不递归更深层；
//! 审计 35 Nice：旧 scan-树入口用子树文档数，根视图数字随加载阶段跳变，已删——审计 43·17）；
//! 修改/创建时间取根目录元数据（装配期 IO，与 `aimio-workspace::scan` 同性质）。

use std::collections::HashMap;
use std::path::PathBuf;

use aimio_config::ContentFormat;
use aimio_workspace::RootSummary;

use crate::index::{GalleryEntry, workspace_entry_from_root_summary};
use crate::sort::{RecentLookup, SortSpec, sort_entries};

pub fn workspace_entries_from_root_summaries(
    workspaces: &[PathBuf],
    summaries: &HashMap<PathBuf, RootSummary>,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[ContentFormat],
) -> Vec<GalleryEntry> {
    let mut entries: Vec<GalleryEntry> = workspaces
        .iter()
        .filter_map(|root| {
            summaries.get(root).map(|summary| {
                workspace_entry_from_root_summary(root, summary, sort, recent, formats)
            })
        })
        .collect();
    sort_entries(&mut entries, sort);
    entries
}

//! 资料库根视图数据装配（Q-187 / ADR-0018）：工作区条目 → 文件夹卡 / 列表行。
//!
//! 每个已添加工作区 = 一条 `GalleryEntry`（kind = 目录），**完整复用现有管线**：
//! 前纸与纸叠层数与目录卡同一算法（`front_paper`），排序走共用 [`sort_entries`]，
//! 卡片经 [`card_data`]、列表行经 [`list_rows`] 派生——不另写一套视觉/排序/转换。
//! 「N 项」计数统一为**根目录当前层直接支持格式文件数**（不含子目录、不递归更深层；
//! 与懒加载缓存版 `workspace_entry_from_listing`/`workspace_entry_from_root_summary` 同口径，
//! 审计 35 Nice：此前本模块旧入口用子树文档数，根视图数字随加载阶段跳变）；
//! 修改/创建时间取根目录元数据（装配期 IO，与 `aimio-workspace::scan` 同性质）。

use std::collections::HashMap;
use std::path::PathBuf;

use aimio_config::ContentFormat;
use aimio_workspace::{DirListing, Kind, RootSummary, ScanOutcome, root_label};

use crate::index::{
    GalleryEntry, front_paper, workspace_entry_from_listing, workspace_entry_from_root_summary,
};
use crate::sort::{RecentLookup, SortSpec, sort_entries};

/// 懒加载目录缓存版工作区卡片条目：只读每个工作区根的两层视图，不深扫。
pub fn workspace_entries_from_listings(
    workspaces: &[PathBuf],
    listings: &HashMap<PathBuf, DirListing>,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[ContentFormat],
) -> Vec<GalleryEntry> {
    let mut entries: Vec<GalleryEntry> = workspaces
        .iter()
        .filter_map(|root| {
            listings
                .get(root)
                .map(|listing| workspace_entry_from_listing(root, listing, sort, recent, formats))
        })
        .collect();
    sort_entries(&mut entries, sort);
    entries
}

/// 根视图工作区卡片条目：只读工作区根轻摘要，不读子目录摘要。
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

/// 路径同一性（复用 [`crate::index::same_path`] 语义）。
use crate::index::same_path;

/// 每个工作区一条已排序条目（`kind = Directory`；`child_count` = 根目录**当前层支持格式文件数**，
/// 与懒加载缓存版同口径（审计 35 Nice）；`front`/`layers` = 直接子项前纸与纸叠 ≤3 档；
/// 时间 = 根目录元数据，读不到时留空）。排序与工作区宫格同一真源（调用方传生效 `SortSpec`）。
pub fn workspace_entries(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[ContentFormat],
) -> Vec<GalleryEntry> {
    let mut entries: Vec<GalleryEntry> = workspaces
        .iter()
        .map(|root| {
            let outcome = scanned
                .iter()
                .find(|(dir, _)| same_path(dir, root))
                .map(|(_, outcome)| outcome);
            let children = outcome
                .map(|outcome| outcome.entries.as_slice())
                .unwrap_or(&[]);
            let (front, layers) = if formats.contains(&ContentFormat::Md) {
                front_paper(children, sort, recent)
            } else {
                (None, 0)
            };
            // 根目录元数据（扫描树只记子项，不记根自身）。
            let times = std::fs::metadata(root).ok();
            let to_secs = |time: Option<std::time::SystemTime>| {
                time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|delta| delta.as_secs())
            };
            GalleryEntry {
                path: root.clone(),
                name: root_label(root),
                kind: Kind::Directory,
                child_count: children
                    .iter()
                    .filter(|child| {
                        matches!(child.kind, Kind::File)
                            && aimio_workspace::is_selected(&child.path, formats)
                    })
                    .count(),
                front,
                layers,
                modified: to_secs(times.as_ref().and_then(|meta| meta.modified().ok())),
                created: to_secs(times.as_ref().and_then(|meta| meta.created().ok())),
                accessed: recent(root),
                summary_loaded: true,
            }
        })
        .collect();
    sort_entries(&mut entries, sort);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    use aimio_i18n::t;

    use crate::index::{card_data, list_rows};

    fn scratch(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-roots-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        root
    }

    #[test]
    fn workspace_entries_carry_front_paper_layers_times_and_sort() {
        let root = scratch("entries");
        let beta = root.join("Beta");
        let alpha = root.join("alpha");
        std::fs::create_dir_all(beta.join("deep")).expect("mkdir");
        std::fs::write(beta.join("b1.md"), "# b1\n").expect("write");
        std::fs::write(beta.join("b2.md"), "# b2\n").expect("write");
        std::fs::write(beta.join("deep/b3.md"), "# b3\n").expect("write");
        std::fs::create_dir_all(&alpha).expect("mkdir");
        std::fs::write(alpha.join("a.md"), "# a\n").expect("write");

        let workspaces = vec![beta.clone(), alpha.clone()];
        let scanned = vec![
            (beta.clone(), aimio_workspace::scan(&beta)),
            (alpha.clone(), aimio_workspace::scan(&alpha)),
        ];
        let none = |_: &Path| None;
        let md = [ContentFormat::Md];
        let entries = workspace_entries(&workspaces, &scanned, SortSpec::default(), &none, &md);
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "Beta"],
            "name ascending, case-folded"
        );
        // 完整文件夹卡视觉:前纸 + 纸叠层数 + 当前层支持格式文件数。
        let beta_entry = &entries[1];
        let front = beta_entry.front.as_ref().expect("front paper");
        assert!(front.path.ends_with("b1.md"), "front = first sorted .md");
        assert_eq!(front.title, "b1");
        assert_eq!(
            beta_entry.layers, 2,
            "two direct .md files = two paper layers"
        );
        assert_eq!(
            beta_entry.child_count, 2,
            "direct support-format file count only (deep dir not counted)"
        );
        let alpha_entry = &entries[0];
        assert_eq!(alpha_entry.layers, 1, "one direct .md = one paper layer");
        assert!(
            alpha_entry.modified.is_some(),
            "root mtime read from metadata"
        );

        // 派生:卡片与行共用同一份排序结果(现有 card_data/list_rows 直转)。
        let cards: Vec<_> = entries.iter().map(card_data).collect();
        assert!(cards.iter().all(|card| card.dir && card.front.is_some()));
        assert_eq!(
            cards[1].count_label,
            t!("workspace-gallery-item-count", count = 2)
        );
        let rows = list_rows(&entries);
        assert_eq!(
            rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
            vec!["alpha", "Beta"],
        );
        assert!(rows[0].modified.is_some(), "list rows carry the root mtime");

        // 访问记录 lookup 生效(最近访问列)。
        let accessed = |path: &Path| (path == beta.as_path()).then_some(1_700_000_000u64);
        let entries = workspace_entries(&workspaces, &scanned, SortSpec::default(), &accessed, &md);
        let beta_row = &list_rows(&entries)[1];
        assert_eq!(beta_row.accessed, Some(1_700_000_000));

        std::fs::remove_dir_all(&root).ok();
    }
}

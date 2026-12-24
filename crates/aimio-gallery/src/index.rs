//! 宫格数据层纯逻辑：卡片模型、扫描树查找、目录条目装配、文件夹卡前纸。

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use aimio_i18n::t;
use aimio_workspace::{DirListing, Entry, Kind, ScanOutcome, ShallowDoc, markdown_stem};

use crate::sort::{RecentLookup, SortSpec, compare_two, sort_entries};

/// 卡片/列表数据需要的条目字段：只要直接子项，不把整棵子树克隆进每帧。
#[derive(Clone)]
pub struct GalleryEntry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub child_count: usize,
    /// 文件夹卡的唯一前纸（直接子项当前排序第一份 `.md`）与纸叠层数（直接 `.md` 数，≤3）。
    pub front: Option<FolderDoc>,
    pub layers: u8,
    /// 修改时间（Unix 秒）。
    pub modified: Option<u64>,
    /// 创建时间（Unix 秒）。
    pub created: Option<u64>,
    /// 应用内最近打开时间（Unix 秒；仅文档有，目录恒为 None）。
    pub accessed: Option<u64>,
}

impl GalleryEntry {
    fn base(entry: &Entry, recent: RecentLookup<'_>) -> Self {
        Self {
            path: entry.path.clone(),
            name: entry.name.clone(),
            kind: entry.kind,
            child_count: entry.children.len(),
            front: None,
            layers: 0,
            modified: entry.modified,
            created: entry.created,
            accessed: recent(&entry.path),
        }
    }
}

impl From<&Entry> for GalleryEntry {
    fn from(entry: &Entry) -> Self {
        let none = |_: &Path| None;
        entry_with_front(entry, SortSpec::default(), &none)
    }
}

/// 构造条目并按当前排序计算目录前纸/层数（只读直接子项，不递归）。
///
/// 前纸 = 单遍扫出当前排序下最小的直接 `.md`：不再克隆全部子项做全排序
/// （审计 28·8——排序语义只需要最小元素，千子项目录省下整份克隆与 O(n log n) 比较）。
fn entry_with_front(entry: &Entry, sort: SortSpec, recent: RecentLookup<'_>) -> GalleryEntry {
    let mut item = GalleryEntry::base(entry, recent);
    if matches!(entry.kind, Kind::Directory) {
        let (front, layers) = front_paper(&entry.children, sort, recent);
        item.front = front;
        item.layers = layers;
    }
    item
}

/// 一组直接子项的前纸与纸叠层数（Q-187 工作区卡与目录卡同一算法）：
/// 前纸 = 当前排序下最小的直接 `.md`；层数 = 直接 `.md` 数（≤3，一份/两份/三份以上）。
pub(crate) fn front_paper(
    children: &[Entry],
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> (Option<FolderDoc>, u8) {
    let mut best: Option<GalleryEntry> = None;
    let mut layers: usize = 0;
    for child in children {
        let candidate = GalleryEntry::base(child, recent);
        if !matches!(candidate.kind, Kind::File) {
            continue;
        }
        layers += 1;
        let better = best.as_ref().is_none_or(|current| {
            crate::sort::compare_two(&candidate, current, sort) == Ordering::Less
        });
        if better {
            best = Some(candidate);
        }
    }
    (
        best.map(|child| FolderDoc {
            path: child.path.clone(),
            title: markdown_stem(&child.name).to_owned(),
        }),
        layers.min(3) as u8,
    )
}

/// 文件夹卡前纸。
#[derive(Clone, PartialEq)]
pub struct FolderDoc {
    pub path: PathBuf,
    /// 显示名(file_stem;前纸标题)。
    pub title: String,
}

/// 宫格卡片数据。
#[derive(Clone, PartialEq)]
pub struct Card {
    pub path: PathBuf,
    pub dir: bool,
    /// 显示名(文件去掉 `.md`)。
    pub name: String,
    /// 目录项数("N 项",i18n 已在数据层填好)。
    pub count_label: String,
    /// 文件夹卡的唯一前纸（直接子项当前排序第一份 `.md`）。
    pub front: Option<FolderDoc>,
    /// 文件夹卡纸叠层数（直接 `.md` 数量,≤3；背层纯装饰）。
    pub layers: u8,
}

/// 指定目录的直接子项（按排序规则；`None` = 扫描树里没有这个目录）。
///
/// 返回 `None` 用于面包屑返回转场的锚点定位（定位不出就回退主区中心）。
pub fn entries_under_sorted(
    visible: &[(PathBuf, ScanOutcome)],
    dir: &Path,
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> Option<Vec<GalleryEntry>> {
    for (root, outcome) in visible {
        // 宫格根 = 工作区根:扫描树的顶层就是它的子项。
        if same_path(root, dir) {
            return Some(entries_from_sorted(&outcome.entries, sort, recent));
        }
        if let Some(children) = subtree_for(&outcome.entries, dir) {
            return Some(entries_from_sorted(children, sort, recent));
        }
    }
    None
}

/// 指定目录的直接子项（默认排序；兼容旧调用方）。
pub fn entries_under(visible: &[(PathBuf, ScanOutcome)], dir: &Path) -> Option<Vec<GalleryEntry>> {
    let none = |_: &Path| None;
    entries_under_sorted(visible, dir, SortSpec::default(), &none)
}

/// 某目录的两层目录视图 → 宫格/列表条目（按当前排序；免费手指/文件夹前纸与层数）。
pub fn entries_from_listing(
    dir: &Path,
    listing: &DirListing,
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> Vec<GalleryEntry> {
    let mut items: Vec<GalleryEntry> =
        Vec::with_capacity(listing.folders.len() + listing.files.len());
    for folder in &listing.folders {
        // 空文件夹与只含非支持格式文件的目录不生成卡片（与可见树过滤口径一致）。
        if folder.child_count() == 0 {
            continue;
        }
        let folder_path = dir.join(&folder.name);
        let front = folder.first_doc.as_ref().map(|doc| FolderDoc {
            path: folder_path.join(&doc.name),
            title: markdown_stem(&doc.name).to_owned(),
        });
        let layers = folder.file_count.min(3) as u8;
        items.push(GalleryEntry {
            path: folder_path.clone(),
            name: folder.name.clone(),
            kind: Kind::Directory,
            child_count: folder.child_count(),
            front,
            layers,
            modified: folder.modified,
            created: folder.created,
            accessed: recent(&folder_path),
        });
    }
    for file in &listing.files {
        let path = dir.join(&file.name);
        items.push(GalleryEntry {
            path: path.clone(),
            name: file.name.clone(),
            kind: Kind::File,
            child_count: 0,
            front: None,
            layers: 0,
            modified: file.modified,
            created: file.created,
            accessed: recent(&path),
        });
    }
    sort_entries(&mut items, sort);
    items
}

fn docs_front(
    folder_path: &Path,
    docs: &[ShallowDoc],
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> (Option<FolderDoc>, u8) {
    let mut best: Option<GalleryEntry> = None;
    for doc in docs {
        let path = folder_path.join(&doc.name);
        let candidate = GalleryEntry {
            path: path.clone(),
            name: doc.name.clone(),
            kind: Kind::File,
            child_count: 0,
            front: None,
            layers: 0,
            modified: doc.modified,
            created: doc.created,
            accessed: recent(&path),
        };
        let better = best
            .as_ref()
            .is_none_or(|current| compare_two(&candidate, current, sort) == Ordering::Less);
        if better {
            best = Some(candidate);
        }
    }
    (
        best.map(|child| FolderDoc {
            path: child.path.clone(),
            title: markdown_stem(&child.name).to_owned(),
        }),
        docs.len().min(3) as u8,
    )
}

/// 工作区根的两层目录视图 → 根视图工作区卡片条目（直接项计数 + 直接文档前纸/层数）。
pub fn workspace_entry_from_listing(
    root: &Path,
    listing: &DirListing,
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> GalleryEntry {
    let docs: Vec<ShallowDoc> = listing
        .files
        .iter()
        .map(|file| ShallowDoc {
            name: file.name.clone(),
            modified: file.modified,
            created: file.created,
        })
        .collect();
    let (front, layers) = docs_front(root, &docs, sort, recent);
    let times = std::fs::metadata(root).ok();
    let to_secs = |time: Option<std::time::SystemTime>| {
        time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|delta| delta.as_secs())
    };
    GalleryEntry {
        path: root.to_path_buf(),
        name: aimio_workspace::root_label(root),
        kind: Kind::Directory,
        child_count: listing.folders.len() + listing.files.len(),
        front,
        layers,
        modified: to_secs(times.as_ref().and_then(|meta| meta.modified().ok())),
        created: to_secs(times.as_ref().and_then(|meta| meta.created().ok())),
        accessed: recent(root),
    }
}

/// 一组条目 → 默认排序（标题升序 + 文件夹优先）的条目。
pub fn entries_from(entries: &[Entry]) -> Vec<GalleryEntry> {
    let none = |_: &Path| None;
    entries_from_sorted(entries, SortSpec::default(), &none)
}

/// 一组条目 → 按排序规则重排的条目；宫格与列表共用唯一排序入口。
pub fn entries_from_sorted(
    entries: &[Entry],
    sort: SortSpec,
    recent: RecentLookup<'_>,
) -> Vec<GalleryEntry> {
    let mut items: Vec<GalleryEntry> = entries
        .iter()
        .map(|entry| entry_with_front(entry, sort, recent))
        .collect();
    sort_entries(&mut items, sort);
    items
}

/// 列表视图一行（直接映射已排序条目，不再排序）。
#[derive(Clone, PartialEq)]
pub struct ListRow {
    pub path: PathBuf,
    pub dir: bool,
    /// 显示名（文件去掉 `.md`）。
    pub name: String,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub accessed: Option<u64>,
}

/// 已排序条目 → 列表行。
pub fn list_rows(entries: &[GalleryEntry]) -> Vec<ListRow> {
    entries
        .iter()
        .map(|entry| ListRow {
            path: entry.path.clone(),
            dir: matches!(entry.kind, Kind::Directory),
            name: display_name(entry),
            modified: entry.modified,
            created: entry.created,
            accessed: entry.accessed,
        })
        .collect()
}

/// 路径同一性:先比精确写法,再比归一写法(去 `\\?\` 前缀 + ASCII 大小写折叠),
/// 最后才兜底 `canonicalize`(解析 symlink / subst 等文件系统层差异)。
pub fn same_path(a: &Path, b: &Path) -> bool {
    a == b || same_spelling(a, b) || a.canonicalize().ok() == b.canonicalize().ok()
}

/// 写法归一比较:多字节 UTF-8 高位字节走精确相等,ASCII 部分折叠大小写。
fn same_spelling(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    let a = a.strip_prefix(r"\\?\").unwrap_or(&a);
    let b = b.strip_prefix(r"\\?\").unwrap_or(&b);
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .all(|(x, y)| x.eq_ignore_ascii_case(&y))
}

/// 在扫描树里找 `dir` 的直接子项。
///
/// 两段式:先按写法归一比较扫一遍(零系统调用,常态命中);找不到再按
/// [`same_path`] 的完整语义兜底扫一遍(同目录不同写法的边缘场景)。
pub fn subtree_for<'a>(entries: &'a [Entry], dir: &Path) -> Option<&'a Vec<Entry>> {
    subtree_by(entries, dir, &same_spelling).or_else(|| subtree_by(entries, dir, &same_path))
}

/// 按 `same` 判等在扫描树里递归找 `dir` 的直接子项。
fn subtree_by<'a, F>(entries: &'a [Entry], dir: &Path, same: &F) -> Option<&'a Vec<Entry>>
where
    F: Fn(&Path, &Path) -> bool,
{
    for entry in entries {
        if same(&entry.path, dir) {
            return Some(&entry.children);
        }
        if matches!(entry.kind, Kind::Directory)
            && let Some(found) = subtree_by(&entry.children, dir, same)
        {
            return Some(found);
        }
    }
    None
}

/// 抓一张卡的数据;文件夹卡前纸/层数已由扫描树派生，无文件系统 I/O。
pub fn card_data(entry: &GalleryEntry) -> Card {
    let (dir, count, front, layers) = match entry.kind {
        Kind::Directory => (true, entry.child_count, entry.front.clone(), entry.layers),
        Kind::File => (false, 0, None, 0),
    };
    let count_label = t!("workspace-gallery-item-count", count = count).to_string();
    Card {
        path: entry.path.clone(),
        dir,
        name: display_name(entry),
        count_label,
        front,
        layers,
    }
}

/// 卡片显示名:Markdown 文件去掉 `.md`,目录原样。
pub fn display_name(entry: &GalleryEntry) -> String {
    match entry.kind {
        Kind::File => markdown_stem(&entry.name).to_owned(),
        Kind::Directory => entry.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_path_matches_case_and_prefix_variants_without_io() {
        assert!(same_path(
            Path::new(r"F:\Docs\notes"),
            Path::new(r"f:\docs\notes")
        ));
        assert!(same_path(
            Path::new(r"\\?\F:\Docs\notes"),
            Path::new(r"F:\Docs\notes")
        ));
        assert!(!same_spelling(Path::new("D:\\资料"), Path::new("D:\\文档")));
        assert!(same_spelling(
            Path::new("D:\\资料\\笔记"),
            Path::new("d:\\资料\\笔记")
        ));
    }

    #[test]
    fn folder_front_is_first_direct_markdown_by_order_and_layers_cap_at_three() {
        let root = std::env::temp_dir().join(format!(
            "aimio-folder-front-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("sub/deep")).expect("temp tree");
        for name in ["a.md", "b.md", "c.md", "z.md"] {
            std::fs::write(root.join("sub").join(name), "# doc\n").expect("write");
        }
        std::fs::write(root.join("sub/deep/only.md"), "# Deep\n").expect("write");
        std::fs::create_dir_all(root.join("onlydeep/deep")).expect("temp tree");
        std::fs::write(root.join("onlydeep/deep/only.md"), "# Deep\n").expect("write");

        let tree = aimio_workspace::scan(&root).entries;
        let sub = tree
            .iter()
            .find(|entry| entry.name == "sub")
            .expect("sub entry");
        let sub_card = GalleryEntry::from(sub);
        let front = sub_card.front.expect("direct markdown front");
        assert!(
            front.path.ends_with("sub/a.md"),
            "front must be the first direct markdown in current order, got {:?}",
            front.path
        );
        assert_eq!(front.title, "a");
        assert_eq!(sub_card.layers, 3);

        let only_deep = tree
            .iter()
            .find(|entry| entry.name == "onlydeep")
            .expect("onlydeep entry");
        let deep_card = GalleryEntry::from(only_deep);
        assert!(deep_card.front.is_none());
        assert_eq!(deep_card.layers, 0);

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn entries_under_prefers_directory_rows_and_finds_nested_dirs() {
        let root = std::env::temp_dir().join(format!(
            "aimio-entries-under-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("sub")).expect("temp tree");
        std::fs::write(root.join("z.md"), "").expect("write");
        std::fs::write(root.join("sub/a.md"), "").expect("write");
        let dir_entry = Entry {
            path: root.join("sub"),
            name: "sub".into(),
            kind: Kind::Directory,
            children: vec![Entry {
                path: root.join("sub/a.md"),
                name: "a.md".into(),
                kind: Kind::File,
                children: Vec::new(),
                modified: None,
                created: None,
                unloaded: false,
            }],
            modified: None,
            created: None,
            unloaded: false,
        };
        let file_entry = Entry {
            path: root.join("z.md"),
            name: "z.md".into(),
            kind: Kind::File,
            children: Vec::new(),
            modified: None,
            created: None,
            unloaded: false,
        };
        let visible = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![file_entry, dir_entry],
                truncated: false,
            },
        )];
        let entries = entries_under(&visible, &root).expect("root entries");
        assert_eq!(entries.len(), 2);
        assert!(matches!(entries[0].kind, Kind::Directory));
        assert!(matches!(entries[1].kind, Kind::File));

        let nested = entries_under(&visible, &root.join("sub")).expect("nested entries");
        assert_eq!(nested.len(), 1);
        assert_eq!(nested[0].name, "a.md");
        assert!(entries_under(&visible, &root.join("missing")).is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn entries_from_listing_uses_folder_summary_counts_and_first_doc() {
        let root = std::env::temp_dir().join(format!(
            "aimio-entries-listing-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("sub/deep")).expect("tree");
        std::fs::create_dir_all(root.join("empty")).expect("tree");
        std::fs::create_dir_all(root.join("notes")).expect("tree");
        std::fs::write(root.join("a.md"), "# a").expect("write");
        std::fs::write(root.join("sub/one.md"), "# one").expect("write");
        std::fs::write(root.join("sub/two.md"), "# two").expect("write");
        std::fs::write(root.join("sub/deep/x.md"), "# x").expect("write");
        std::fs::write(root.join("notes/note.txt"), "plain").expect("write");

        let listing = aimio_workspace::load_dir_listing(None, &root, &root);
        let none = |_: &Path| None;
        let entries = entries_from_listing(&root, &listing, SortSpec::default(), &none);
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["sub", "a.md"], "empty/support-less dirs are hidden");

        let sub = entries.iter().find(|entry| entry.name == "sub").unwrap();
        assert_eq!(sub.child_count, 3, "deep dir + one.md + two.md");
        assert_eq!(sub.layers, 2, "two direct markdown docs");
        let front = sub.front.as_ref().expect("first doc from summary");
        assert!(front.path.ends_with("sub/one.md"));
        assert_eq!(front.title, "one");
        std::fs::remove_dir_all(&root).ok();
    }
}

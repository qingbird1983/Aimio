//! 宫格数据层纯逻辑：卡片模型、扫描树查找、目录条目装配、文件夹卡前纸。

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use aimio_config::ContentFormat;
use aimio_i18n::t;
use aimio_workspace::{
    DirListing, Entry, Kind, RootSummary, ScanOutcome, ShallowDoc, markdown_stem, same_spelling,
};

use crate::sort::{RecentLookup, SortSpec, compare_two, sort_entries};

/// 卡片/列表数据需要的条目字段：只要直接子项，不把整棵子树克隆进每帧。
#[derive(Clone)]
pub struct GalleryEntry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// 当前层直接子项里的支持格式文件数（不含子目录、不递归更深层）。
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
    /// 文件夹摘要是否已就绪（false = 占位卡：项数未知/无前纸，可见后后台补摘要）。
    pub summary_loaded: bool,
}

impl GalleryEntry {
    fn base(entry: &Entry, recent: RecentLookup<'_>) -> Self {
        Self {
            path: entry.path.clone(),
            name: entry.name.clone(),
            kind: entry.kind,
            child_count: entry
                .children
                .iter()
                .filter(|child| matches!(child.kind, Kind::File))
                .count(),
            front: None,
            layers: 0,
            modified: entry.modified,
            created: entry.created,
            accessed: recent(&entry.path),
            summary_loaded: true,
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

/// 文件名是否为 Markdown（纸源只取 `.md`）。
fn is_markdown_name(name: &str) -> bool {
    markdown_stem(name).len() < name.len()
}

/// 文件显示名：Markdown 去掉扩展名；其它格式保留完整文件名（Phase-28）。
pub fn file_display_name(name: &str) -> String {
    if is_markdown_name(name) {
        markdown_stem(name).to_owned()
    } else {
        name.to_owned()
    }
}

/// 一组直接子项的前纸与纸叠层数（Q-187 工作区卡与目录卡同一算法；Phase-28 纸源仍只取 `.md`）：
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
        if !matches!(candidate.kind, Kind::File) || !is_markdown_name(&child.name) {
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
    /// 目录当前层支持格式文件数("N 项",i18n 已在数据层填好)。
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
///
/// `keep` = 仍要保留的目录例外（本会话新建目录 + 定位链；审计 35·5）：摘要回填
/// 把它们判成空目录跳过的话，卡片会"出现几秒后消失"，回归 Q-052
/// 「新建文件夹要立刻可见」（与列表视图/侧栏同口径）。
pub fn entries_from_listing(
    dir: &Path,
    listing: &DirListing,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    keep: &[PathBuf],
    formats: &[ContentFormat],
) -> Vec<GalleryEntry> {
    let md_selected = formats.contains(&ContentFormat::Md);
    let mut items: Vec<GalleryEntry> =
        Vec::with_capacity(listing.folders.len() + listing.files.len());
    for folder in &listing.folders {
        let loaded = folder.summary_loaded;
        let folder_path = dir.join(&folder.name);
        // 「N 项」= 当前层所选格式文件数（Phase-28）；纸源与叠层只取所选格式下的 `.md`。
        let selected_count = folder.count_for(formats);
        // 摘要已就绪的空文件夹/只含未勾选格式文件的目录不生成卡片；未就绪先给占位卡；
        // keep 例外命中时仍生成占位卡。
        if loaded
            && folder.folder_count == 0
            && selected_count == 0
            && !keep.iter().any(|path| same_path(path, &folder_path))
        {
            continue;
        }
        let front = if loaded && md_selected {
            folder.first_doc.as_ref().map(|doc| FolderDoc {
                path: folder_path.join(&doc.name),
                title: markdown_stem(&doc.name).to_owned(),
            })
        } else {
            None
        };
        let layers = if loaded && md_selected {
            folder.md_count().min(3) as u8
        } else {
            0
        };
        items.push(GalleryEntry {
            path: folder_path.clone(),
            name: folder.name.clone(),
            kind: Kind::Directory,
            child_count: if loaded { selected_count } else { 0 },
            front,
            layers,
            modified: folder.modified,
            created: folder.created,
            accessed: recent(&folder_path),
            summary_loaded: loaded,
        });
    }
    for file in &listing.files {
        let path = dir.join(&file.name);
        if !aimio_workspace::is_selected(&path, formats) {
            continue;
        }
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
            summary_loaded: true,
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
    let mut md_count = 0usize;
    for doc in docs {
        // 纸源只取 `.md`（Phase-28：摘要可能含图片/文本等其它已开放格式）。
        if !is_markdown_name(&doc.name) {
            continue;
        }
        md_count += 1;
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
            summary_loaded: true,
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
        md_count.min(3) as u8,
    )
}

/// 工作区根的两层目录视图 → 根视图工作区卡片条目（所选格式当前层直接文件数 + 纸源只取 `.md`）。
pub fn workspace_entry_from_listing(
    root: &Path,
    listing: &DirListing,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[ContentFormat],
) -> GalleryEntry {
    let docs: Vec<ShallowDoc> = listing
        .files
        .iter()
        .filter(|file| is_markdown_name(&file.name))
        .map(|file| ShallowDoc {
            name: file.name.clone(),
            modified: file.modified,
            created: file.created,
        })
        .collect();
    let (front, layers) = if formats.contains(&ContentFormat::Md) {
        docs_front(root, &docs, sort, recent)
    } else {
        (None, 0)
    };
    let times = std::fs::metadata(root).ok();
    let to_secs = |time: Option<std::time::SystemTime>| {
        time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|delta| delta.as_secs())
    };
    GalleryEntry {
        path: root.to_path_buf(),
        name: aimio_workspace::root_label(root),
        kind: Kind::Directory,
        child_count: listing
            .files
            .iter()
            .filter(|file| aimio_workspace::is_selected(&root.join(&file.name), formats))
            .count(),
        front,
        layers,
        modified: to_secs(times.as_ref().and_then(|meta| meta.modified().ok())),
        created: to_secs(times.as_ref().and_then(|meta| meta.created().ok())),
        accessed: recent(root),
        summary_loaded: true,
    }
}

/// 工作区根轻摘要 → 根视图工作区卡片条目（所选格式当前层直接文件数 + 纸源只取 `.md`；不读子目录）。
pub fn workspace_entry_from_root_summary(
    root: &Path,
    summary: &RootSummary,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[ContentFormat],
) -> GalleryEntry {
    let (front, layers) = if formats.contains(&ContentFormat::Md) {
        docs_front(root, &summary.docs, sort, recent)
    } else {
        (None, 0)
    };
    let times = std::fs::metadata(root).ok();
    let to_secs = |time: Option<std::time::SystemTime>| {
        time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|delta| delta.as_secs())
    };
    GalleryEntry {
        path: root.to_path_buf(),
        name: aimio_workspace::root_label(root),
        kind: Kind::Directory,
        child_count: summary.count_for(formats),
        front,
        layers,
        modified: to_secs(times.as_ref().and_then(|meta| meta.modified().ok())),
        created: to_secs(times.as_ref().and_then(|meta| meta.created().ok())),
        accessed: recent(root),
        summary_loaded: true,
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
    /// 文件属性类别（按原始文件名扩展名归类；目录为 `Folder`，供图标映射）。
    pub file_kind: aimio_workspace::FileKind,
}

/// 已排序条目 → 列表行。
pub fn list_rows(entries: &[GalleryEntry]) -> Vec<ListRow> {
    entries
        .iter()
        .map(|entry| {
            let dir = matches!(entry.kind, Kind::Directory);
            ListRow {
                path: entry.path.clone(),
                dir,
                name: display_name(entry),
                modified: entry.modified,
                created: entry.created,
                accessed: entry.accessed,
                file_kind: if dir {
                    aimio_workspace::FileKind::Folder
                } else {
                    aimio_workspace::file_kind(&entry.name)
                },
            }
        })
        .collect()
}

/// 列表视图直接映射当前目录缓存（`DirListing`）：只产出标题/时间/最近访问/文件属性类别，
/// 不构造宫格前纸与摘要占位，不加载文件夹摘要、文档内容或缩略图。
///
/// 目录全部保留（含空目录，与侧栏文件树/目录缓存一致）；文件按选中内容格式过滤；
/// 按当前生效排序（与宫格共用同一比较规则）。时间来自目录节点缓存；最近访问由调用方
/// 从应用内访问记录提供。
pub fn list_rows_from_listing(
    listing: &DirListing,
    sort: SortSpec,
    recent: RecentLookup<'_>,
    formats: &[aimio_config::ContentFormat],
) -> Vec<ListRow> {
    if formats.is_empty() {
        return Vec::new();
    }
    let mut rows = Vec::with_capacity(listing.folders.len() + listing.files.len());
    for folder in &listing.folders {
        let path = listing.dir.join(&folder.name);
        rows.push(ListRow {
            path: path.clone(),
            dir: true,
            name: folder.name.clone(),
            modified: folder.modified,
            created: folder.created,
            accessed: recent(&path),
            file_kind: aimio_workspace::FileKind::Folder,
        });
    }
    for file in &listing.files {
        let path = listing.dir.join(&file.name);
        if !aimio_workspace::is_selected(&path, formats) {
            continue;
        }
        let accessed = recent(&path);
        rows.push(ListRow {
            path,
            dir: false,
            name: file_display_name(&file.name),
            modified: file.modified,
            created: file.created,
            accessed,
            file_kind: aimio_workspace::file_kind(&file.name),
        });
    }
    crate::sort::sort_list_rows(&mut rows, sort);
    rows
}

/// 路径同一性:归一写法 + `canonicalize` 兜底（共享实现见
/// `aimio_workspace::same_path_resolved`）。
pub fn same_path(a: &Path, b: &Path) -> bool {
    aimio_workspace::same_path_resolved(a, b)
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
    // 摘要未就绪的文件夹占位卡不显示“0 项”，等可见摘要回填后再出现计数与封面。
    let count_label = if matches!(entry.kind, Kind::Directory) && !entry.summary_loaded {
        String::new()
    } else {
        t!("workspace-gallery-item-count", count = count).to_string()
    };
    Card {
        path: entry.path.clone(),
        dir,
        name: display_name(entry),
        count_label,
        front,
        layers,
    }
}

/// 卡片显示名:Markdown 文件去掉 `.md`,其它格式保留完整文件名,目录原样。
pub fn display_name(entry: &GalleryEntry) -> String {
    match entry.kind {
        Kind::File => file_display_name(&entry.name),
        Kind::Directory => entry.name.clone(),
    }
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;

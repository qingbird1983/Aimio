//! 宫格数据层:卡片模型、扫描树查找、目录纸源收集、转场快照状态。
//!
//! 数值与行为规格见 [gallery-cards.md](docs/design/ui/gallery-cards.md)(§3.1 纸源);
//! 缩略内容由 `gallery/thumb/` 模块以正文同管线实时矢量绘制(Phase-7,旧文本缩略已移除);
//! 渲染在 `gallery.rs`(网格)与 `gallery/card.rs`(卡片)。

use aimio_config::ContentFormat;
use aimio_i18n::t;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::app::App;
use crate::workspace::{Entry, Kind};

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
pub(crate) fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 卡片数据需要的条目字段：只要直接子项，不把整棵子树克隆进每帧。
#[derive(Clone)]
pub(crate) struct GalleryEntry {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) child_count: usize,
}

impl From<&Entry> for GalleryEntry {
    fn from(entry: &Entry) -> Self {
        Self {
            path: entry.path.clone(),
            name: entry.name.clone(),
            kind: entry.kind,
            child_count: entry.children.len(),
        }
    }
}

/// 渲染完成后把卡片放回缓存（目录 / 扫描代次 / 语言 / 构建时刻）。
pub(crate) fn store_cards(app: &mut App, cards: Vec<Card>, now: f64) {
    if let Some(dir) = current_dir(app) {
        app.gallery_cards = Some((dir, app.scan_epoch, aimio_i18n::locale(), now, cards));
    }
}

/// 转场快照的窄渲染状态(帧首从 App 克隆;gallery-cards §7.1)。
/// Clone 是必须的:离屏 Context 首帧 relayout 会跑多个 pass,每个 pass 都要
/// 读到同一份状态(此前 take 式读取让最后一 pass 拿到空,快照整张白)。
#[derive(Clone)]
pub(crate) struct SnapshotState {
    pub(crate) cards: Vec<Card>,
    /// 网格体宽(主区宽 − 行级左右边距)。
    pub(crate) body: f32,
    /// 矢量缩略参数（快照与实时页同口径）。
    pub(crate) thumb: crate::gallery::thumb::ThumbParams,
    /// 主区可见高度：快照只绘制到视口底，视口外卡片不参与缩略渲染。
    pub(crate) main_h: f32,
}

/// 克隆当前宫格页的窄渲染状态(转场快照用;gallery-cards §7.1)。
pub(crate) fn snapshot_state(
    app: &mut App,
    main_size: (f32, f32),
    thumb: crate::gallery::thumb::ThumbParams,
) -> SnapshotState {
    crate::workspace::filter::ensure_visible(app);
    let body = (main_size.0 - crate::gallery::ROW_PAD * 2.).max(160.);
    let entries = entries_for(app);
    let has_folders = entries
        .iter()
        .any(|entry| matches!(entry.kind, Kind::Directory));
    // 快照只绘制到视口底（render_grid 的 viewport 裁剪同口径），收集同样只取
    // 首屏 + 一行余量——千项目录不再整份克隆、每个离屏 pass 再克隆一次
    // （审计 16·14）。
    let grid = crate::gallery::grid::grid_geometry(body, has_folders);
    let visible_rows = (main_size.1 / grid.row_h).ceil() as usize + 1;
    let take = (visible_rows * grid.cols).min(entries.len());
    let cards: Vec<Card> = entries[..take]
        .iter()
        .map(|entry| card_data(app, entry))
        .collect();
    SnapshotState {
        cards,
        body,
        thumb,
        main_h: main_size.1,
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Card {
    pub(crate) path: PathBuf,
    pub(crate) dir: bool,
    /// 显示名(文件去掉 `.md`)。
    pub(crate) name: String,
    /// 目录项数("N 项",i18n 已在数据层填好)。
    pub(crate) count_label: String,
    /// 文件夹卡的纸源(mtime 新→旧,≤3 层;gallery-cards §3.1)。
    pub(crate) papers: Vec<FolderDoc>,
}

/// 文件夹卡的纸源:目录内最新的一批文档(前层是最新修改的)。
#[derive(Clone, PartialEq)]
pub(crate) struct FolderDoc {
    pub(crate) path: PathBuf,
    /// 显示名(file_stem;前纸标题)。
    pub(crate) title: String,
}

/// 收集文件夹卡的纸源:递归目录(mtime 新→旧;≤32 目录、深 ≤8、≤512 文件,§3.1),
/// 只收所选格式文档;按扫描代次缓存,不逐帧 stat。
pub(crate) fn collect_folder_docs(app: &mut App, dir: &Path) -> Vec<FolderDoc> {
    if let Some((epoch, docs)) = app.folder_docs.get(dir)
        && *epoch == app.scan_epoch
    {
        return docs.clone();
    }
    let formats = app.config.display.library.formats.clone();
    let docs = folder_docs_from_walk(dir, &formats);
    app.folder_docs
        .insert(dir.to_owned(), (app.scan_epoch, docs.clone()));
    docs
}

/// 目录纸源的纯收集（walk + mtime 新→旧 + 前 3 份）：同步路径与后台重建共用
/// 一份实现（审计 16·20，消除两份人肉同步拷贝）。
pub(crate) fn folder_docs_from_walk(dir: &Path, formats: &[ContentFormat]) -> Vec<FolderDoc> {
    if formats.is_empty() {
        return Vec::new();
    }
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut dirs_left = 32usize;
    walk_selected_files(dir, 0, &mut dirs_left, &mut files, formats);
    files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    files
        .into_iter()
        .take(3)
        .map(|(_, path)| FolderDoc {
            title: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("")
                .to_owned(),
            path,
        })
        .collect()
}

/// 深度优先收集目录下所选格式文件(带 mtime);目录数 / 文件数 / 深度三重上限。
pub(crate) fn walk_selected_files(
    dir: &Path,
    depth: usize,
    dirs_left: &mut usize,
    files: &mut Vec<(SystemTime, PathBuf)>,
    formats: &[ContentFormat],
) {
    if depth > 8 || files.len() >= 512 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= 512 {
            return;
        }
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if *dirs_left == 0 {
                continue;
            }
            *dirs_left -= 1;
            walk_selected_files(&path, depth + 1, dirs_left, files, formats);
        } else if crate::workspace::filter::is_selected(&path, formats)
            && let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
        {
            files.push((modified, path));
        }
    }
}

/// 当前目录的直接子项(从扫描树摘出;目录在前)。
pub(crate) fn entries_for(app: &App) -> Vec<GalleryEntry> {
    match current_dir(app) {
        Some(dir) => entries_under(app, &dir).unwrap_or_default(),
        None => Vec::new(),
    }
}

/// 指定目录的直接子项(目录在前)。返回 `None` = 扫描树里没有这个目录
/// (面包屑返回转场的锚点定位用,定位不出就回退主区中心)。
/// 读过滤后的可见树;调用方先经 `workspace::filter::ensure_visible`。
pub(crate) fn entries_under(app: &App, dir: &Path) -> Option<Vec<GalleryEntry>> {
    for (root, outcome) in &app.visibility.visible {
        // 宫格根 = 工作区根:扫描树的顶层就是它的子项。
        if same_path(root, dir) {
            let mut items: Vec<GalleryEntry> =
                outcome.entries.iter().map(GalleryEntry::from).collect();
            items.sort_by_key(|entry| !matches!(entry.kind, Kind::Directory));
            return Some(items);
        }
        if let Some(children) = subtree_for(&outcome.entries, dir) {
            let mut items: Vec<GalleryEntry> = children.iter().map(GalleryEntry::from).collect();
            items.sort_by_key(|entry| !matches!(entry.kind, Kind::Directory));
            return Some(items);
        }
    }
    None
}

/// 路径同一性:先比精确写法,再比归一写法(去 `\\?\` 前缀 + ASCII 大小写折叠),
/// 最后才兜底 `canonicalize`(解析 symlink / subst 等文件系统层差异)。
///
/// 参与比较的路径(扫描树、宫格栈、工作区根)都源自同一次扫描或启动时
/// canonicalize 归一的工作区根,写法差异只剩前缀与大小写——归一比较即命中,
/// 不再为每个条目做两次文件系统调用(面包屑按住返回时每帧全树扫描,原来
/// 每条目两次 `canonicalize` 会周期性卡顿)。非 ASCII 字节按 UTF-8 序列精确
/// 比较,不会把两个不同的非 ASCII 名字判成同一目录。
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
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
/// [`same_path`] 的完整语义兜底扫一遍(同目录不同写法的边缘场景,结果与
/// 旧实现一致)。不做「每条目失败即 canonicalize」——树里没有 `dir` 时
/// 那等于对全树做文件系统风暴。
pub(crate) fn subtree_for<'a>(entries: &'a [Entry], dir: &Path) -> Option<&'a Vec<Entry>> {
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

/// 抓一张卡的数据;文件夹卡取最新文档做前纸(mtime 新→旧,§3.1)。
pub(crate) fn card_data(app: &mut App, entry: &GalleryEntry) -> Card {
    let (dir, count, papers) = match entry.kind {
        Kind::Directory => {
            let papers = collect_folder_docs(app, &entry.path);
            (true, entry.child_count, papers)
        }
        Kind::File => (false, 0, Vec::new()),
    };
    let count_label = t!("workspace-gallery-item-count", count = count).to_string();
    Card {
        path: entry.path.clone(),
        dir,
        name: display_name(entry),
        count_label,
        papers,
    }
}

/// 卡片显示名:Markdown 文件去掉 `.md`,目录原样。
pub(crate) fn display_name(entry: &GalleryEntry) -> String {
    match entry.kind {
        Kind::File => crate::workspace::markdown_stem(&entry.name).to_owned(),
        Kind::Directory => entry.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_path_matches_case_and_prefix_variants_without_io() {
        // 大小写与 `\\?\` 前缀差异在写法归一层命中(不进文件系统)。
        assert!(same_path(
            Path::new(r"F:\Docs\notes"),
            Path::new(r"f:\docs\notes")
        ));
        assert!(same_path(
            Path::new(r"\\?\F:\Docs\notes"),
            Path::new(r"F:\Docs\notes")
        ));
        // 非 ASCII 名字按字节精确比较:不同名字写法归一不判等。
        // (same_path 对双方都不存在的路径会按 canonicalize 兜底判等,属旧语义。)
        assert!(!same_spelling(Path::new("D:\\资料"), Path::new("D:\\文档")));
        assert!(same_spelling(
            Path::new("D:\\资料\\笔记"),
            Path::new("d:\\资料\\笔记")
        ));
    }

    #[test]
    fn subtree_finds_nested_dir_by_normalized_spelling() {
        // 真实目录:兜底语义里「双方都不存在的路径」按 canonicalize 双 Err 判等,
        // 内存假路径会污染断言;扫描树里的路径必须真实存在。
        let root = std::env::temp_dir().join(format!(
            "aimio-subtree-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("guide").join("deep")).expect("temp tree");
        let tree = crate::workspace::scan(&root).entries;
        // 大小写不同写法的子目录也能在快速路径命中。
        let lower = PathBuf::from(root.to_string_lossy().to_lowercase()).join("guide");
        assert!(subtree_for(&tree, &lower).is_some());
        // 不存在的目录返回 None(旧语义)。
        assert!(subtree_for(&tree, &root.join("elsewhere")).is_none());
        std::fs::remove_dir_all(&root).ok();
    }
}

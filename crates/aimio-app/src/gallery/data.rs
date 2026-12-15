//! 宫格数据层:卡片模型、扫描树查找、目录纸源收集、文本缩略解析、快照状态。
//!
//! 数值与行为规格见 [gallery-cards.md](docs/design/ui/gallery-cards.md)(§3.1 纸源、
//! PREVIEW_LINES 缩略);渲染在 `gallery.rs`(网格)与 `gallery/card.rs`(卡片)。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aimio_i18n::{fill, tr};

use crate::app::App;
use crate::workspace::{Entry, Kind};

/// 缩略最多抓几行非空正文。
pub(crate) const PREVIEW_LINES: usize = 24;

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

/// 卡片列表刷新间隔：文件内容变化不必每帧 stat，1 秒一次足够。
const CARD_REFRESH_SECS: f64 = 1.0;

/// 取当前目录的卡片；命中缓存直接复用，避免每帧 stat 与重建。
pub(crate) fn cards_for(app: &mut App, now: f64) -> Vec<Card> {
    let dir = current_dir(app);
    let fresh = match &app.gallery_cards {
        Some((cached_dir, epoch, locale, built_at, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == app.locale
                && now - *built_at < CARD_REFRESH_SECS
        }
        None => false,
    };
    if fresh {
        return app
            .gallery_cards
            .take()
            .map(|(_, _, _, _, cards)| cards)
            .unwrap_or_default();
    }
    app.gallery_cards = None;
    let entries = entries_for(app);
    entries.iter().map(|entry| card_data(app, entry)).collect()
}

/// 渲染完成后把卡片放回缓存（目录 / 扫描代次 / 语言 / 构建时刻）。
pub(crate) fn store_cards(app: &mut App, cards: Vec<Card>, now: f64) {
    if let Some(dir) = current_dir(app) {
        app.gallery_cards = Some((dir, app.scan_epoch, app.locale, now, cards));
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
}

/// 克隆当前宫格页的窄渲染状态(转场快照用;gallery-cards §7.1)。
pub(crate) fn snapshot_state(app: &mut App, main_width: f32) -> SnapshotState {
    let cards: Vec<Card> = entries_for(app)
        .iter()
        .map(|entry| card_data(app, entry))
        .collect();
    SnapshotState {
        cards,
        body: (main_width - crate::gallery::ROW_PAD * 2.).max(160.),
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
    /// 正文缩略行(文件夹卡取前纸的,文档卡取自己的)。
    pub(crate) lines: Vec<PreviewLine>,
}

/// 文件夹卡的纸源:目录内最新的一批文档(前层是最新修改的)。
#[derive(Clone, PartialEq)]
pub(crate) struct FolderDoc {
    pub(crate) path: PathBuf,
    /// 显示名(file_stem;前纸标题)。
    pub(crate) title: String,
}

/// 收集文件夹卡的纸源:递归目录(mtime 新→旧;≤32 目录、深 ≤8、≤512 文件,§3.1),
/// 只收 Markdown;按扫描代次缓存,不逐帧 stat。
pub(crate) fn collect_folder_docs(app: &mut App, dir: &Path) -> Vec<FolderDoc> {
    if let Some((epoch, docs)) = app.folder_docs.get(dir)
        && *epoch == app.scan_epoch
    {
        return docs.clone();
    }
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut dirs_left = 32usize;
    walk_md_files(dir, 0, &mut dirs_left, &mut files);
    files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let docs: Vec<FolderDoc> = files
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
        .collect();
    app.folder_docs
        .insert(dir.to_owned(), (app.scan_epoch, docs.clone()));
    docs
}

/// 深度优先收集目录下的 `.md` 文件(带 mtime);目录数 / 文件数 / 深度三重上限。
pub(crate) fn walk_md_files(
    dir: &Path,
    depth: usize,
    dirs_left: &mut usize,
    files: &mut Vec<(SystemTime, PathBuf)>,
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
            walk_md_files(&path, depth + 1, dirs_left, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("md")
            && let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
        {
            files.push((modified, path));
        }
    }
}

/// 缩略行:块类型决定字重 / 缩进 / 装饰。
#[derive(Clone, PartialEq)]
pub(crate) struct PreviewLine {
    pub(crate) kind: LineKind,
    pub(crate) text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    Heading,
    Bullet,
    Quote,
    Code,
    Text,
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
pub(crate) fn entries_under(app: &App, dir: &Path) -> Option<Vec<GalleryEntry>> {
    for (root, outcome) in &app.scanned {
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
    // 前纸 = 最新文档;文档卡前纸 = 自己。
    let front = papers
        .first()
        .map(|doc| doc.path.clone())
        .or_else(|| matches!(entry.kind, Kind::File).then(|| entry.path.clone()));
    let lines = front
        .as_deref()
        .map(|path| cached_preview(app, path))
        .unwrap_or_default();
    let count_label = fill(
        tr(app.locale, aimio_i18n::Text::GalleryItemCount),
        &[("count", &count.to_string())],
    );
    Card {
        path: entry.path.clone(),
        dir,
        name: display_name(entry),
        count_label,
        papers,
        lines,
    }
}

/// 卡片显示名:Markdown 文件去掉 `.md`,目录原样。
pub(crate) fn display_name(entry: &GalleryEntry) -> String {
    match entry.kind {
        Kind::File => entry
            .name
            .strip_suffix(".md")
            .unwrap_or(&entry.name)
            .to_owned(),
        Kind::Directory => entry.name.clone(),
    }
}

/// 读卡片缩略行;mtime 未变时复用缓存(宫格每帧只读新文件)。
pub(crate) fn cached_preview(app: &mut App, path: &Path) -> Vec<PreviewLine> {
    let modified: Option<SystemTime> = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    if let Some((stamp, lines)) = app.gallery_previews.get(path)
        && *stamp == modified
    {
        return lines.clone();
    }
    let lines = read_preview(path);
    app.gallery_previews
        .insert(path.to_owned(), (modified, lines.clone()));
    lines
}

/// 目录栈变化后回收不再会被消费的卡片缓存(`gallery_previews` / `folder_docs`
/// 原来跨目录切换只增不减,长期驻内存)。
///
/// 保留当前栈链(当前目录 + 祖先,面包屑返回常用)子树内的条目。转场不受影响:
/// 旧画面在栈变化**前**(旧目录还是栈顶)由帧首捕获,新画面用新栈顶,捕获时
/// 两者的数据都在链上;被截断分支的缓存等再次进入时按 mtime / 代次现算。
pub(crate) fn prune_offscreen_caches(app: &mut App) {
    let on_chain = |path: &Path| app.gallery_stack.iter().any(|top| path.starts_with(top));
    app.gallery_previews.retain(|path, _| on_chain(path));
    // 纸源键 = 曾经的栈顶目录的直接子目录,恒在某次栈顶的子树内。
    app.folder_docs.retain(|dir, _| on_chain(dir));
}

/// 文件头 4KB 里的缩略行:按块类型保留层级(标题 / 列表 / 引用 / 代码 / 正文)。
pub(crate) fn read_preview(path: &Path) -> Vec<PreviewLine> {
    use std::io::Read;

    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut buffer = [0u8; 4096];
    let Ok(read) = file.read(&mut buffer) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&buffer[..read]);
    let mut raw: Vec<&str> = text.split('\n').collect();
    if read == buffer.len() {
        // 末尾可能是半个 UTF-8 字符,丢掉。
        raw.pop();
    }
    let mut out = Vec::new();
    let mut fenced = false;
    for line in raw {
        if out.len() >= PREVIEW_LINES {
            break;
        }
        let line = line.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            if !line.is_empty() {
                out.push(PreviewLine {
                    kind: LineKind::Code,
                    text: clip(line),
                });
            }
            continue;
        }
        if let Some(parsed) = parse_line(line) {
            out.push(parsed);
        }
    }
    out
}

/// 一行的块类型。
pub(crate) fn parse_line(line: &str) -> Option<PreviewLine> {
    if line.is_empty() || line.starts_with("---") || line.starts_with("***") {
        return None;
    }
    if let Some(rest) = line.strip_prefix('#') {
        let text = clip(rest.trim_start_matches('#'));
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Heading,
            text,
        });
    }
    if let Some(rest) = line.strip_prefix('>') {
        let text = clip(rest);
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Quote,
            text,
        });
    }
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some(PreviewLine {
                kind: LineKind::Bullet,
                text: clip(rest),
            });
        }
    }
    // 有序列表:1. / 1)
    if let Some(dot) = line.find(['.', ')'])
        && dot > 0
        && dot <= 3
        && line[..dot].chars().all(|c| c.is_ascii_digit())
    {
        let text = clip(line[dot + 1..].trim_start());
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Bullet,
            text,
        });
    }
    // 表格行:竖向拼成一排字段。
    if line.starts_with('|') {
        let cells: Vec<&str> = line
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty() && !cell.chars().all(|c| c == '-'))
            .collect();
        if !cells.is_empty() {
            return Some(PreviewLine {
                kind: LineKind::Text,
                text: clip(&cells.join(" · ")),
            });
        }
    }
    Some(PreviewLine {
        kind: LineKind::Text,
        text: clip(line),
    })
}

/// 去掉行内标记,超长截断。
pub(crate) fn clip(text: &str) -> String {
    let inline = text
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "")
        .replace("![", "")
        .replace("](", " ");
    inline
        .chars()
        .take(60)
        .collect::<String>()
        .trim()
        .to_owned()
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

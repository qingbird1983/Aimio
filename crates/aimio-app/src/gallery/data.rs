//! 宫格数据层:卡片模型、扫描树查找、目录纸源收集、转场快照状态。
//!
//! 数值与行为规格见 [gallery-cards.md](docs/design/ui/gallery-cards.md)(§3.1 纸源);
//! 缩略内容由 `gallery/thumb/` 模块以正文同管线实时矢量绘制(Phase-7,旧文本缩略已移除);
//! 渲染在 `gallery.rs`(网格)与 `gallery/card.rs`(卡片)。
//! Phase-16:排序规则对宫格与列表共用(经 `aimio-gallery::entries_under_sorted`)。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aimio_config::{GallerySort, GallerySortField, GallerySortOrder, GalleryView};
use aimio_gallery::{SortField, SortOrder, SortSpec};

use crate::app::App;
use crate::workspace::Kind;

// 卡片模型、扫描树查找与目录纸源装配在 `aimio-gallery`；此处重导出并保留 App 数据入口。
pub(crate) use aimio_gallery::{Card, GalleryEntry, card_data, same_path};

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
pub(crate) fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 配置排序 → 共用排序规则。
pub(crate) fn to_sort_spec(sort: GallerySort) -> SortSpec {
    SortSpec {
        field: match sort.field {
            GallerySortField::Title => SortField::Title,
            GallerySortField::Created => SortField::Created,
            GallerySortField::Modified => SortField::Modified,
            GallerySortField::Accessed => SortField::Accessed,
        },
        order: match sort.order {
            GallerySortOrder::Asc => SortOrder::Asc,
            GallerySortOrder::Desc => SortOrder::Desc,
        },
        folders_first: sort.folders_first,
    }
}

/// 当前目录生效的排序（每目录覆盖优先，否则全局）。
pub(crate) fn effective_sort(app: &App) -> (GallerySort, bool) {
    match current_dir(app) {
        Some(dir) => app.config.gallery.sort_for(&dir),
        None => (app.config.gallery.sort, false),
    }
}

/// 当前目录生效排序对应的共用排序规则。
pub(crate) fn sort_spec(app: &App) -> SortSpec {
    to_sort_spec(effective_sort(app).0)
}

/// 当前视图是否列表。
pub(crate) fn is_list(app: &App) -> bool {
    app.config.gallery.view == GalleryView::List
}

/// 应用内最近打开时间索引（归一化路径 → Unix 秒）。
pub(crate) fn recent_map(app: &App) -> BTreeMap<String, u64> {
    app.config
        .recent
        .iter()
        .map(|item| {
            (
                aimio_config::folder_key(Path::new(&item.path)),
                item.opened_at,
            )
        })
        .collect()
}

/// 渲染完成后把卡片放回缓存（目录 / 扫描代次 / 语言 / 生效排序）。
pub(crate) fn store_cards(app: &mut App, cards: Vec<Card>) {
    if let Some(dir) = current_dir(app) {
        let sort = sort_spec(app);
        app.gallery_cards = Some((dir, app.scan_epoch, aimio_i18n::locale(), sort, cards));
    }
}

/// 渲染完成后把列表行放回缓存（目录 / 扫描代次 / 语言 / 生效排序）。
pub(crate) fn store_rows(app: &mut App, rows: Vec<aimio_gallery::ListRow>) {
    if let Some(dir) = current_dir(app) {
        let sort = sort_spec(app);
        app.gallery_rows = Some((dir, app.scan_epoch, aimio_i18n::locale(), sort, rows));
    }
}

/// 转场快照的窄渲染状态(帧首从 App 克隆;gallery-cards §7.1)。
/// Clone 是必须的:离屏 Context 首帧 relayout 会跑多个 pass,每个 pass 都要
/// 读到同一份状态(此前 take 式读取让最后一 pass 拿到空,快照整张白)。
#[derive(Clone)]
pub(crate) struct SnapshotState {
    pub(crate) cards: Vec<Card>,
    /// 列表视图快照行（列表模式时 cards 为空）。
    pub(crate) rows: Vec<aimio_gallery::ListRow>,
    pub(crate) list: bool,
    /// 列表快照表头排序箭头。
    pub(crate) sort: SortSpec,
    /// 主区可用宽（宫格 = 主区宽 − 行级左右边距；列表 = 主区整宽）。
    pub(crate) body: f32,
    /// 矢量缩略参数（快照与实时页同口径）。
    pub(crate) thumb: crate::gallery::thumb::ThumbParams,
    /// 主区可见高度：快照只绘制到视口底，视口外卡片不参与缩略渲染。
    pub(crate) main_h: f32,
    /// 主画面帧时钟与动效开关（缩略淡入进度与主画面一致）。
    pub(crate) now: std::time::Duration,
    pub(crate) animate: bool,
}

/// 克隆当前宫格页的窄渲染状态(转场快照用;gallery-cards §7.1)。
pub(crate) fn snapshot_state(
    app: &mut App,
    main_size: (f32, f32),
    thumb: crate::gallery::thumb::ThumbParams,
    now: std::time::Duration,
) -> SnapshotState {
    crate::workspace::filter::ensure_visible(app);
    let animate = !app.config.reduce_motion;
    if is_list(app) {
        let rows = crate::gallery::rebuild::rows_for(app);
        let sort = sort_spec(app);
        let visible_rows = (main_size.1 / crate::gallery::list::ROW_HEIGHT).ceil() as usize + 1;
        let take = visible_rows.min(rows.len());
        return SnapshotState {
            cards: Vec::new(),
            rows: rows[..take].to_vec(),
            list: true,
            sort,
            body: main_size.0,
            thumb,
            main_h: main_size.1,
            now,
            animate,
        };
    }
    let sort = sort_spec(app);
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
    let cards: Vec<Card> = entries[..take].iter().map(card_data).collect();
    SnapshotState {
        cards,
        rows: Vec::new(),
        list: false,
        sort,
        body,
        thumb,
        main_h: main_size.1,
        now,
        animate,
    }
}

/// 当前目录的直接子项(从扫描树摘出;按当前生效排序)。
pub(crate) fn entries_for(app: &App) -> Vec<GalleryEntry> {
    match current_dir(app) {
        Some(dir) => entries_under(app, &dir).unwrap_or_default(),
        None => Vec::new(),
    }
}

/// 指定目录的直接子项(按当前生效排序)。返回 `None` = 扫描树里没有这个目录
/// (面包屑返回转场的锚点定位用,定位不出就回退主区中心)。
/// 读过滤后的可见树;调用方先经 `workspace::filter::ensure_visible`。
pub(crate) fn entries_under(app: &App, dir: &Path) -> Option<Vec<GalleryEntry>> {
    let recent = recent_map(app);
    let folder_accessed = &app.config.gallery.folder_accessed;
    let lookup = |path: &Path| {
        let key = aimio_config::folder_key(path);
        recent
            .get(&key)
            .or_else(|| folder_accessed.get(&key))
            .copied()
    };
    let (sort, _) = app.config.gallery.sort_for(dir);
    aimio_gallery::entries_under_sorted(&app.visibility.visible, dir, to_sort_spec(sort), &lookup)
}

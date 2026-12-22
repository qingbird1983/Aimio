//! 宫格数据层:卡片模型、扫描树查找、目录纸源收集、转场快照状态。
//!
//! 数值与行为规格见 [gallery-cards.md](docs/design/ui/gallery-cards.md)(§3.1 纸源);
//! 缩略内容由 `gallery/thumb/` 模块以正文同管线实时矢量绘制(Phase-7,旧文本缩略已移除);
//! 渲染在 `gallery.rs`(网格)与 `gallery/card.rs`(卡片)。

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace::Kind;

// 卡片模型、扫描树查找与目录纸源装配在 `aimio-gallery`；此处重导出并保留 App 数据入口。
pub(crate) use aimio_gallery::{Card, GalleryEntry, card_data, same_path};

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
pub(crate) fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 渲染完成后把卡片放回缓存（目录 / 扫描代次 / 语言）。
pub(crate) fn store_cards(app: &mut App, cards: Vec<Card>) {
    if let Some(dir) = current_dir(app) {
        app.gallery_cards = Some((dir, app.scan_epoch, aimio_i18n::locale(), cards));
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
    let animate = !app.config.reduce_motion;
    let cards: Vec<Card> = entries[..take].iter().map(card_data).collect();
    SnapshotState {
        cards,
        body,
        thumb,
        main_h: main_size.1,
        now,
        animate,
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
    aimio_gallery::entries_under(&app.visibility.visible, dir)
}

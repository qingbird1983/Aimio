//! 宫格数据层:卡片模型、扫描树查找、目录纸源收集、转场快照状态。
//!
//! 数值与行为规格见 [gallery-cards.md](docs/design/ui/gallery-cards.md)(§3.1 纸源);
//! 缩略内容由 `gallery/thumb/` 模块以正文同管线实时矢量绘制(Phase-7,旧文本缩略已移除);
//! 渲染在 `gallery.rs`(网格)与 `gallery/card.rs`(卡片)。
//! Phase-16:排序规则对宫格与列表共用(经 `aimio-gallery::entries_from_listing` 与共用排序)。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aimio_config::{GallerySort, GalleryView};
use aimio_gallery::SortSpec;

use crate::app::{ActiveSurface, App};
use crate::workspace::Kind;

// 卡片模型、扫描树查找与目录纸源装配在 `aimio-gallery`；此处重导出并保留 App 数据入口。
pub(crate) use aimio_gallery::{Card, GalleryEntry, card_data, same_path};

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
pub(crate) fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

pub(crate) use aimio_gallery::to_sort_spec;

/// 当前目录生效的排序（规则真源在 aimio-gallery；此处仅取当前目录与配置）。
pub(crate) fn effective_sort(app: &App) -> (GallerySort, bool) {
    aimio_gallery::effective_sort(current_dir(app).as_deref(), &app.config.gallery)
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

/// recent / folder_accessed 变更后使卡片与行缓存失效。
///
/// 缓存键不含 recent 状态（审计 28·2）：打开文档 / 进目录更新访问记录后必须显式失效，
/// 否则「最近访问」排序在「打开 → 返回」主流程下不更新。导航是低频操作，重建一次可接受。
pub(crate) fn invalidate_recent_cache(app: &mut App) {
    app.gallery_cards = None;
    app.gallery_rows = None;
    app.gallery_roots = None;
}

/// 资料库根视图生效排序：全局排序设置（根视图无目录级覆盖；Q-187）。
pub(crate) fn roots_sort(app: &App) -> SortSpec {
    to_sort_spec(app.config.gallery.sort)
}

/// 首帧后台摘要的短暂等待上限：本地盘每工作区根一层 `read_dir` 通常 <5ms，等效同步；
/// 映射盘/SMB 断连最多阻塞这么久后放手骨架先行，后台完成回填（审计 35·14）。
/// 上限不超过一帧预算 16.7ms（审计 43·26：100ms 等于每次固定丢 6 帧起步）。
const ROOTS_SYNC_WAIT: std::time::Duration = std::time::Duration::from_millis(16);

/// 资料库根视图的工作区条目（Q-187；已按全局排序排好）。
///
/// 只读每个工作区根的直接层轻摘要（直接项数 + 直接文档前纸），不进入子目录、不加载
/// 子目录摘要；缓存键 = (扫描代次, 语言, 排序)。摘要读盘后台化（审计 35·14）：
/// 每工作区根一层 `read_dir`，映射盘/SMB 断连时可能阻塞数秒；本地盘首帧短暂等待
/// 结果等效同步，慢盘超时后先渲染骨架、后台完成回填并唤醒重绘。
pub(crate) fn roots_entries(app: &mut App) -> Vec<GalleryEntry> {
    let epoch = app.scan_epoch;
    let locale = aimio_i18n::locale();
    let sort = roots_sort(app);
    if let Some(entries) = cached_roots_entries(app, epoch, locale, sort) {
        return entries;
    }
    if app.roots_load.is_none() {
        spawn_roots_load(app, epoch, locale, sort);
        // 发起后首帧短暂等待：本地盘等效同步；慢盘超时后骨架先行。
        wait_roots_load(app, epoch, locale, sort);
    } else {
        // 在途：不阻塞，只收割。
        harvest_roots_load(app, epoch, locale, sort);
    }
    cached_roots_entries(app, epoch, locale, sort).unwrap_or_default()
}

/// 根视图卡片排序顺序（只读缓存；面包屑退场锚点等只读场景用，定位不出回退主区中心）。
pub(crate) fn roots_order_entries(app: &App) -> Vec<GalleryEntry> {
    let sort = roots_sort(app);
    if let Some((epoch, locale, cached_sort, entries)) = app.gallery_roots.as_ref()
        && *epoch == app.scan_epoch
        && *locale == aimio_i18n::locale()
        && *cached_sort == sort
    {
        return entries.clone();
    }
    Vec::new()
}

fn cached_roots_entries(
    app: &App,
    epoch: u64,
    locale: aimio_i18n::Locale,
    sort: SortSpec,
) -> Option<Vec<GalleryEntry>> {
    app.gallery_roots
        .as_ref()
        .filter(|(cached_epoch, cached_locale, cached_sort, _)| {
            *cached_epoch == epoch && *cached_locale == locale && *cached_sort == sort
        })
        .map(|(_, _, _, entries)| entries.clone())
}

/// 后台读每工作区根摘要并装配成排序条目（纯计算；读盘全在线程内）。
fn spawn_roots_load(app: &mut App, epoch: u64, locale: aimio_i18n::Locale, sort: SortSpec) {
    if app.config.display.library.formats.is_empty() || app.workspaces.is_empty() {
        // 无格式选中/无工作区：结果恒空，缓存住避免每帧重算。
        app.gallery_roots = Some((epoch, locale, sort, Vec::new()));
        return;
    }
    let workspaces = app.workspaces.clone();
    let formats = app.config.display.library.formats.clone();
    let recent = recent_map(app);
    let folder_accessed: std::collections::BTreeMap<String, u64> =
        app.config.gallery.folder_accessed.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    app.roots_load = Some(rx);
    let waker = app.ui_waker.clone();
    std::thread::spawn(move || {
        let summaries: std::collections::HashMap<PathBuf, aimio_workspace::RootSummary> =
            workspaces
                .iter()
                .map(|root| (root.clone(), aimio_workspace::read_root_summary(root)))
                .collect();
        let lookup = |path: &Path| {
            let key = aimio_config::folder_key(path);
            recent
                .get(&key)
                .or_else(|| folder_accessed.get(&key))
                .copied()
        };
        let entries = aimio_gallery::workspace_entries_from_root_summaries(
            &workspaces,
            &summaries,
            sort,
            &lookup,
            &formats,
        );
        let _ = tx.send((epoch, locale, sort, entries));
        if let Some(waker) = waker {
            waker.wake();
        }
    });
}

/// 后台结果落地成缓存（键与当前代次匹配才生效）。
fn land_roots_load(
    app: &mut App,
    epoch: u64,
    locale: aimio_i18n::Locale,
    sort: SortSpec,
    entries: Vec<GalleryEntry>,
) {
    app.roots_load = None;
    if app.scan_epoch == epoch {
        app.gallery_roots = Some((epoch, locale, sort, entries));
    }
}

/// 发起后的首帧短暂等待（本地盘等效同步；慢盘超时骨架先行）。
fn wait_roots_load(app: &mut App, epoch: u64, locale: aimio_i18n::Locale, sort: SortSpec) {
    if cached_roots_entries(app, epoch, locale, sort).is_some() {
        return;
    }
    let Some(rx) = app.roots_load.as_ref() else {
        return;
    };
    let deadline = std::time::Instant::now() + ROOTS_SYNC_WAIT;
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    match rx.recv_timeout(remaining) {
        Ok((loaded_epoch, loaded_locale, loaded_sort, entries)) => {
            if loaded_epoch == epoch && loaded_locale == locale && loaded_sort == sort {
                land_roots_load(app, epoch, locale, sort, entries);
            } else {
                app.roots_load = None;
            }
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            app.roots_load = None;
        }
    }
}

/// 在途结果的每帧收割（不阻塞；下一帧重绘由线程 wake 保证）。
fn harvest_roots_load(app: &mut App, epoch: u64, locale: aimio_i18n::Locale, sort: SortSpec) {
    let Some(rx) = app.roots_load.as_ref() else {
        return;
    };
    match rx.try_recv() {
        Ok((loaded_epoch, loaded_locale, loaded_sort, entries)) => {
            if loaded_epoch == epoch && loaded_locale == locale && loaded_sort == sort {
                land_roots_load(app, epoch, locale, sort, entries);
            } else {
                app.roots_load = None;
            }
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.roots_load = None;
        }
    }
}

/// 资料库根视图是否在等待后台根摘要（超时后的骨架态；有别于真正的空库）。
pub(crate) fn roots_loading(app: &App) -> bool {
    if app.roots_load.is_none()
        || app.config.display.library.formats.is_empty()
        || app.workspaces.is_empty()
    {
        return false;
    }
    cached_roots_entries(app, app.scan_epoch, aimio_i18n::locale(), roots_sort(app)).is_none()
}

/// 当前目录两层视图是否仍在后台加载（100ms 等待超时后渲染骨架而非空目录）。
pub(crate) fn dir_loading(app: &App) -> bool {
    let Some(dir) = current_dir(app) else {
        return false;
    };
    let plain = crate::workspace::plain(&dir);
    if app.dir_cache.contains_key(&dir) || app.dir_cache.contains_key(&plain) {
        return false;
    }
    app.dir_load.as_ref().is_some_and(|inflight| {
        inflight.pending.contains_key(&plain) || inflight.pending.contains_key(&dir)
    })
}

/// 资料库根视图的工作区文件夹卡片（现有 `card_data` 从已排序条目派生）。
pub(crate) fn roots_cards(app: &mut App) -> Vec<Card> {
    roots_entries(app).iter().map(card_data).collect()
}

/// 资料库根视图的工作区列表行（现有 `list_rows` 从已排序条目派生）。
pub(crate) fn roots_rows(app: &mut App) -> Vec<aimio_gallery::ListRow> {
    aimio_gallery::list_rows(&roots_entries(app))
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
    /// 列表快照的窗内滚动偏移（当前滚动 − 首行之前的整行高；审计 28·5）。
    pub(crate) scroll_off: f32,
}

/// 宫格快照窗口 `(start, take)`：首行被钳到末行之后且条目数不整除列数时，
/// `first_row * cols` 会越过条目总数；start 必须钳到 len，避免 `len - start` 下溢。
fn grid_window(
    entries_len: usize,
    cols: usize,
    first_row: usize,
    visible_rows: usize,
) -> (usize, usize) {
    let start = (first_row * cols).min(entries_len);
    let take = (visible_rows * cols).min(entries_len - start);
    (start, take)
}

/// 克隆当前宫格/列表页的窄渲染状态(转场快照用;gallery-cards §7.1)。
/// 资料库根视图与工作区同口径:当前是列表就取列表行,是宫格才取卡片。
pub(crate) fn snapshot_state(
    app: &mut App,
    main_size: (f32, f32),
    thumb: crate::gallery::thumb::ThumbParams,
    now: std::time::Duration,
) -> SnapshotState {
    let animate = !app.config.reduce_motion;
    let at_roots = app.active_surface() == ActiveSurface::LibraryRoots;
    if !at_roots && let Some(dir) = current_dir(app) {
        crate::workspace::sidebar::ensure_dir_loaded(app, &dir);
    }
    let sort = if at_roots {
        roots_sort(app)
    } else {
        sort_spec(app)
    };
    if is_list(app) {
        let rows = if at_roots {
            roots_rows(app)
        } else {
            crate::gallery::rebuild::rows_for(app)
        };
        let visible_rows = (main_size.1 / crate::gallery::list::ROW_HEIGHT).ceil() as usize + 1;
        // 快照带滚动窗口：从当前滚动位置对应的首行起取一屏，渲染时减去窗内偏移
        // （审计 28·5——滚动到中部后导航，旧画面不再跳回列表顶部）。
        let scroll = app.gallery_scroll.max(0.);
        let first = ((scroll / crate::gallery::list::ROW_HEIGHT).floor() as usize).min(rows.len());
        let take = visible_rows.min(rows.len() - first);
        let scroll_off = scroll - first as f32 * crate::gallery::list::ROW_HEIGHT;
        return SnapshotState {
            cards: Vec::new(),
            rows: rows[first..first + take].to_vec(),
            list: true,
            sort,
            body: main_size.0,
            thumb,
            main_h: main_size.1,
            now,
            animate,
            scroll_off,
        };
    }
    let body = (main_size.0 - crate::gallery::ROW_PAD * 2.).max(160.);
    let entries = if at_roots {
        roots_entries(app)
    } else {
        entries_for(app)
    };
    let has_folders = entries
        .iter()
        .any(|entry| matches!(entry.kind, Kind::Directory));
    // 快照只绘制到视口底（render_grid 的 viewport 裁剪同口径），收集同样只取
    // 首屏 + 一行余量——千项目录不再整份克隆、每个离屏 pass 再克隆一次
    // （审计 16·14）。
    let grid = crate::gallery::grid::grid_geometry(body, has_folders);
    let row_stride = (grid.row_h + grid.gap).max(1.);
    let scroll = app.gallery_scroll.max(0.);
    let row_count = entries.len().div_ceil(grid.cols);
    let first_row = (((scroll - crate::gallery::GRID_PAD_Y).max(0.)) / row_stride).floor() as usize;
    let first_row = first_row.min(row_count);
    let visible_rows = (main_size.1 / row_stride).ceil() as usize + 2;
    let (start, take) = grid_window(entries.len(), grid.cols, first_row, visible_rows);
    let cards: Vec<Card> = entries[start..start + take].iter().map(card_data).collect();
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
        scroll_off: scroll - first_row as f32 * row_stride,
    }
}

/// 当前目录的直接子项（来自按需加载的两层目录视图；按当前生效排序）。
pub(crate) fn entries_for(app: &App) -> Vec<GalleryEntry> {
    match current_dir(app) {
        Some(dir) => entries_under(app, &dir).unwrap_or_default(),
        None => Vec::new(),
    }
}

/// 列表视图当前目录行：直接映射当前目录缓存 `DirListing`（不构造宫格前纸/摘要占位，
/// 不加载文件夹摘要、文档内容或缩略图）。
pub(crate) fn rows_for_listing(app: &App) -> Option<Vec<aimio_gallery::ListRow>> {
    let dir = current_dir(app)?;
    let listing = app.dir_cache.get(&dir).or_else(|| {
        let plain = crate::workspace::plain(&dir);
        app.dir_cache.get(&plain)
    })?;
    let recent = recent_map(app);
    let folder_accessed = &app.config.gallery.folder_accessed;
    let lookup = |path: &Path| {
        let key = aimio_config::folder_key(path);
        recent
            .get(&key)
            .or_else(|| folder_accessed.get(&key))
            .copied()
    };
    let formats = &app.config.display.library.formats;
    let sort = sort_spec(app);
    Some(aimio_gallery::list_rows_from_listing(
        listing, sort, &lookup, formats,
    ))
}

/// 指定目录的直接子项（按当前生效排序）。返回 `None` = 该目录两层视图尚未加载
/// （面包屑返回转场的锚点定位用，定位不出就回退主区中心）。
pub(crate) fn entries_under(app: &App, dir: &Path) -> Option<Vec<GalleryEntry>> {
    let listing = app.dir_cache.get(dir).or_else(|| {
        let plain = crate::workspace::plain(dir);
        app.dir_cache.get(&plain)
    })?;
    let recent = recent_map(app);
    let folder_accessed = &app.config.gallery.folder_accessed;
    let lookup = |path: &Path| {
        let key = aimio_config::folder_key(path);
        recent
            .get(&key)
            .or_else(|| folder_accessed.get(&key))
            .copied()
    };
    let formats = &app.config.display.library.formats;
    if formats.is_empty() {
        return Some(Vec::new());
    }
    let (sort, _) = app.config.gallery.sort_for(dir);
    // 本会话新建目录例外：摘要回填把它们判成空目录跳过的话，卡片"出现几秒后消失"（审计 35·5）。
    let keep: Vec<PathBuf> = app.visibility.keep_dirs.iter().cloned().collect();
    let entries = aimio_gallery::entries_from_listing(
        &listing.dir,
        listing,
        to_sort_spec(sort),
        &lookup,
        &keep,
        formats,
    );
    Some(entries)
}

#[cfg(test)]
mod tests {
    use super::grid_window;

    #[test]
    fn grid_window_clamps_past_last_row_without_underflow() {
        // 5 条、3 列：末行索引 1；first_row 被钳到 row_count=2 时旧式 len - start 会下溢。
        assert_eq!(grid_window(5, 3, 2, 10), (5, 0));
        assert_eq!(grid_window(6, 3, 2, 10), (6, 0));
        assert_eq!(grid_window(5, 3, 1, 10), (3, 2));
        assert_eq!(grid_window(0, 3, 0, 10), (0, 0));
        assert_eq!(grid_window(5, 3, 0, 1), (0, 3));
    }
}

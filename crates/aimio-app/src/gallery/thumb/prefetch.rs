//! 当前目录缩略图按需后台加载（Q-158 / Q-211）。
//!
//! 规则（所有者定稿）：
//! - 只加载宫格视口**可见行 + 向下预加载一行**的卡片缩略图（文件夹卡取前纸、文档卡取自身）；
//!   窗口外卡片不加载/不计算，滚动使新行进入窗口后才在后台按序加载，滚出窗口即释放缓存。
//! - 切目录/离开宫格：`ThumbStore::clear_all` 原地清空文档+辅助缓存并取消在途线程。
//! - 任务列表直接取当前布局窗口（不再为整目录排任务、不在帧内读盘）；文件 mtime 由
//!   `ThumbStore::prune_stale` 节流校验。
//! - 结果流式回传写入 `ThumbStore`（记录就绪帧时钟供淡入）；`BATCH` 控制每批回传数量。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};

use super::state::{ThumbStore, build_thumb_rich, parse_document};

/// 后台线程每批回传的文档数（解析结果由 UI 帧首收割写入缓存）。
const BATCH: usize = 4;
/// 缩略图 SVG 后台预热目标宽度（像素；对齐统一低清档 256 宽）。
const THUMB_SVG_WARM_WIDTH: u32 = super::scale::THUMB_W;
/// 单文档预热 SVG 数量上限（防长文大量图标拖慢预取）。
const MAX_WARM_SVGS: usize = 16;
/// mtime 校验节流（审计 16·14）；校验本身在后台线程做（审计 20·5）。
const STAT_INTERVAL: Duration = Duration::from_secs(1);

pub(super) struct PrefetchedDoc {
    pub(super) path: PathBuf,
    pub(super) modified: Option<SystemTime>,
    /// 后台线程已完成 import；UI 线程只建排版缓存并插入。
    pub(super) rich: Option<(aimio_markdown::document::RichDoc, PathBuf)>,
}

pub(super) enum PrefetchUpdate {
    Batch(Vec<PrefetchedDoc>),
    Done,
}

/// 后台 mtime 校验回传的过期标记：(路径, 校验时的旧 modified)。
type StatMarks = Vec<(PathBuf, Option<SystemTime>)>;

#[derive(Default)]
pub(super) struct PrefetchState {
    pub(super) rx: Option<Receiver<PrefetchUpdate>>,
    pub(super) generation: Arc<AtomicU64>,
    /// 当前目录期望任务（加载窗口：可见行 + 向下预加载一行）。
    pub(super) tasks: Vec<PathBuf>,
    /// 缩略缓存保留缓冲（加载窗口 + 上方一行已加载行）：滚动后回收缓冲外旧行。
    pub(super) keep: Vec<PathBuf>,
    /// 已交给在途线程、尚未落地的路径。
    pub(super) inflight: HashSet<PathBuf>,
    /// 任务列表对应的 (激活目录, scan_epoch)；未计算过为 None。
    pub(super) key: Option<(Option<PathBuf>, u64)>,
    /// 后台 mtime 校验在途结果（只回传变化/消失的 (路径, 旧 modified)）。
    stat_rx: Option<Receiver<StatMarks>>,
    last_stat: Option<Instant>,
}

impl PrefetchState {
    /// 是否有在途预取线程 / 结果通道（测试等待缩略图稳定用）。
    pub(super) fn in_flight(&self) -> bool {
        self.rx.is_some()
    }

    /// 丢弃在途线程并清空任务记录（generation 递增让旧线程自行退出）。
    pub(super) fn cancel(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.rx = None;
        self.inflight.clear();
        self.tasks.clear();
        self.keep.clear();
        self.key = None;
        self.stat_rx = None;
        self.last_stat = None;
    }
}

/// 每帧由 `rebuild::poll_rebuild` 转发：绑定当前目录、收割结果、失效重排、启动缺失任务。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    let now = ui.elapsed();
    let active = active_gallery_dir(app);
    let thumbs = std::rc::Rc::clone(&app.gallery_thumbs);
    let mut store = thumbs.borrow_mut();

    // 1) 目录绑定/解绑：切换目录或离开宫格 → 原地清空全部缓存并取消在途。
    let dir_changed = store.dir != active;
    if dir_changed {
        store.clear_all();
        store.dir = active.clone();
    }

    // 拉宽/拉窄窗口期间保持任务窗口与缩略缓存不动：冻结缩放靠旧基准，逐帧重排任务
    // 会删掉仍在显示的缩略图并反复重启后台线程，导致拖动掉帧（Q-211 回归修复）。
    let resizing = store.is_resizing();
    // 布局目录键必须与当前激活目录一致：切目录首帧布局尚未更新时任务为空，
    // 等本帧 `gallery::render` 重置布局后再从下一帧按新窗口启动（避免旧目录任务残留）。
    let layout_tasks: Vec<PathBuf> = if resizing {
        Vec::new()
    } else if app.gallery_layout.dir() == active.as_deref() {
        app.gallery_layout.thumb_tasks().to_vec()
    } else {
        Vec::new()
    };
    let layout_keep: Vec<PathBuf> = if resizing {
        Vec::new()
    } else if app.gallery_layout.dir() == active.as_deref() {
        app.gallery_layout.thumb_keep().to_vec()
    } else {
        Vec::new()
    };

    // 2) 期望任务列表 = 视口窗口（可见 + 下一行）；窗口/目录/扫描代次变化即更新，
    //    并同步按保留缓冲（加载窗口 + 上方一行）从最远旧行回收缩略缓存。
    let key = (active.clone(), app.scan_epoch);
    let epoch_changed = store.prefetch.key.as_ref() != Some(&key);
    let tasks_changed = !resizing
        && (epoch_changed
            || store.prefetch.tasks != layout_tasks
            || store.prefetch.keep != layout_keep);
    let tasks: Vec<PathBuf> = if tasks_changed {
        let tasks = layout_tasks;
        let keep = if layout_keep.is_empty() {
            tasks.clone()
        } else {
            layout_keep
        };
        store.retain_docs(&keep);
        // 目录/扫描代次变化，或滚动让加载窗口整体移走（新旧窗口无交集；审计 35·13）：
        // 作废在途线程让新窗口立即启动——旧窗口 10-20 个无关文档跑完才轮到新可见行，
        // 「可见优先」失效；连续微滚动（窗口仍有交集）仍让线程自然收尾，避免每帧
        // 取消重启后台解析（下一帧起只收割仍属当前窗口的结果）。
        let window_moved = store.prefetch.rx.is_some()
            && !tasks.is_empty()
            && (epoch_changed || store.prefetch.tasks.iter().all(|old| !tasks.contains(old)));
        if window_moved {
            store.prefetch.cancel();
        }
        store.prefetch.key = Some(key);
        store.prefetch.tasks = tasks.clone();
        store.prefetch.keep = keep;
        tasks
    } else {
        store.prefetch.tasks.clone()
    };

    // 3) 收割后台结果（仅保留仍属当前任务列表的路径）。
    if let Some(rx) = store.prefetch.rx.take() {
        let mut closed = false;
        loop {
            match rx.try_recv() {
                Ok(PrefetchUpdate::Batch(items)) => {
                    for item in items {
                        if store.prefetch.tasks.contains(&item.path) {
                            store.insert_prefetched_rich(item.path, item.modified, item.rich, now);
                        }
                    }
                }
                Ok(PrefetchUpdate::Done) => {
                    closed = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if closed {
            store.prefetch.inflight.clear();
        } else {
            store.prefetch.rx = Some(rx);
        }
    }

    // 4) 后台节流校验已缓存文档 mtime；变化/消失的移除后由缺失检查重新排队（审计 20·5）。
    harvest_stat_checks(&mut store);
    if !resizing {
        schedule_stat_check(&mut store, &tasks, ui.waker());
    }

    // 5) 启动缺失任务（同一时刻只有一个后台线程；目录/扫描代次变更已由 generation 取消旧线程）。
    if !resizing && store.prefetch.rx.is_none() {
        let missing: Vec<PathBuf> = tasks
            .iter()
            .filter(|path| {
                wants_doc_thumb(path)
                    && !store.has_doc(path.as_path())
                    && !store.prefetch.inflight.contains(path.as_path())
            })
            .cloned()
            .collect();
        if !missing.is_empty() {
            start_prefetch(&mut store, missing, ui.waker());
        }
    }
}

/// 只有走文档缩略的卡片（md / 未登记文本格式走 md 分支）需要后台解析；
/// 图片卡由统一缩略缓存的后台解码管，文本/代码只画类型占位，不浪费解析线程。
fn wants_doc_thumb(path: &Path) -> bool {
    matches!(
        aimio_config::ContentFormat::of_path(path),
        Some(aimio_config::ContentFormat::Md) | None
    )
}

/// 当前激活宫格目录：资料库根视图（Q-187，虚拟任务域键）或资料库内容层 + 宫格视图 +
/// 宫格显示方式（离开宫格/文档/设置/主页/列表视图 = None → 现有目录解绑分支自动清空
/// 缩略图缓存并取消在途预取）。
fn active_gallery_dir(app: &App) -> Option<PathBuf> {
    if app.active_surface() == ActiveSurface::LibraryRoots
        && app.config.gallery.view == aimio_config::GalleryView::Grid
    {
        // 根视图没有目录栈:用空路径作任务域键,与任何真实目录互斥。
        return Some(PathBuf::new());
    }
    (app.active_surface() == ActiveSurface::LibraryContent
        && app.main_view == MainView::Gallery
        && app.config.gallery.view == aimio_config::GalleryView::Grid)
        .then(|| crate::gallery::data::current_dir(app))
        .flatten()
}

/// 收割后台 mtime 校验完成的旧条目标记，应用到缓存（只删仍匹配旧 modified 的）。
fn harvest_stat_checks(store: &mut ThumbStore) {
    let Some(rx) = store.prefetch.stat_rx.take() else {
        return;
    };
    match rx.try_recv() {
        Ok(stale) => store.apply_stale_marks(stale),
        Err(TryRecvError::Empty) => store.prefetch.stat_rx = Some(rx),
        Err(TryRecvError::Disconnected) => {}
    }
}

/// 每秒一次在后台线程 stat 当前任务里的已缓存文档；UI 线程只收发结果（审计 20·5）。
fn schedule_stat_check(store: &mut ThumbStore, tasks: &[PathBuf], waker: cpui::Waker) {
    if tasks.is_empty() || store.prefetch.stat_rx.is_some() {
        return;
    }
    let now = Instant::now();
    if store
        .prefetch
        .last_stat
        .is_some_and(|at| now.duration_since(at) < STAT_INTERVAL)
    {
        return;
    }
    let marks = store.stat_marks(tasks);
    if marks.is_empty() {
        return;
    }
    store.prefetch.last_stat = Some(now);
    let generation = Arc::clone(&store.prefetch.generation);
    let token = generation.load(Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    store.prefetch.stat_rx = Some(rx);
    std::thread::spawn(move || {
        let mut stale: StatMarks = Vec::new();
        for (path, old) in marks {
            if generation.load(Ordering::Relaxed) != token {
                return;
            }
            let modified = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok();
            if modified != old {
                stale.push((path, old));
            }
        }
        let _ = tx.send(stale);
        waker.wake();
    });
}

fn start_prefetch(store: &mut ThumbStore, tasks: Vec<PathBuf>, waker: cpui::Waker) {
    if tasks.is_empty() {
        return;
    }
    let generation = Arc::clone(&store.prefetch.generation);
    let token = generation.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let (tx, rx) = mpsc::channel();
    store.prefetch.inflight = tasks.iter().cloned().collect();
    store.prefetch.rx = Some(rx);
    std::thread::spawn(move || {
        let mut batch = Vec::new();
        for path in tasks {
            if generation.load(Ordering::Relaxed) != token {
                return;
            }
            let modified = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok();
            let parsed = parse_document(&path);
            if generation.load(Ordering::Relaxed) != token {
                return;
            }
            if let Some((doc, base)) = &parsed {
                warm_thumbnail_svgs(doc.source(), base);
            }
            let rich = parsed.and_then(|(doc, base)| {
                if doc.blocks().is_empty() {
                    return None;
                }
                build_thumb_rich(&doc).map(|rich| (rich, base))
            });
            batch.push(PrefetchedDoc {
                path,
                modified,
                rich,
            });
            if batch.len() >= BATCH && !flush(&tx, &waker, &mut batch) {
                return;
            }
        }
        if !flush(&tx, &waker, &mut batch) {
            return;
        }
        let _ = tx.send(PrefetchUpdate::Done);
        waker.wake();
    });
}

fn flush(tx: &Sender<PrefetchUpdate>, waker: &cpui::Waker, batch: &mut Vec<PrefetchedDoc>) -> bool {
    if batch.is_empty() {
        return true;
    }
    let items = std::mem::take(batch);
    if tx.send(PrefetchUpdate::Batch(items)).is_err() {
        return false;
    }
    waker.wake();
    true
}

/// 缩略图预取在后台线程预热本地 SVG：把位图放进进程级缓存，卡片首次渲染与拖宽时不再在 UI 线程
/// 解析/光栅化（resvg 对带滤镜的大图可达百毫秒级；见 ADR-0021 / 调研 31 更新）。
fn warm_thumbnail_svgs(source: &str, base: &Path) {
    let mut seen = HashSet::new();
    for path in scan_local_svg_paths(source, base) {
        if seen.len() >= MAX_WARM_SVGS {
            break;
        }
        if !seen.insert(path.clone()) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let _ = aimio_markdown::media::image::svg::warm(&bytes, THUMB_SVG_WARM_WIDTH);
    }
}

/// 从 Markdown/HTML 源文本中粗扫本地 `.svg` 路径（仅用于预热缓存；误判只会多做一次存在性检查）。
fn scan_local_svg_paths(source: &str, base: &Path) -> Vec<PathBuf> {
    let lower = source.to_ascii_lowercase();
    let mut paths = Vec::new();
    let mut at = 0;
    while let Some(rel) = lower[at..].find(".svg") {
        let end = at + rel + 4;
        at = end;
        let after_ok = source[end..].chars().next().is_none_or(|c| {
            matches!(
                c,
                ')' | '"' | '\'' | '>' | '?' | '#' | ' ' | '\t' | '\r' | '\n'
            )
        });
        if !after_ok {
            continue;
        }
        let before = &source[..end];
        let Some(start) = before.rfind(['(', '"', '\'', '<', '=', ':', ' ', '\t', '\r', '\n'])
        else {
            continue;
        };
        let raw = before[start + 1..].trim_matches(['(', '"', '\'', '<', ' ']);
        if raw.is_empty()
            || raw.starts_with("http:")
            || raw.starts_with("https:")
            || raw.starts_with("//")
            || raw.starts_with("data:")
        {
            continue;
        }
        let candidate = Path::new(raw);
        if candidate.is_absolute() {
            continue;
        }
        let path = base.join(candidate);
        if path.is_file() {
            paths.push(path);
        }
    }
    paths
}

#[cfg(test)]
#[path = "prefetch_tests.rs"]
mod tests;

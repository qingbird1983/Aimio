//! 当前目录缩略图按需后台加载（Q-158）。
//!
//! 规则（所有者定稿）：
//! - 只在进入宫格目录时加载**当前目录视图**所需文档：先根文档（直接 `.md`，当前排序），
//!   再文件夹卡的唯一前纸（直接子项排序第一份 `.md`）；不递归、不预取其它目录/工作区。
//! - 切目录/离开宫格：`ThumbStore::clear_all` 原地清空文档+辅助缓存并取消在途线程。
//! - 目录任务列表按 `(激活目录, scan_epoch)` 缓存，不逐帧读盘统计；文件 mtime 由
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
use crate::workspace::Kind;

use super::state::{ThumbStore, build_thumb_rich, parse_document};

/// 后台线程每批回传的文档数（解析结果由 UI 帧首收割写入缓存）。
const BATCH: usize = 4;
/// 缩略图 SVG 后台预热目标宽度（像素；覆盖卡片缩略显示与 1.25~1.5× DPI）。
const THUMB_SVG_WARM_WIDTH: u32 = 512;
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
    /// 当前目录期望任务（按优先级排序）。
    pub(super) tasks: Vec<PathBuf>,
    /// 已交给在途线程、尚未落地的路径。
    pub(super) inflight: HashSet<PathBuf>,
    /// 任务列表对应的 (激活目录, scan_epoch)；未计算过为 None。
    pub(super) key: Option<(Option<PathBuf>, u64)>,
    /// 后台 mtime 校验在途结果（只回传变化/消失的 (路径, 旧 modified)）。
    stat_rx: Option<Receiver<StatMarks>>,
    last_stat: Option<Instant>,
}

impl PrefetchState {
    /// 丢弃在途线程并清空任务记录（generation 递增让旧线程自行退出）。
    pub(super) fn cancel(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.rx = None;
        self.inflight.clear();
        self.tasks.clear();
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

    // 2) 期望任务列表（按 目录+扫描代次 缓存；不逐帧读盘）。
    let key = (active.clone(), app.scan_epoch);
    let tasks_changed = store.prefetch.key.as_ref() != Some(&key);
    let tasks: Vec<PathBuf> = if tasks_changed {
        let tasks = active
            .as_ref()
            .map(|dir| dir_tasks(app, dir))
            .unwrap_or_default();
        store.retain_docs(&tasks);
        let restart = store.prefetch.rx.is_some()
            && tasks
                .iter()
                .any(|path| !store.has_doc(path) && !store.prefetch.inflight.contains(path));
        if restart {
            store.prefetch.cancel();
        }
        store.prefetch.key = Some(key);
        store.prefetch.tasks = tasks.clone();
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
    schedule_stat_check(&mut store, &tasks, ui.waker());

    // 5) 启动缺失任务（同一时刻只有一个后台线程；切目录/任务变更已由 generation 取消旧线程）。
    if store.prefetch.rx.is_none() {
        let missing: Vec<PathBuf> = tasks
            .iter()
            .filter(|path| {
                !store.has_doc(path.as_path()) && !store.prefetch.inflight.contains(path.as_path())
            })
            .cloned()
            .collect();
        if !missing.is_empty() {
            start_prefetch(&mut store, missing, ui.waker());
        }
    }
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

/// 当前目录视图的加载顺序：根文档（当前排序）先 → 文件夹卡前纸（当前排序）后。
/// 资料库根视图（虚拟键）加载工作区卡的前纸文档。
///
/// 只取直接子项；预算（条数 `MAX_DOCS` / 估算字节 `MAX_BYTES`）在任务层截断——
/// 超出预算的卡片停在固定骨架，不反复请求。预算按固定最坏估算，不在 UI 线程逐文件
/// `metadata`（网络盘上一个目录上百次 stat 会冻结帧；审计 23·7）。
fn dir_tasks(app: &mut App, dir: &Path) -> Vec<PathBuf> {
    let fronts = |entries: &[aimio_gallery::GalleryEntry]| -> Vec<PathBuf> {
        let root_docs = entries
            .iter()
            .filter(|entry| matches!(entry.kind, Kind::File))
            .map(|entry| entry.path.clone());
        let folder_fronts = entries
            .iter()
            .filter(|entry| matches!(entry.kind, Kind::Directory))
            .filter_map(|entry| entry.front.as_ref().map(|front| front.path.clone()));
        aimio_gallery::plan_tasks(root_docs, folder_fronts)
    };
    // 资料库根视图:工作区卡前纸（按全局排序）。
    if dir.as_os_str().is_empty() {
        return fronts(&crate::gallery::data::roots_entries(app));
    }
    crate::workspace::sidebar::ensure_dir_loaded(app, dir);
    let Some(entries) = crate::gallery::data::entries_under(app, dir) else {
        return Vec::new();
    };
    fronts(&entries)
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
mod tests {
    use super::*;
    use aimio_gallery::{MAX_BYTES, MAX_DOCS, PREFIX_BYTES, estimate_doc_bytes};
    use cpui_test::{Harness, Role, Setup};
    use std::time::Duration;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-ondemand-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        root
    }

    fn spin<A: cpui::App>(
        harness: &mut Harness<A>,
        millis: u64,
        mut ready: impl FnMut(&Harness<A>) -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_millis(millis);
        loop {
            harness.frame();
            if ready(harness) {
                harness.settle();
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn entering_dir_loads_roots_then_folder_fronts_only_and_clears_on_leave() {
        let root = temp_root("order");
        std::fs::write(root.join("b.md"), "# B\n\nbody\n").expect("write");
        std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
        std::fs::create_dir_all(root.join("sub/deep")).expect("mkdir");
        std::fs::write(root.join("sub/one.md"), "# One\n\nbody\n").expect("write");
        std::fs::write(root.join("sub/two.md"), "# Two\n\nbody\n").expect("write");
        std::fs::write(root.join("sub/deep/three.md"), "# Three\n\nbody\n").expect("write");
        std::fs::create_dir_all(root.join("empty")).expect("mkdir");
        let mut harness: Harness<_> = Harness::with(
            Setup::new().size(1200, 820),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        harness.settle();

        // 只加载当前目录视图：根文档 a,b → 文件夹卡前纸 sub/one（直接子项第一份）；
        // sub/two、deep/three 是更深层内容，进入对应目录前不加载。
        let expected = vec![
            root.join("a.md"),
            root.join("b.md"),
            root.join("sub/one.md"),
        ];
        assert_eq!(harness.app.gallery_thumbs.borrow().prefetch.tasks, expected);
        assert!(
            spin(&mut harness, 3000, |h| {
                let store = h.app.gallery_thumbs.borrow();
                let cached = store.cached_paths();
                cached.contains(&root.join("a.md"))
                    && cached.contains(&root.join("b.md"))
                    && cached.contains(&root.join("sub/one.md"))
            }),
            "current directory view should warm up"
        );
        {
            let store = harness.app.gallery_thumbs.borrow();
            assert_eq!(
                store.cached_docs(),
                3,
                "only current directory view is cached"
            );
            assert!(!store.cached_paths().contains(&root.join("sub/two.md")));
            assert!(
                !store
                    .cached_paths()
                    .contains(&root.join("sub/deep/three.md"))
            );
        }

        // 进入子目录：旧目录缓存清空，按同一规则加载 sub 的直接子项与前纸。
        harness.click(Role::Button, "sub");
        harness.settle();
        let expected_sub = vec![
            root.join("sub/one.md"),
            root.join("sub/two.md"),
            root.join("sub/deep/three.md"),
        ];
        assert_eq!(
            harness.app.gallery_thumbs.borrow().prefetch.tasks,
            expected_sub
        );
        assert!(
            spin(&mut harness, 3000, |h| {
                let store = h.app.gallery_thumbs.borrow();
                let cached = store.cached_paths();
                cached.contains(&root.join("sub/one.md"))
                    && cached.contains(&root.join("sub/two.md"))
                    && cached.contains(&root.join("sub/deep/three.md"))
            }),
            "subdirectory view should warm up"
        );
        {
            let store = harness.app.gallery_thumbs.borrow();
            assert_eq!(store.cached_docs(), 3);
            assert!(
                !store.cached_paths().contains(&root.join("a.md")),
                "old directory cache must be dropped after navigation"
            );
        }

        // 打开文档离开宫格：全部清空。
        harness.click(Role::Button, "one");
        harness.settle();
        harness.frame();
        assert_eq!(
            harness.app.gallery_thumbs.borrow().cached_docs(),
            0,
            "leaving the gallery must drop the thumbnail cache"
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn dir_tasks_budget_uses_fixed_worst_case_without_stat() {
        let root = temp_root("budget");
        for index in 0..140 {
            std::fs::write(root.join(format!("note-{index:03}.md")), "x").expect("write");
        }
        let worst = estimate_doc_bytes(PREFIX_BYTES);
        let expected = MAX_BYTES / worst;
        assert!(
            expected < MAX_DOCS,
            "worst-case estimate must bind before MAX_DOCS"
        );
        let mut harness = Harness::with(
            Setup::new().size(1200, 820),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        harness.settle();
        let tasks = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
        assert_eq!(
            tasks.len(),
            expected,
            "task budget must use the fixed worst-case estimate, not per-file metadata"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn running_transition_pauses_thumbnail_prefetch_until_it_finishes() {
        let root = temp_root("transition");
        std::fs::create_dir_all(root.join("sub")).expect("tree");
        std::fs::write(root.join("a.md"), "# A\n").expect("write");
        std::fs::write(root.join("sub/b.md"), "# B\n").expect("write");
        let mut harness: Harness<_> = Harness::with(
            Setup::new().size(1000, 760),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        harness.settle();
        let before = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
        harness.app.transition.running = Some(crate::gallery::transition::Transition {
            dir: crate::gallery::transition::Dir::Enter,
            target: crate::gallery::transition::Target::Live,
            anchor: (0., 0.),
            old: None,
            new: None,
            start: None,
            main: (0., 0., 1000., 700.),
            new_key: None,
        });
        harness.app.gallery_stack.push(root.join("sub"));
        harness.frame();
        assert_eq!(
            harness.app.gallery_thumbs.borrow().prefetch.tasks,
            before,
            "transition frames must not start/switch thumbnail prefetch"
        );
        harness.app.transition.running = None;
        harness.frame();
        assert!(
            harness
                .app
                .gallery_thumbs
                .borrow()
                .prefetch
                .tasks
                .iter()
                .any(|path| path.ends_with("b.md")),
            "after transition the new directory prefetch starts"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}

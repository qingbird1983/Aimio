//! 缩略图按需后台预取（Q-145）：`std::thread` + `mpsc` + `ui.waker()`（禁 tokio）。
//!
//! 触发规则（不提前扫描）：
//! - 主页 / 资料库未展开：不预取；
//! - 资料库展开（资料库表面）：预取各已添加工作区第一层（根目录文档 + 根文件夹前纸）；
//! - 点击工作区（宫格根页）：预取该工作区文档（第一层优先，其余递归补齐）。
//!
//! 结果流式回传并写入 `ThumbStore` 解析前缀缓存；空闲释放与预算淘汰在 `state.rs`。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use aimio_config::ContentFormat;
use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};
use crate::workspace::{Entry, Kind};

use super::state::{PRELOAD_MAX, ThumbStore, parse_document};

/// 后台线程每批回传的文档数（解析结果由 UI 帧首收割写入缓存）。
const BATCH: usize = 4;

pub(super) struct PrefetchedDoc {
    pub(super) path: PathBuf,
    pub(super) modified: Option<SystemTime>,
    pub(super) parsed: Option<(aimio_md::Document, PathBuf)>,
}

pub(super) enum PrefetchUpdate {
    Batch(Vec<PrefetchedDoc>),
    Done,
}

pub(super) struct PrefetchState {
    pub(super) rx: Option<Receiver<PrefetchUpdate>>,
    generation: Arc<AtomicU64>,
    pub(super) seen_library: Option<(u64, Vec<PathBuf>)>,
    pub(super) seen_workspace: Option<(u64, PathBuf)>,
    pub(super) pending_workspace: Option<PathBuf>,
}

impl Default for PrefetchState {
    fn default() -> Self {
        Self {
            rx: None,
            generation: Arc::new(AtomicU64::new(0)),
            seen_library: None,
            seen_workspace: None,
            pending_workspace: None,
        }
    }
}

enum PreloadTask {
    Doc(PathBuf),
    FolderFront(PathBuf),
}

/// 每帧由 `rebuild::poll_rebuild` 转发：收割预取结果、节流淘汰、按状态触发预取。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    crate::workspace::filter::ensure_visible(app);
    let now = Instant::now();
    let waker = ui.waker();
    let thumbs = std::rc::Rc::clone(&app.gallery_thumbs);
    let mut store = thumbs.borrow_mut();

    // 1) 收割后台预取结果（流式批次）。
    if let Some(rx) = store.prefetch.rx.take() {
        let mut closed = false;
        loop {
            match rx.try_recv() {
                Ok(PrefetchUpdate::Batch(items)) => {
                    for item in items {
                        store.insert_prefetched(item.path, item.modified, item.parsed, now);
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
        if !closed {
            store.prefetch.rx = Some(rx);
        }
    }

    // 2) 空闲 TTL / 预算淘汰（帧内节流）。
    store.maybe_evict(now);

    // 3) 触发判定。
    let surface = app.active_surface();
    let gallery =
        surface == ActiveSurface::LibraryContent && matches!(app.main_view, MainView::Gallery);
    let library_live = app.library_expanded
        && matches!(
            surface,
            ActiveSurface::LibraryOverview | ActiveSurface::LibraryContent
        );
    if !library_live {
        store.prefetch.seen_library = None;
    }
    if !gallery {
        store.prefetch.seen_workspace = None;
    }

    let mut library_key = None;
    let mut pending = None;
    if library_live && !app.workspaces.is_empty() && !app.visibility.visible.is_empty() {
        let key = (app.scan_epoch, app.workspaces.clone());
        if store.prefetch.seen_library.as_ref() != Some(&key) {
            library_key = Some(key);
            pending = Some(first_layer_tasks(app));
        }
    }
    // 点击工作区：`gallery::open` 写入的待处理请求优先；抢占尚未开始的资料库预热。
    let mut workspace_root = None;
    if let Some(root) = store.prefetch.pending_workspace.take() {
        if app.visibility.visible.is_empty() {
            store.prefetch.pending_workspace = Some(root);
        } else {
            workspace_root = Some(root);
        }
    }
    if let Some(root) = workspace_root {
        let key = (app.scan_epoch, root.clone());
        pending = Some(workspace_tasks(app, &root));
        store.prefetch.seen_workspace = Some(key);
        if let Some(key) = library_key.take() {
            // 工作区请求抢占资料库预热：标记已处理，避免下一帧来回抢占。
            store.prefetch.seen_library = Some(key);
        }
    } else if let Some(key) = library_key {
        store.prefetch.seen_library = Some(key);
    }
    if let Some(tasks) = pending {
        let formats = app.config.display.library.formats.clone();
        start_prefetch(&mut store, tasks, waker, formats);
    }

    // 4) 有缓存时预约下一次到期点唤醒：空闲也会主动释放，不 60fps 空转。
    if let Some(delay) = store.next_cleanup_in(now) {
        ui.request_repaint_after(delay.max(Duration::from_secs(1)));
    }
}

fn first_layer_tasks(app: &App) -> Vec<PreloadTask> {
    let mut tasks = Vec::new();
    let mut seen = HashSet::new();
    for root in &app.workspaces {
        let Some((_, outcome)) = app
            .visibility
            .visible
            .iter()
            .find(|(scanned, _)| crate::gallery::data::same_path(scanned, root))
        else {
            continue;
        };
        push_first_layer(&outcome.entries, &mut tasks, &mut seen);
        if tasks.len() >= PRELOAD_MAX {
            break;
        }
    }
    tasks
}

fn workspace_tasks(app: &App, root: &Path) -> Vec<PreloadTask> {
    let Some((_, outcome)) = app
        .visibility
        .visible
        .iter()
        .find(|(scanned, _)| crate::gallery::data::same_path(scanned, root))
    else {
        return Vec::new();
    };
    let mut tasks = Vec::new();
    let mut seen = HashSet::new();
    push_first_layer(&outcome.entries, &mut tasks, &mut seen);
    collect_docs(&outcome.entries, &mut tasks, &mut seen);
    tasks
}

/// 第一层：根目录文档 + 根目录每个文件夹的前纸文档（后台解析）。
/// 可见树里的文件已是所选格式，无需再按格式过滤。
fn push_first_layer(entries: &[Entry], tasks: &mut Vec<PreloadTask>, seen: &mut HashSet<PathBuf>) {
    for entry in entries {
        if tasks.len() >= PRELOAD_MAX {
            return;
        }
        match entry.kind {
            Kind::File => {
                if seen.insert(entry.path.clone()) {
                    tasks.push(PreloadTask::Doc(entry.path.clone()));
                }
            }
            Kind::Directory if seen.insert(entry.path.clone()) => {
                tasks.push(PreloadTask::FolderFront(entry.path.clone()));
            }
            _ => {}
        }
    }
}

/// 递归收集工作区内全部可见文档（第一层优先，已加入的路径去重）。
fn collect_docs(entries: &[Entry], tasks: &mut Vec<PreloadTask>, seen: &mut HashSet<PathBuf>) {
    for entry in entries {
        if tasks.len() >= PRELOAD_MAX {
            return;
        }
        match entry.kind {
            Kind::File => {
                if seen.insert(entry.path.clone()) {
                    tasks.push(PreloadTask::Doc(entry.path.clone()));
                }
            }
            Kind::Directory => collect_docs(&entry.children, tasks, seen),
        }
    }
}

fn start_prefetch(
    store: &mut ThumbStore,
    tasks: Vec<PreloadTask>,
    waker: cpui::Waker,
    formats: Vec<ContentFormat>,
) {
    if tasks.is_empty() {
        return;
    }
    let skip = store.cached_paths();
    let generation = Arc::clone(&store.prefetch.generation);
    let token = generation.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let (tx, rx) = mpsc::channel();
    store.prefetch.rx = Some(rx);
    std::thread::spawn(move || {
        let mut seen = skip;
        let mut batch = Vec::new();
        for task in tasks {
            if generation.load(Ordering::Relaxed) != token {
                return;
            }
            let path = match task {
                PreloadTask::Doc(path) => path,
                PreloadTask::FolderFront(dir) => {
                    match crate::gallery::data::folder_docs_from_walk(&dir, &formats)
                        .into_iter()
                        .next()
                    {
                        Some(doc) => doc.path,
                        None => continue,
                    }
                }
            };
            if !seen.insert(path.clone()) {
                continue;
            }
            let modified = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok();
            let parsed = parse_document(&path);
            if generation.load(Ordering::Relaxed) != token {
                return;
            }
            batch.push(PrefetchedDoc {
                path,
                modified,
                parsed,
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

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-prefetch-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        root
    }

    fn cached(harness: &Harness<App>) -> usize {
        harness.app.gallery_thumbs.borrow().cached_docs()
    }

    fn spin(
        harness: &mut Harness<App>,
        millis: u64,
        mut ready: impl FnMut(&Harness<App>) -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_millis(millis);
        loop {
            harness.frame();
            if ready(harness) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn cold_on_home_and_collapsed_library_then_warms_on_expand_and_workspace_entry() {
        let root = temp_root("flow");
        std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
        std::fs::create_dir_all(root.join("rich")).expect("mkdir");
        std::fs::write(root.join("rich/one.md"), "# One\n\nbody\n").expect("write");
        std::fs::write(root.join("rich/two.md"), "# Two\n\nbody\n").expect("write");
        let front =
            crate::gallery::data::folder_docs_from_walk(&root.join("rich"), &[ContentFormat::Md])
                .into_iter()
                .next()
                .map(|doc| doc.path)
                .expect("folder front");
        let front_other = if front.ends_with("one.md") {
            root.join("rich/two.md")
        } else {
            root.join("rich/one.md")
        };
        let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
        let mut harness: Harness<App> = Harness::with(
            Setup::new().size(1200, 820),
            crate::boot::offscreen("fresh", None, Some(root.clone()), false),
        );
        harness.settle();

        // 1) 主页启动：不预取（即使多跑几帧）。
        spin(&mut harness, 80, |_| false);
        assert_eq!(cached(&harness), 0, "home startup must not prefetch");

        // 2) 资料库概览但未展开：仍不预取。
        harness.click(Role::TreeItem, "资料库");
        harness.settle();
        spin(&mut harness, 80, |_| false);
        assert_eq!(cached(&harness), 0, "collapsed library must not prefetch");

        // 3) 展开资料库：后台预热第一层 = 根文档 + 文件夹前纸。
        harness.click(Role::TreeItem, "资料库");
        harness.settle();
        assert!(
            spin(&mut harness, 3000, |h| {
                let store = h.app.gallery_thumbs.borrow();
                let paths = store.cached_paths();
                paths.contains(&root.join("a.md")) && paths.contains(&front)
            }),
            "expanding library preloads first-layer docs"
        );
        // 文件夹内另一篇非前纸文档此刻还没被第一层预热。
        assert!(
            !harness
                .app
                .gallery_thumbs
                .borrow()
                .cached_paths()
                .contains(&front_other),
            "first layer only warms folder front paper"
        );

        // 4) 点击工作区：后台补齐该工作区下其余文档。
        harness.click(Role::TreeItem, &root_name);
        harness.settle();
        assert!(
            spin(&mut harness, 3000, |h| {
                let store = h.app.gallery_thumbs.borrow();
                let paths = store.cached_paths();
                paths.contains(&root.join("a.md"))
                    && paths.contains(&root.join("rich/one.md"))
                    && paths.contains(&root.join("rich/two.md"))
            }),
            "entering a workspace warms all docs under it"
        );

        std::fs::remove_dir_all(&root).ok();
    }
}

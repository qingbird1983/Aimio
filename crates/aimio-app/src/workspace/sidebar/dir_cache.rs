//! 分层目录节点按需加载（Phase-21 修订）：进入/展开一个目录才读该目录与直接子目录两层，
//! 第 3 层不读；宫格/列表导航只更新 `dir_cache`，侧栏展开时才写入扫描占位树并推进代次。

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace;

/// 目录节点持久化根：仅在配置文件可写（正常会话）时启用，避免离屏测试写脏用户数据。
pub(crate) fn node_root(app: &App) -> Option<PathBuf> {
    app.config_file.as_ref()?;
    aimio_config::workspaces_data_dir()
}

/// 路径所属工作区根（纯组件前缀匹配，不走 canonicalize IO）。
pub(crate) fn workspace_root_for_plain(app: &App, path: &Path) -> Option<PathBuf> {
    crate::workspace::workspace_root_for_normalized(path, &app.workspaces)
}

fn ensure_scanned_root(app: &mut App, root: &Path) -> usize {
    if let Some(index) = app.scanned.iter().position(|(r, _)| r == root) {
        return index;
    }
    app.scanned.push((
        root.to_path_buf(),
        workspace::ScanOutcome {
            entries: Vec::new(),
            truncated: false,
        },
    ));
    app.scanned.len() - 1
}

fn find_entry_mut<'a>(
    entries: &'a mut [workspace::Entry],
    path: &Path,
) -> Option<&'a mut workspace::Entry> {
    entries.iter_mut().find_map(|entry| {
        if matches!(entry.kind, workspace::Kind::Directory)
            && crate::workspace::path_eq(&entry.path, path)
        {
            return Some(entry);
        }
        if matches!(entry.kind, workspace::Kind::Directory)
            && let Some(found) = find_entry_mut(&mut entry.children, path)
        {
            return Some(found);
        }
        None
    })
}

/// 在扫描树里补出目标路径的占位目录链（不读盘；加载该目录自身视图时替换真实子项）。
fn ensure_scanned_placeholders(app: &mut App, root: &Path, dir: &Path) {
    let Some(relative) = crate::workspace::relative_under(dir, root) else {
        return;
    };
    let index = ensure_scanned_root(app, root);
    let mut current = root.to_path_buf();
    let mut entries: &mut Vec<workspace::Entry> = &mut app.scanned[index].1.entries;
    for component in relative.components() {
        let std::path::Component::Normal(part) = component else {
            continue;
        };
        current.push(part);
        let position = entries.iter().position(|entry| {
            matches!(entry.kind, workspace::Kind::Directory)
                && crate::workspace::path_eq(&entry.path, &current)
        });
        let index = match position {
            Some(index) => index,
            None => {
                entries.push(workspace::Entry {
                    path: current.clone(),
                    name: part.to_string_lossy().into_owned(),
                    kind: workspace::Kind::Directory,
                    children: Vec::new(),
                    modified: None,
                    created: None,
                    unloaded: true,
                });
                entries.len() - 1
            }
        };
        entries = &mut entries[index].children;
    }
}

/// 用浅层占位替换子项时保留已经展开加载过的子目录子树（避免重新加载父层把孙层抹掉）。
fn merge_loaded_children(entries: &mut [workspace::Entry], previous: &[workspace::Entry]) {
    for entry in entries {
        if matches!(entry.kind, workspace::Kind::Directory)
            && let Some(old) = previous.iter().find(|old| {
                matches!(old.kind, workspace::Kind::Directory)
                    && crate::workspace::path_eq(&old.path, &entry.path)
            })
            && !old.unloaded
        {
            entry.children = old.children.clone();
            entry.unloaded = false;
        }
    }
}

fn apply_listing_to_scanned(app: &mut App, root: &Path, listing: &aimio_workspace::DirListing) {
    ensure_scanned_placeholders(app, root, &listing.dir);
    let mut entries = aimio_workspace::listing_entries(&listing.dir, listing);
    let index = ensure_scanned_root(app, root);
    let outcome = &mut app.scanned[index].1;
    if crate::workspace::path_eq(&listing.dir, root) {
        let previous = std::mem::take(&mut outcome.entries);
        merge_loaded_children(&mut entries, &previous);
        outcome.entries = entries;
        outcome.truncated = listing.truncated;
        return;
    }
    if let Some(entry) = find_entry_mut(&mut outcome.entries, &listing.dir) {
        let previous = std::mem::take(&mut entry.children);
        merge_loaded_children(&mut entries, &previous);
        entry.children = entries;
        entry.unloaded = false;
    }
}

/// 目录视图内存条数上限：超过高水位后逐步回收到低水位（保留 8 条缓冲，避免每次插入都淘汰），
/// 回收顺序从最久未访问（离当前浏览最远）的目录开始；工作区根、展开目录、当前导航栈与当前
/// 文档所在目录受保护（Q-211 最小内存）。
const DIR_CACHE_LIMIT: usize = 32;
const DIR_CACHE_LOW: usize = 24;

fn touch_dir_cache(app: &mut App, dir: &Path) {
    app.dir_cache_clock = app.dir_cache_clock.wrapping_add(1);
    let tick = app.dir_cache_clock;
    app.dir_cache_used.insert(dir.to_path_buf(), tick);
}

fn trim_dir_cache(app: &mut App) {
    if app.dir_cache.len() <= DIR_CACHE_LIMIT {
        return;
    }
    let doc_dir = app.document_path.as_deref().and_then(Path::parent);
    let protected: std::collections::HashSet<&PathBuf> = app
        .workspaces
        .iter()
        .chain(app.expanded.iter())
        .chain(app.gallery_stack.iter())
        .collect();
    // 回收目标：降到低水位；超出部分从最久未访问的开始先回收（最远→最近）。
    let target = DIR_CACHE_LOW.min(app.dir_cache.len());
    let mut excess = app.dir_cache.len().saturating_sub(target);
    if excess == 0 {
        return;
    }
    let mut removable: Vec<(u64, PathBuf)> = app
        .dir_cache
        .keys()
        .filter(|dir| !protected.contains(dir) && !doc_dir.is_some_and(|doc| *dir == doc))
        .map(|dir| {
            (
                app.dir_cache_used.get(dir).copied().unwrap_or(0),
                dir.clone(),
            )
        })
        .collect();
    removable.sort_by_key(|(tick, _)| *tick);
    for (_, dir) in removable {
        if excess == 0 {
            break;
        }
        if app.dir_cache.remove(&dir).is_some() {
            app.dir_cache_used.remove(&dir);
            excess -= 1;
        }
    }
}

/// 首帧后台加载的短暂等待上限：本地盘一层 `read_dir` 通常 <5ms，等效同步；
/// 映射盘/SMB 断连最多阻塞这么久后放手骨架先行，后续帧收割回填（审计 35·14）。
const DIR_LOAD_SYNC_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

/// 目录视图后台加载的在途通道与登记（审计 35·14）。
pub(crate) struct DirLoadInflight {
    pub(crate) tx: std::sync::mpsc::Sender<(PathBuf, PathBuf, aimio_workspace::DirListing)>,
    pub(crate) rx: std::sync::mpsc::Receiver<(PathBuf, PathBuf, aimio_workspace::DirListing)>,
    /// 已提交后台读盘的目录 → 任务句柄（结果未回填前不重复发起；任务异常结束要清掉允许重试）。
    pub(crate) pending: std::collections::HashMap<PathBuf, crate::bg_pool::JobHandle>,
}

/// 每帧收割后台目录读盘结果：结果一到就回填，不等下一次 `ensure_dir_loaded`
/// 被调用（文档页/转场期间也照常落地，避免结果滞留通道）。
pub(crate) fn poll_dir_load(app: &mut App) {
    harvest_dir_load(app);
}

fn drain_dir_load(app: &mut App) {
    loop {
        let next = app.dir_load.as_ref().map(|inflight| inflight.rx.try_recv());
        match next {
            None => break,
            Some(Ok((root, dir, listing))) => {
                apply_dir_load(app, root, dir, listing);
            }
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => break,
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                app.dir_load = None;
                return;
            }
        }
    }
}

/// 收割后台目录读盘结果并回填（任何目录；不阻塞）。
fn harvest_dir_load(app: &mut App) {
    // 线程 panic/异常结束（句柄已完成但未送结果）：清掉 pending 让后续调用可重试；
    // 否则 `ensure_dir_loaded` 见 pending 命中永不重读，该目录永久假空。
    // 必须先清理再收割：句柄完成意味着结果（若未 panic）已入队，若先 try_recv
    // 再按 is_finished 清 pending，恰在两步之间送达的结果会随通道一起被丢弃。
    let finished: Vec<PathBuf> = app
        .dir_load
        .as_ref()
        .map(|inflight| {
            inflight
                .pending
                .iter()
                .filter(|(_, handle)| handle.is_finished())
                .map(|(dir, _)| dir.clone())
                .collect()
        })
        .unwrap_or_default();
    if !finished.is_empty()
        && let Some(inflight) = app.dir_load.as_mut()
    {
        for dir in finished {
            inflight.pending.remove(&dir);
        }
    }
    drain_dir_load(app);
    if app
        .dir_load
        .as_ref()
        .is_some_and(|inflight| inflight.pending.is_empty())
    {
        app.dir_load = None;
    }
}

/// 回填一个目录视图；侧栏等待/已加载的目录同步侧栏树。
fn apply_dir_load(
    app: &mut App,
    root: PathBuf,
    dir: PathBuf,
    listing: aimio_workspace::DirListing,
) {
    if let Some(inflight) = app.dir_load.as_mut() {
        inflight.pending.remove(&dir);
    }
    // 工作区已移除：在途结果作废（与 poll_scan 过滤同口径）。
    if !app.workspaces.contains(&root) {
        return;
    }
    app.dir_cache.insert(dir.clone(), listing.clone());
    touch_dir_cache(app, &dir);
    trim_dir_cache(app);
    // 后台落地时侧栏正等待/已加载该目录：同步侧栏树（ensure_sidebar_dir_loaded
    // 在在途时登记过 wants；审计 35·14）。
    if app.sidebar_wants.contains(&dir) || app.sidebar_loaded.contains(&dir) {
        apply_listing_to_scanned(app, &root, &listing);
        app.sidebar_loaded.insert(dir.clone());
        app.sidebar_wants.remove(&dir);
        app.scan_epoch += 1;
    }
    // 卡片/行缓存键不含目录内容：数据从骨架变实必须失效重建。
    app.gallery_cards = None;
    app.gallery_rows = None;
    if let Some(waker) = app.ui_waker.clone() {
        waker.wake();
    }
}

/// 首帧短暂等待本目录的后台结果（本地盘等效同步；超时骨架先行）。
fn wait_for_dir_load(app: &mut App, dir: &Path) {
    let deadline = std::time::Instant::now() + DIR_LOAD_SYNC_WAIT;
    while std::time::Instant::now() < deadline {
        let Some(inflight) = app.dir_load.as_ref() else {
            return;
        };
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        match inflight
            .rx
            .recv_timeout(remaining.max(std::time::Duration::from_millis(1)))
        {
            Ok((root, got, listing)) => {
                apply_dir_load(app, root, got, listing);
                if app.dir_cache.contains_key(dir) {
                    return;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                app.dir_load = None;
                return;
            }
        }
    }
}

/// 加载某目录的两层渲染视图（本目录节点 + 直接子目录节点，绝不读第 3 层）。
/// 已有内存缓存直接命中（返回原页/回退无读盘）。仅更新目录缓存，不改侧栏树/不刷侧栏；
/// 节点持久化与节点缺失时的 live 读盘都交给后台线程（审计 35·14：映射盘/SMB 断连时
/// 一次 `read_dir` 可阻塞数秒；本地盘首帧短暂等待结果，行为与同步一致）。
pub(crate) fn ensure_dir_loaded(app: &mut App, dir: &Path) -> bool {
    let dir = crate::workspace::plain(dir);
    if app.dir_cache.contains_key(&dir) {
        touch_dir_cache(app, &dir);
        return true;
    }
    let Some(root) = workspace_root_for_plain(app, &dir) else {
        return false;
    };
    // 收割既有后台结果（可能是其它目录的，一并回填）。
    harvest_dir_load(app);
    if app.dir_cache.contains_key(&dir) {
        touch_dir_cache(app, &dir);
        return true;
    }
    let not_inflight = !app
        .dir_load
        .as_ref()
        .is_some_and(|inflight| inflight.pending.contains_key(&dir));
    if not_inflight {
        ensure_dir_load_channel(app);
        let tx = {
            let Some(inflight) = app.dir_load.as_mut() else {
                return false;
            };
            inflight.tx.clone()
        };
        let nodes = node_root(app);
        let waker = app.ui_waker.clone();
        let (t_root, t_dir) = (root.clone(), dir.clone());
        let handle = crate::bg_pool::submit(move || {
            let (listing, pending) =
                aimio_workspace::load_dir_listing_deferred(nodes.as_deref(), &t_root, &t_dir);
            if let (Some(nodes), Some(node)) = (nodes, pending) {
                aimio_workspace::persist_dir_node(&nodes, &t_root, &t_dir, &node);
            }
            let _ = tx.send((t_root, t_dir, listing));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        if let Some(inflight) = app.dir_load.as_mut() {
            inflight.pending.insert(dir.clone(), handle);
        }
        // 首次发起的这一帧短暂等待（本地盘等效同步）。
        wait_for_dir_load(app, &dir);
        if app.dir_cache.contains_key(&dir) {
            touch_dir_cache(app, &dir);
            return true;
        }
    }
    false
}

fn ensure_dir_load_channel(app: &mut App) {
    if app.dir_load.is_none() {
        let (tx, rx) = std::sync::mpsc::channel();
        app.dir_load = Some(DirLoadInflight {
            tx,
            rx,
            pending: std::collections::HashMap::new(),
        });
    }
}

/// 侧栏展开某目录时加载（同时写入侧栏扫描占位树并推进代次）。
///
/// 数据在途未就绪时登记 [`App::sidebar_wants`]，后台落地时同步侧栏树
/// （`apply_dir_load`）；断连盘上展开不再永远卡住或假空。
pub(crate) fn ensure_sidebar_dir_loaded(app: &mut App, dir: &Path) {
    let dir = crate::workspace::plain(dir);
    if app.sidebar_loaded.contains(&dir) {
        return;
    }
    ensure_dir_loaded(app, &dir);
    let Some(root) = workspace_root_for_plain(app, &dir) else {
        return;
    };
    if let Some(listing) = app.dir_cache.get(&dir).cloned() {
        apply_listing_to_scanned(app, &root, &listing);
        app.sidebar_wants.remove(&dir);
        app.sidebar_loaded.insert(dir);
        app.scan_epoch += 1;
    } else {
        app.sidebar_wants.insert(dir);
    }
}

/// 从磁盘重读某目录节点并刷新两层视图（文件操作后刷新用）；侧栏已加载时同步侧栏树。
pub(crate) fn refresh_dir_loaded(app: &mut App, root: &Path, dir: &Path) {
    let nodes = node_root(app);
    let mut listing = aimio_workspace::refresh_dir_listing(nodes.as_deref(), root, dir);
    // 文件操作只改变本层条目；仍在场的兄弟文件夹自身没变，沿用已读摘要（审计 35·17）：
    // live 重读的节点不携带子目录摘要，整份替换会让全部文件夹卡退回占位、
    // 逐个后台重读（千级文件夹目录里每次文件操作都明显闪一下）。
    {
        let previous = app.dir_cache.get(dir);
        if let Some(previous) = previous {
            for folder in &mut listing.folders {
                if let Some(old) = previous
                    .folders
                    .iter()
                    .find(|old| old.name == folder.name && old.summary_loaded)
                {
                    folder.folder_count = old.folder_count;
                    folder.file_count = old.file_count;
                    folder.by_format = old.by_format;
                    folder.first_doc = old.first_doc.clone();
                    folder.summary_loaded = true;
                }
            }
        }
    }
    let dir = dir.to_path_buf();
    app.dir_cache.insert(dir.clone(), listing.clone());
    touch_dir_cache(app, &dir);
    trim_dir_cache(app);
    if app.sidebar_loaded.contains(&dir) {
        apply_listing_to_scanned(app, root, &listing);
    }
}

/// 忘掉某路径子树的内存目录缓存（删除/移动后防止旧节点映射残留）；
/// 同前缀清理侧栏已加载/展开、等待登记与在途后台读盘（审计 35·3 / 36 Must 3）。
pub(crate) fn forget_dir_cache_under(app: &mut App, path: &Path) {
    app.dir_cache
        .retain(|entry, _| !crate::workspace::path_starts_with(entry, path));
    app.dir_cache_used
        .retain(|entry, _| !crate::workspace::path_starts_with(entry, path));
    app.sidebar_loaded
        .retain(|entry| !crate::workspace::path_starts_with(entry, path));
    app.expanded
        .retain(|entry| !crate::workspace::path_starts_with(entry, path));
    app.sidebar_wants
        .retain(|entry| !crate::workspace::path_starts_with(entry, path));
    if let Some(inflight) = app.dir_load.as_mut() {
        inflight
            .pending
            .retain(|entry, _| !crate::workspace::path_starts_with(entry, path));
    }
}

/// 侧栏展开的目录按需加载（点击展开/联动定位时才读该目录下面两层）。
/// 宫格/列表导航不调用这里：侧栏保持静止，不刷新、不读盘；资料库分组收起时也不加载。
pub(crate) fn ensure_expanded_loaded(app: &mut App) {
    let detail = app.workspace_detail.clone();
    if !app.library_expanded && detail.is_none() {
        return;
    }
    // 详情侧栏模式：首行工作区根始终展开（不写 expanded），根层按需加载。
    if let Some(root) = detail.as_deref()
        && !app.sidebar_loaded.contains(root)
    {
        ensure_sidebar_dir_loaded(app, root);
    }
    let paths: Vec<PathBuf> = if app.library_expanded {
        app.expanded.iter().cloned().collect()
    } else {
        let Some(root) = detail.as_deref() else {
            return;
        };
        app.expanded
            .iter()
            .filter(|path| crate::workspace::path_starts_with(path, root))
            .cloned()
            .collect()
    };
    for path in paths {
        if app.sidebar_loaded.contains(&path) {
            continue;
        }
        if workspace_root_for_plain(app, &path).is_some() {
            ensure_sidebar_dir_loaded(app, &path);
        }
    }
}
#[cfg(test)]
#[path = "dir_cache_tests.rs"]
mod tests;

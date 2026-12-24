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
    app.workspaces
        .iter()
        .filter(|root| crate::workspace::strip_path_prefix(path, root).is_some())
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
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
            && crate::workspace::same_path(&entry.path, path)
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
    let Some(relative) = crate::workspace::strip_path_prefix(dir, root) else {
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
                && crate::workspace::same_path(&entry.path, &current)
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
                    && crate::workspace::same_path(&old.path, &entry.path)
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
    if crate::workspace::same_path(&listing.dir, root) {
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

/// 加载某目录的两层渲染视图（本目录节点 + 直接子目录节点，绝不读第 3 层）。
/// 已有内存缓存直接命中（返回原页/回退无读盘）。仅更新目录缓存，不改侧栏树/不刷侧栏；
/// 动作帧只读不写盘（缺失节点的持久化交给后台线程）。
pub(crate) fn ensure_dir_loaded(app: &mut App, dir: &Path) -> bool {
    let dir = crate::workspace::plain(dir);
    if app.dir_cache.contains_key(&dir) {
        touch_dir_cache(app, &dir);
        return true;
    }
    let Some(root) = workspace_root_for_plain(app, &dir) else {
        return false;
    };
    let nodes = node_root(app);
    let (listing, pending) =
        aimio_workspace::load_dir_listing_deferred(nodes.as_deref(), &root, &dir);
    if let (Some(nodes), Some(node)) = (nodes, pending) {
        let root = root.clone();
        let dir = dir.clone();
        std::thread::spawn(move || {
            aimio_workspace::persist_dir_node(&nodes, &root, &dir, &node);
        });
    }
    app.dir_cache.insert(dir.clone(), listing);
    touch_dir_cache(app, &dir);
    trim_dir_cache(app);
    true
}

/// 侧栏展开某目录时加载（同时写入侧栏扫描占位树并推进代次）。
pub(crate) fn ensure_sidebar_dir_loaded(app: &mut App, dir: &Path) {
    let dir = crate::workspace::plain(dir);
    if app.sidebar_loaded.contains(&dir) {
        return;
    }
    ensure_dir_loaded(app, &dir);
    let Some(root) = workspace_root_for_plain(app, &dir) else {
        return;
    };
    let Some(listing) = app.dir_cache.get(&dir).cloned() else {
        return;
    };
    apply_listing_to_scanned(app, &root, &listing);
    app.sidebar_loaded.insert(dir);
    app.scan_epoch += 1;
}

/// 从磁盘重读某目录节点并刷新两层视图（文件操作后刷新用）；侧栏已加载时同步侧栏树。
pub(crate) fn refresh_dir_loaded(app: &mut App, root: &Path, dir: &Path) {
    let nodes = node_root(app);
    let listing = aimio_workspace::refresh_dir_listing(nodes.as_deref(), root, dir);
    let dir = dir.to_path_buf();
    app.dir_cache.insert(dir.clone(), listing.clone());
    touch_dir_cache(app, &dir);
    trim_dir_cache(app);
    if app.sidebar_loaded.contains(&dir) {
        apply_listing_to_scanned(app, root, &listing);
    }
}

/// 忘掉某路径子树的内存目录缓存（删除/移动后防止旧节点映射残留）。
pub(crate) fn forget_dir_cache_under(app: &mut App, path: &Path) {
    app.dir_cache
        .retain(|entry, _| crate::workspace::strip_path_prefix(entry, path).is_none());
    app.dir_cache_used
        .retain(|entry, _| crate::workspace::strip_path_prefix(entry, path).is_none());
}

/// 侧栏展开的目录按需加载（点击展开/联动定位时才读该目录下面两层）。
/// 宫格/列表导航不调用这里：侧栏保持静止，不刷新、不读盘；资料库分组收起时也不加载。
pub(crate) fn ensure_expanded_loaded(app: &mut App) {
    if !app.library_expanded {
        return;
    }
    let paths: Vec<PathBuf> = app.expanded.iter().cloned().collect();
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
mod tests {
    use super::{ensure_dir_loaded, ensure_sidebar_dir_loaded};
    use crate::app::App;
    use crate::workspace::sidebar::{TreeChange, apply_tree_change};

    #[test]
    fn incremental_tree_change_updates_scanned_tree_without_rescan() {
        let base = std::env::temp_dir().join(format!(
            "aimio-tree-change-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![base.clone()];
        // 模拟侧栏已展开工作区根（侧栏树占位已写入）；宫格单独加载不改侧栏。
        ensure_sidebar_dir_loaded(&mut app, &base);
        assert!(app.sidebar_loaded.contains(&base));
        let epoch = app.scan_epoch;
        std::fs::write(base.join("new.md"), "# n").unwrap();
        assert!(apply_tree_change(
            &mut app,
            TreeChange::Insert {
                path: base.join("new.md")
            }
        ));
        assert!(
            app.scan_epoch > epoch,
            "scan epoch bumps so derived caches invalidate"
        );
        assert!(
            app.scanned[0]
                .1
                .entries
                .iter()
                .any(|entry| entry.name == "new.md"),
            "incremental insert lands in scanned tree"
        );
        assert!(
            app.dir_cache[&base]
                .files
                .iter()
                .any(|file| file.name == "new.md"),
            "incremental insert refreshes cached dir listing"
        );
        std::fs::remove_file(base.join("new.md")).unwrap();
        assert!(apply_tree_change(
            &mut app,
            TreeChange::Remove {
                path: base.join("new.md")
            }
        ));
        assert!(app.scanned[0].1.entries.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn dir_cache_memory_is_bounded_and_keeps_workspace_roots() {
        let base = std::env::temp_dir().join(format!(
            "aimio-dir-cache-limit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).expect("temp dir");
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![base.clone()];
        assert!(ensure_dir_loaded(&mut app, &base));
        for index in 0..40 {
            let sub = base.join(format!("d{index:02}"));
            std::fs::create_dir_all(&sub).expect("mkdir");
            assert!(ensure_dir_loaded(&mut app, &sub));
        }
        assert!(
            app.dir_cache.len() <= super::DIR_CACHE_LIMIT,
            "dir cache stays bounded, got {}",
            app.dir_cache.len()
        );
        assert!(
            app.dir_cache.contains_key(&crate::workspace::plain(&base)),
            "protected workspace root is kept"
        );
        assert!(
            app.dir_cache.contains_key(&base.join("d39")),
            "recent directory stays cached"
        );
        assert!(
            !app.dir_cache.contains_key(&base.join("d00")),
            "farthest/least-recent directory is reclaimed first"
        );
        assert!(
            app.dir_cache.len() <= super::DIR_CACHE_LIMIT,
            "trim keeps the cache bounded, got {}",
            app.dir_cache.len()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn gallery_loading_a_directory_does_not_touch_sidebar_tree_or_epoch() {
        let base = std::env::temp_dir().join(format!(
            "aimio-gallery-no-sidebar-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(base.join("sub")).unwrap();
        std::fs::write(base.join("a.md"), "# a").unwrap();
        std::fs::write(base.join("sub/b.md"), "# b").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![base.clone()];
        let epoch = app.scan_epoch;
        assert!(ensure_dir_loaded(&mut app, &base.join("sub")));
        assert!(app.dir_cache.contains_key(&base.join("sub")));
        assert!(
            app.scanned.is_empty(),
            "gallery load must not write sidebar tree"
        );
        assert_eq!(
            app.scan_epoch, epoch,
            "gallery load must not bump sidebar epoch"
        );
        assert!(app.sidebar_loaded.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}

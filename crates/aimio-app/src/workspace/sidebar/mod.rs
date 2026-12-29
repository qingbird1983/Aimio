//! 分组侧栏：资料库条目（一级文件夹）、文件树行与底部设置入口。
//!
//! 行渲染与命中在 `tree`（自研虚拟列表行；分组头 / 资料库条目 / 扫描树行），
//! 可见行扁平化纯逻辑在 `model`，绘制小工具在 `paint`。扫描规则在
//! [`crate::workspace::scan`]（纯逻辑迁自原版）；后台扫描用
//! `std::thread` + `mpsc`（cpui 官方后台模式），代次丢弃过期结果。

use aimio_i18n::t;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use cpui::IconName;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::tokens::{NAV_PAD_X, SPACE_1, SPACE_3};
use crate::workspace;

pub(crate) mod model;
pub(crate) mod paint;
pub(crate) mod tree;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod reveal_tests;

/// 侧栏宽度范围：值来自配置层（同一真源），这里只转成界面用的 f32。
pub(crate) const SIDEBAR_WIDTH_MIN: f32 = aimio_config::SIDEBAR_WIDTH_MIN as f32;
pub(crate) const SIDEBAR_WIDTH_MAX: f32 = aimio_config::SIDEBAR_WIDTH_MAX as f32;

/// 添加一个工作区目录:入配置(去重)→ 后台重扫 → 写回配置。
pub(crate) fn add_workspace(app: &mut App, root: PathBuf) {
    let root = workspace::absolute(&workspace::native(&root));
    if !root.is_dir() {
        return;
    }
    if !app.workspaces.contains(&root) {
        app.workspaces.push(root.clone());
        app.config.workspaces.push(root.display().to_string());
        // 新工作区分配随机低饱和标识色（Q-233）；重新添加生成新色。
        aimio_workspace::workspace_color::assign_workspace_color(&mut app.config, &root);
    }
    // 第一个工作区自动成为当前显示;新工作区默认展开到根。
    if app.active_workspace.is_none() {
        app.active_workspace = Some(root.clone());
    }
    app.library_expanded = true;
    app.expanded.insert(root.clone());
    // 主动添加的工作区也记入最近使用（Phase-17 主页最近区 / 快速打开「最近」）。
    aimio_workspace::remember_workspace(&mut app.config, &root);
    save_config(app);
    // 只读工作区根下面两层（本层 + 直接子目录），深层等用户点击进入再读。
    ensure_dir_loaded(app, &root);
    app.scan_epoch += 1;
}

/// 移除一个工作区:摘除配置与内存，并级联清掉该工作区归属的派生数据：
/// 最近文档 / 最近工作区前缀、目录排序与访问记录、译文缓存桶（免费源+大模型两域）、
/// 目录树快照。不碰用户源文件与全局远程图片/模型目录缓存。
pub(crate) fn remove_workspace(app: &mut App, root: &PathBuf) {
    app.workspaces.retain(|entry| entry != root);
    app.config
        .workspaces
        .retain(|entry| Path::new(entry) != root.as_path());
    aimio_workspace::workspace_color::forget_workspace_color(&mut app.config, root);
    app.scanned.retain(|(entry, _)| entry != root.as_path());
    // 扫描树变了：可见树与派生缓存按代次重建（无后续 rescan 也要立即失效）；
    // 在途扫描作废（代次递增 + 丢通道），避免旧结果落地把已移除工作区写回。
    app.scan_generation += 1;
    app.scan_epoch += 1;
    app.scan_rx = None;
    app.scan_pending = false;
    if app.active_workspace.as_ref() == Some(root) {
        app.active_workspace = app.workspaces.first().cloned();
    }
    if app
        .workspace_detail
        .as_deref()
        .is_some_and(|detail| crate::workspace::same_path(detail, root))
    {
        app.leave_workspace_detail();
    }
    app.gallery_stack.clear();
    // 栈清空:宫格卡片缓存全部不再可见,一并回收。
    crate::gallery::data::invalidate_recent_cache(app);
    // 每目录排序覆盖与访问记录按该工作区前缀清理（审计 28·3：键是 folder_key 归一
    // 写法，无界堆积会让 config.json 膨胀、已移除工作区的目录结构永久残留）。
    // 前缀判定必须逐组件（审计 33·1）：folder_key 末尾无分隔符，纯字符串 starts_with
    // 会把兄弟目录 `d:\database` 当成 `d:\data` 的一部分连带删掉。
    let hit = |key: &String| crate::workspace::path_starts_with(Path::new(key.as_str()), root);
    app.config.gallery.folder_sorts.retain(|key, _| !hit(key));
    app.config
        .gallery
        .folder_accessed
        .retain(|key, _| !hit(key));
    // 已移除工作区不再出现在最近使用里（含其下嵌套路径）；最近文档同规则清理。
    app.config
        .recent_workspaces
        .retain(|item| !crate::workspace::path_starts_with(Path::new(&item.path), root));
    app.config
        .recent
        .retain(|item| !crate::workspace::path_starts_with(Path::new(&item.path), root));
    // 译文缓存按工作区桶存放：直接删整桶（不依赖磁盘上文档是否还在）。
    if app.config_file.is_some()
        && let Some(cache) = aimio_config::cache_dir()
    {
        aimio_workspace::remove_workspace_cache_bucket(&cache, root);
    }
    if let Some(dir) = node_root(app) {
        aimio_workspace::remove_workspace_nodes(&dir, root);
    }
    app.dir_cache
        .retain(|entry, _| !crate::workspace::path_starts_with(entry, root));
    app.sidebar_loaded
        .retain(|entry| !crate::workspace::path_starts_with(entry, root));
    app.sidebar_wants
        .retain(|entry| !crate::workspace::path_starts_with(entry, root));
    // 展开状态同规则清理（审计 35·16）：残留的话重新添加同目录时旧展开状态自动复活，
    // 与「新工作区默认展开到根」不符，还会配合幽灵节点触发「展开后不加载」。
    app.expanded
        .retain(|entry| !crate::workspace::path_starts_with(entry, root));
    save_config(app);
}

mod dir_cache;
pub(crate) use dir_cache::{
    DirLoadInflight, ensure_dir_loaded, ensure_expanded_loaded, forget_dir_cache_under, node_root,
    poll_dir_load, refresh_dir_loaded, workspace_root_for_plain,
};

pub(crate) mod tree_change;
pub(crate) use tree_change::{TreeChange, apply_tree_change};

/// 全量重扫全部工作区（仅手动重扫 / 快速打开索引按需触发；日常进入目录不调用）。
/// 一个工作线程扫全部，完成后一次回传；代次丢弃过期结果。
pub(crate) fn rescan(app: &mut App) {
    app.scan_generation += 1;
    app.full_scan_done = true;
    // 已有扫描在跑：只登记「落地后再扫一次」，避免连续文件操作叠加全量扫描。
    if app.scan_rx.is_some() {
        app.scan_pending = true;
        return;
    }
    let generation = app.scan_generation;
    let roots = app.workspaces.clone();
    let (tx, rx) = mpsc::channel();
    app.scan_rx = Some(rx);
    std::thread::spawn(move || {
        let trees: Vec<(PathBuf, workspace::ScanOutcome)> = roots
            .into_iter()
            .map(|root| {
                let tree = workspace::scan(&root);
                (root, tree)
            })
            .collect();
        let _ = tx.send((generation, trees));
    });
}

/// 每帧收割一次在途扫描;代次不匹配(期间又增删了工作区)则丢弃。
pub(crate) fn poll_scan(app: &mut App) {
    let Some(result) = app.scan_rx.as_ref().map(|rx| rx.try_recv()) else {
        return;
    };
    let (generation, trees) = match result {
        Ok(value) => value,
        Err(std::sync::mpsc::TryRecvError::Empty) => return,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            // 线程异常退出：释放通道，别让后续重扫永远卡在「在途」。
            app.scan_rx = None;
            app.scan_pending = false;
            return;
        }
    };
    app.scan_rx = None;
    if app.scan_pending {
        // 在途期间工作区 / 文件又变了：旧结果作废，按当前工作区补扫一次。
        app.scan_pending = false;
        rescan(app);
        return;
    }
    if generation == app.scan_generation {
        // 落地前按当前工作区过滤，杜绝已移除工作区经在途扫描复活。
        app.scanned = trees
            .into_iter()
            .filter(|(root, _)| app.workspaces.contains(root))
            .collect();
        // 全量重扫可能包含外部改动：两层目录缓存与节点文件整体作废，按需重读 live。
        app.dir_cache.clear();
        app.sidebar_loaded.clear();
        if app.config_file.is_some()
            && let Some(dir) = aimio_config::workspaces_data_dir()
        {
            let _ = aimio_workspace::clear_tree_snapshots(&dir);
        }
        // 新扫描树落地:文件夹卡的纸源缓存整体失效(gallery 按代次重建)。
        app.scan_epoch += 1;
    }
}

/// 侧栏:全高、纯色底分层;头部 + 工作区区(滚动)+ 底部设置。
/// 右侧发丝线由 `title_bar::sidebar_split` 画在侧栏边界上(不在这里画,避免错位)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().w_fill().h_fill().bg_muted().children(|ui| {
        render_header(ui);
        tree::render(app, ui);
        render_footer(app, ui);
    });
}

/// 头部(高 48,与主区顶栏对齐):按钮已移到主区顶栏左侧(Q-103),这里只留对齐空行。
fn render_header(ui: &mut cpui::Ui<'_>) {
    ui.row()
        .w_fill()
        .h(crate::shell::title_bar::BAR_HEIGHT)
        .drag_window()
        .children(|_| {});
}

/// 路径 → (工作区根,「目标自身 + 祖先链到根」;`chain[0]` = 归一化目标路径)。
/// 树展开与选中公用的链构造:`sync_to`(联动)与菜单「定位到侧栏」(Q-188)共用。
pub(crate) fn chain_to_root(app: &App, path: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    // 宫格栈存 canonicalize 过的路径;树与工作区用去掉 `\\?\` 前缀的普通绝对路径。
    let path = crate::workspace::absolute(path);
    let root = crate::workspace::workspace_root_for_normalized(&path, &app.workspaces)?;
    let mut chain = vec![path.clone()];
    let mut current = path.parent();
    while let Some(at) = current {
        chain.push(at.to_path_buf());
        if crate::workspace::path_eq(at, &root) {
            break;
        }
        current = at.parent();
    }
    Some((root, chain))
}

/// 宫格目录变化后让树跟随:展开到当前目录并高亮它,本工作区内其余展开项收起
/// (面包屑回退逐级收叠);其他工作区的展开状态不受影响。
///
/// 联动分档(ADR-0018):资料库分组收起时右栏导航不联动侧栏——不展开、不收起、
/// 不改选中;分组展开(用户主动点开或菜单定位)时保持原同步规则。
pub(crate) fn sync_to(app: &mut App, dir: &Path) {
    if !app.library_expanded && app.workspace_detail.is_none() {
        return;
    }
    let Some((root, path)) = chain_to_root(app, dir) else {
        return;
    };
    app.expanded.retain(|open| {
        !crate::workspace::path_starts_with(open, &root)
            || crate::workspace::path_starts_with(&path[0], open)
    });
    app.sidebar_selected = Some(path[0].clone());
    app.expanded.extend(path);
}

/// 底部:设置入口(与设置页左导航行同一标准:左缘 14、图标槽 15、间隔 8;底部留 12)。
fn render_footer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let settings = t!("workspace-settings");
    ui.column()
        .w_fill()
        .px(NAV_PAD_X)
        .pt(SPACE_1)
        .pb(SPACE_3)
        .children(|ui| {
            if crate::ui::components::nav_row(ui, IconName::Settings, settings, false, false) {
                crate::gallery::snapshot::toggle_settings_with_transition(app, ui);
            }
        });
}

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;

    #[test]
    fn sync_to_is_gated_by_library_expanded() {
        // 联动分档(ADR-0018):分组收起时 sync_to 是无操作;展开时恢复完整同步
        // (展开祖先链 + 手风琴收起本工作区其余展开项 + 选中)。
        let root = std::path::PathBuf::from("E:\\ws").join("lib");
        let sub = root.join("sub");
        let other = root.join("other");
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![root.clone()];
        app.library_expanded = false;
        sync_to(&mut app, &sub);
        assert!(
            app.expanded.is_empty(),
            "collapsed group: sync_to is a no-op"
        );
        assert!(
            app.sidebar_selected.is_none(),
            "collapsed group: sync_to must not select"
        );

        app.library_expanded = true;
        app.expanded.insert(other.clone());
        sync_to(&mut app, &sub);
        assert!(app.expanded.contains(&sub) && app.expanded.contains(&root));
        assert!(!app.expanded.contains(&other), "accordion fold stays");
        assert_eq!(app.sidebar_selected.as_deref(), Some(sub.as_path()));
    }

    #[test]
    fn removing_workspace_drops_inflight_scan_and_filters_stale_result() {
        let base = std::env::temp_dir().join(format!(
            "aimio-scan-remove-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let removed = base.join("removed");
        let kept = base.join("kept");
        std::fs::create_dir_all(&removed).unwrap();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(removed.join("a.md"), "a").unwrap();
        std::fs::write(kept.join("b.md"), "b").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![removed.clone(), kept.clone()];
        app.config.workspaces = vec![removed.display().to_string(), kept.display().to_string()];
        app.scan_generation = 3;
        let (stale_tx, stale_rx) = mpsc::channel();
        app.scan_rx = Some(stale_rx);
        remove_workspace(&mut app, &removed);
        assert!(app.scan_rx.is_none(), "in-flight scan receiver dropped");
        assert_eq!(app.scan_generation, 4, "generation invalidated");
        assert!(
            stale_tx.send((3, Vec::new())).is_err(),
            "stale sender has no receiver"
        );

        // 即便旧结果以当前代次落地，也按当前工作区过滤掉已移除根。
        let trees = vec![
            (removed.clone(), workspace::scan(&removed)),
            (kept.clone(), workspace::scan(&kept)),
        ];
        let (tx, rx) = mpsc::channel();
        app.scan_rx = Some(rx);
        tx.send((app.scan_generation, trees)).unwrap();
        poll_scan(&mut app);
        assert!(app.scan_rx.is_none());
        assert_eq!(app.scanned.len(), 1);
        assert_eq!(app.scanned[0].0, kept);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 审计 33·1：移除 `data` 不得误删字符串前缀重叠的兄弟工作区 `database` 的
    /// 目录排序覆盖与访问记录（folder_key 末尾无分隔符，starts_with 是错误口径）。
    #[test]
    fn removing_workspace_keeps_sibling_workspaces_with_overlapping_prefix() {
        let base = std::env::temp_dir().join(format!(
            "aimio-prefix-sibling-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let data = base.join("data");
        let database = base.join("database");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&database).unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![data.clone(), database.clone()];
        let data_sub = aimio_config::folder_key(&data.join("notes"));
        let database_sub = aimio_config::folder_key(&database.join("notes"));
        app.config
            .gallery
            .folder_sorts
            .insert(database_sub.clone(), Default::default());
        app.config.gallery.folder_accessed.insert(database_sub, 42);
        app.config
            .gallery
            .folder_sorts
            .insert(data_sub.clone(), Default::default());
        app.config
            .gallery
            .folder_accessed
            .insert(data_sub.clone(), 7);

        remove_workspace(&mut app, &data);

        let kept_sorts = &app.config.gallery.folder_sorts;
        let kept_accessed = &app.config.gallery.folder_accessed;
        assert!(
            kept_sorts.contains_key(&aimio_config::folder_key(&database.join("notes"))),
            "sibling workspace `database` must keep its sort overrides"
        );
        assert_eq!(
            kept_accessed.get(&aimio_config::folder_key(&database.join("notes"))),
            Some(&42),
            "sibling workspace `database` must keep its access records"
        );
        assert!(
            !kept_sorts.contains_key(&data_sub),
            "removed root's own keys go"
        );
        assert!(!kept_accessed.contains_key(&data_sub));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 审计 35·16:移除工作区后展开状态残留——重新添加同目录时旧展开状态自动复活,
    /// 与「新工作区默认展开到根」不符。
    #[test]
    fn removing_workspace_clears_its_expanded_paths() {
        let base = std::env::temp_dir().join(format!(
            "aimio-remove-expanded-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let root = base.join("ws");
        let other = base.join("other");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![root.clone(), other.clone()];
        app.expanded.insert(root.clone());
        app.expanded.insert(root.join("sub"));
        app.expanded.insert(other.clone());

        remove_workspace(&mut app, &root);

        assert!(
            !app.expanded.contains(&root) && !app.expanded.contains(&root.join("sub")),
            "removed workspace's expanded paths go"
        );
        assert!(
            app.expanded.contains(&other),
            "sibling workspace expansion stays"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn removing_workspace_drops_its_recent_documents_but_keeps_siblings() {
        let base = std::env::temp_dir().join(format!(
            "aimio-remove-recent-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let data = base.join("data");
        let database = base.join("database");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&database).unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![data.clone(), database.clone()];
        app.config.recent = vec![
            aimio_config::RecentDocument {
                path: data.join("note.md").display().to_string(),
                opened_at: 3,
            },
            aimio_config::RecentDocument {
                path: database.join("keep.md").display().to_string(),
                opened_at: 2,
            },
        ];
        app.config.recent_workspaces = vec![aimio_config::RecentWorkspace {
            path: data.display().to_string(),
            opened_at: 1,
        }];
        remove_workspace(&mut app, &data);
        assert_eq!(app.config.recent.len(), 1, "only sibling recent survives");
        assert_eq!(
            app.config.recent[0].path,
            database.join("keep.md").display().to_string()
        );
        assert!(app.config.recent_workspaces.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}

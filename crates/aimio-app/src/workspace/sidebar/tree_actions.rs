//! 侧栏树行点击动作（Phase-8 自 tree.rs 拆出守体积）：目录展开/折叠、进入宫格与打开文档。

use std::path::PathBuf;

use crate::app::{ActiveSurface, App};

/// 资料库工作区名行点击：进入该工作区详情页（左栏切该工作区文件树 + 右栏工作区宫格），
/// 与资料库根视图点击工作区卡片/列表行同一逻辑（gallery::open 进工作区根）。
pub(super) fn open_workspace_detail(app: &mut App, root: PathBuf) {
    app.enter_library_content();
    app.enter_workspace_detail(root.clone());
    crate::gallery::open(app, root);
}

/// 单击一行：目录选中并展开 / 再点收起（不靠双击），文件打开文档（沿用旧语义）。
pub(super) fn activate(app: &mut App, path: PathBuf, is_dir: bool) {
    app.enter_library_content();
    let was_open = app.expanded.contains(&path);
    let is_root = app
        .workspaces
        .iter()
        .any(|root| crate::workspace::path_eq(root, &path));
    let was_active = app
        .active_workspace
        .as_deref()
        .is_some_and(|active| crate::workspace::path_eq(active, &path));
    if let Some(root) = crate::workspace::workspace_root_for_normalized(&path, &app.workspaces) {
        app.active_workspace = Some(root);
    }
    if is_dir {
        let current_gallery = app.active_surface() == ActiveSurface::LibraryContent
            && app.main_view == crate::app::MainView::Gallery
            && app
                .gallery_stack
                .last()
                .is_some_and(|current| crate::workspace::same_path(current, &path));
        if current_gallery {
            // 当前右栏已是该目录的宫格/列表：点击只切换侧栏展开/折叠，
            // 不重开右栏、不重置滚动、不触发转场（右栏保持静止）。
            if was_open {
                app.expanded.remove(&path);
            } else {
                app.expanded.insert(path);
            }
            return;
        }
        crate::gallery::open(app, path.clone());
        // 侧栏操作仍保持侧栏联动（宫格/列表页内的导航/打开不再回写侧栏）。
        app.sidebar_selected = Some(path.clone());
        if is_root {
            // 手风琴：点资料库条目时，其它条目的展开项一起收起。
            let workspaces = app.workspaces.clone();
            app.expanded.retain(|open| {
                !workspaces.iter().any(|root| {
                    !crate::workspace::path_eq(root, &path)
                        && crate::workspace::path_starts_with(open, root)
                })
            });
        }
        if is_root && !was_active {
            app.expanded.insert(path);
        } else if was_open {
            app.expanded.remove(&path);
        } else {
            app.expanded.insert(path);
        }
    } else {
        let same = app.active_surface() == ActiveSurface::LibraryContent
            && app.main_view == crate::app::MainView::Document
            && app
                .document_path
                .as_deref()
                .is_some_and(|current| crate::workspace::path_eq(current, &path));
        app.sidebar_selected = Some(path.clone());
        app.main_view = crate::app::MainView::Document;
        // 侧栏点文件：保持原有侧栏联动（展开父链并高亮）。
        app.suppress_sidebar_sync = false;
        app.open_document(path);
        // 未保存确认挂起时直切，避免旧画面盖住确认框；同一篇文档不重播转场。
        if !same && app.unsaved.is_none() {
            crate::gallery::transition::start(app);
        }
    }
}

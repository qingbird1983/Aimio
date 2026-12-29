//! 自研侧栏树行：固定区（分组头 / 详情根行）+ 滚动区虚拟列表（Q-237）。
//!
//! 只自研行层：虚拟列表/滚动/主题由 cpui 提供。行模型的固定区/滚动区拆分纯逻辑在
//! `aimio-workspace::sidebar::split_sections`；单行渲染与交互收集在 [`tree_row`]；
//! 本文件只做流程编排：折叠进度、行构建、选中高亮块坐标系（固定区行 + 滚动区行）、
//! reveal 定位与点击/动作消费。

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use cpui::{Color, Ui};

use crate::app::{ActiveSurface, App};
use crate::shell::menu::{MenuAction, MenuState};
use crate::ui::motion;
use crate::workspace::Kind;
use crate::workspace::sidebar::model::{self, RowKey, RowKind};
use crate::workspace::sidebar::paint::PaintContext;

use self::tree_row::{RowClick, RowScope, render_one};

/// 可展开路径候选集合（上一帧；驱动 `motion::fold` 折叠进度）。
const FOLD_PATHS_KEY: &str = "sidebar-fold-paths";
/// 滚动区各行上一帧的实际行高（选中高亮块的内容坐标前缀和用）。
const ROW_HEIGHTS_KEY: &str = "sidebar-row-heights";

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    // 菜单「定位到侧栏」(Q-188 / ADR-0018):手风琴聚焦——分组置展开后直接走
    // `sync_to`(展开目标祖先链 + 收起本工作区其他展开项 + 选中);行号在
    // build 后算,滚动在列表 Response 就绪后执行。
    let mut reveal_target = app.sidebar_reveal.take();
    // 扫描在途时详情首行刷新按钮循环旋转，扫描结束即停（Q-234）。
    let scanning = app.scan_rx.is_some();
    if let Some(target) = &reveal_target {
        let chain = crate::workspace::sidebar::chain_to_root(app, target);
        if let Some((root, _)) = &chain {
            let stays_in_detail = app
                .workspace_detail
                .as_deref()
                .is_some_and(|detail| crate::workspace::same_path(detail, root));
            if !stays_in_detail {
                // 资料库列表不再有文件树：定位到目标 = 进入该工作区详情侧栏并展开目标链。
                app.enter_workspace_detail(crate::workspace::plain(root));
            }
            crate::workspace::sidebar::sync_to(app, target);
        } else {
            // 目标不在任何工作区内:忽略请求。
            reveal_target = None;
        }
    }
    let expanded_target = app.expanded.clone();
    // 折叠进度走 `motion::fold`(新 key 直接到目标;theme.motion=0 即终态)。
    let mut candidates = ui.local_mut(FOLD_PATHS_KEY, BTreeSet::<PathBuf>::new, |paths| {
        paths.clone()
    });
    candidates.extend(expanded_target.iter().cloned());
    candidates.extend(app.workspaces.iter().cloned());
    let mut shown: HashMap<PathBuf, f32> = HashMap::new();
    let mut next_paths: BTreeSet<PathBuf> = BTreeSet::new();
    for path in &candidates {
        let open = expanded_target.contains(path);
        let share = motion::fold(ui, ("sidebar-fold", path), open);
        if open || share > 0.001 {
            shown.insert(path.clone(), share);
            next_paths.insert(path.clone());
        }
    }
    let library_share = motion::fold(ui, "sidebar-library-fold", app.library_expanded);
    // 文件树只在工作区详情侧栏且侧栏可见时按需加载（Q-211 / 规范 12）：
    // 资料库列表只显示工作区名，不读盘。
    if app.workspace_detail.is_some() && app.sidebar_visible(ui.window_size().0) {
        crate::workspace::filter::ensure_visible(app);
        crate::workspace::sidebar::ensure_expanded_loaded(app);
    }
    let formats_empty = app.config.display.library.formats.is_empty();
    let rows = if let Some(root) = app.workspace_detail.clone() {
        // 工作区详情页左栏：隐藏主页/资料库分区头，只显示工作区名 + 根目录树。
        model::build_workspace_detail_rows(
            &root,
            &app.visibility.visible,
            &app.expanded,
            &shown,
            formats_empty,
        )
    } else {
        model::build_rows(
            &app.workspaces,
            app.library_expanded,
            library_share,
            formats_empty,
        )
    };
    // 滚动容器化（Q-237）：分组头 / 详情根行拆出固定区，滚动只发生在滚动区列表内。
    let sections = model::split_sections(rows);
    let scroll_rows = &sections.scroll;
    let surface = app.active_surface();
    let library_roots_selected = surface == ActiveSurface::LibraryRoots;
    let library_current = matches!(
        surface,
        ActiveSurface::LibraryRoots | ActiveSurface::LibraryContent
    );
    // 树行高亮的资料库分组上下文:内容层与根视图都在资料库分组内(Q-188:定位可
    // 从根视图触发,高亮必须可见)。
    let library_context = matches!(
        surface,
        ActiveSurface::LibraryContent | ActiveSurface::LibraryRoots
    );
    let selected_path = app.sidebar_selected.clone();
    // 当前右栏若已是某目录的宫格/列表：点击该目录行只切换侧栏展开/折叠（不动右栏）。
    let current_gallery_dir = (surface == ActiveSurface::LibraryContent
        && app.main_view == crate::app::MainView::Gallery)
        .then(|| app.gallery_stack.last().cloned())
        .flatten();
    let menu_state = MenuState {
        dir_count: app.dir_count(),
    };
    // 工作区标识色表与切换面板候选（Q-233）：用 app.workspaces 顺序，颜色按配置（缺色回退）。
    // 色表随（扫描代次, 工作区数）缓存进 ui.local，避免每帧重建（审计 41；键同快速打开索引）。
    let workspaces = app.workspaces.clone();
    let workspace_colors: Vec<(PathBuf, Color)> = ui.local(
        ("sidebar-workspace-colors", app.scan_epoch, workspaces.len()),
        || {
            workspaces
                .iter()
                .map(|ws| {
                    let hex =
                        aimio_workspace::workspace_color::workspace_color_hex(&app.config, ws);
                    (ws.clone(), crate::ui::tokens::workspace_color(&hex))
                })
                .collect()
        },
    );
    let config = &app.config;
    let add_hint = crate::shell::shortcuts::tooltip(
        config,
        "add-folder",
        crate::shell::shortcuts::label("add-folder"),
    );
    let mut clicks: Vec<RowClick> = Vec::new();
    let mut actions: Vec<MenuAction> = Vec::new();
    let mut pressed_nav: Option<bool> = None;

    let paint_ctx = PaintContext {
        shown: &shown,
        selected_path: &selected_path,
        library_context,
        library_roots_selected,
        library_current,
        library_turn: library_share,
        workspace_colors: &workspace_colors,
        scanning,
    };
    let row_height = ui.theme().row_height;
    // 选中高亮块跨行滑动（Q-204-J）：块在「内容坐标系」里由 `ui.spring` 追踪选中行顶部，
    // 每个可见行只画与本行相交的一段（文字之下、被行容器裁剪），随行一起滚动，
    // 无需在滚轮里算补偿。坐标系 = 固定区行 + 滚动区行（Q-237）：固定行恒 row_height
    // 且为坐标第 0 行（游走从根行滑入滚动区保持连续），滚动段行高用上一帧的实际值
    // （折叠动画中相差一帧）。
    let fixed_height = if sections.fixed.is_some() {
        row_height
    } else {
        0.
    };
    let mut heights = ui.local_mut(ROW_HEIGHTS_KEY, Vec::<f32>::new, |heights| heights.clone());
    if heights.len() != scroll_rows.len() {
        heights = vec![row_height; scroll_rows.len()];
    }
    // prefix[i] = 坐标系中滚动区第 i 行的顶（prefix[0] = 固定区高度）。
    let mut prefix = Vec::with_capacity(scroll_rows.len() + 1);
    prefix.push(fixed_height);
    for height in &heights {
        prefix.push(prefix.last().copied().unwrap_or(0.) + *height);
    }
    // 共享高亮块只追踪文件树行（工作区/条目）；分组头（主页/资料库）的当前分组底色
    // 仍由行内即时绘制，否则根视图下「资料库」头先于树行命中，块会落在分组头。
    let icon_slot = crate::ui::tokens::nav_icon_slot(&ui.theme());
    // 选中行号只由（行 kind 的 path, selected_path, library_context）决定：直接 path 比对，
    // 不再对每行构造完整 PaintRow（label/guides 克隆）（审计 41）。
    // 坐标系行号：固定区行命中 → 0；滚动区行命中 → 1 + 滚动段行号。
    let selected_index = if library_context {
        selected_path.as_ref().and_then(|selected| {
            if let Some(fixed) = &sections.fixed
                && match &fixed.kind {
                    RowKind::Workspace { root, .. } | RowKind::WorkspaceDetailRoot { root, .. } => {
                        root == selected
                    }
                    _ => false,
                }
            {
                return Some(0);
            }
            scroll_rows
                .iter()
                .position(|row| match &row.kind {
                    RowKind::Workspace { root, .. } => root == selected,
                    RowKind::Entry { path, .. } => path == selected,
                    _ => false,
                })
                .map(|index| index + 1)
        })
    } else {
        None
    };
    let selection_block = selected_index.map(|index| {
        let row_top = if index == 0 { 0. } else { prefix[index - 1] };
        let row_h = if index == 0 {
            row_height
        } else {
            heights[index - 1]
        };
        let top = ui.spring("sidebar-selected-block", row_top + 1.);
        (index, top, (row_h - 2.).max(0.))
    });
    let mut touched = vec![false; scroll_rows.len()];
    // 定位目标在滚动区可见行序列中的行号(滚动用;目标行在链展开后必在滚动区里)。
    let reveal_index = reveal_target.as_ref().and_then(|target| {
        scroll_rows.iter().position(|row| match &row.key {
            RowKey::Workspace(path) | RowKey::Entry(path) => {
                crate::workspace::same_path(path, target)
            }
            _ => false,
        })
    });
    let mut scope = RowScope {
        surface,
        current_gallery_dir: current_gallery_dir.as_deref(),
        menu_state,
        menus: &mut app.menu,
        config,
        icon_slot,
        row_height,
        add_hint: &add_hint,
        paint_ctx,
        workspaces: &workspaces,
        workspace_colors: &workspace_colors,
        clicks: &mut clicks,
        actions: &mut actions,
        pressed_nav: &mut pressed_nav,
    };
    // 固定区（Q-237）：分组头 / 详情根行在列表上方渲染一次，不随滚动移动。
    // 选中块坐标系里固定行为第 0 行：块（或其滑行中段）落在 [0, row_height) 内时传本行段。
    if let Some(fixed) = &sections.fixed {
        let selection = selection_block
            .map(
                |(_, block_top, block_height)| crate::workspace::sidebar::paint::RowSelection {
                    top: block_top,
                    height: block_height,
                },
            )
            .filter(|sel| sel.top < row_height && sel.top + sel.height > 0.);
        render_one(&mut scope, ui, fixed, row_height, selection);
    }
    // 不预留额外滚动条槽:高亮左右各留 NAV_PAD_X(14) 已把滚动条让在右侧留白里,
    // 与设置页左导航同口径(高亮不被槽挤窄)。行高随展开/折叠进度伸缩（estimated 行高）。
    let list = ui
        .list(scroll_rows.len())
        .estimated_row_height(row_height)
        .fill()
        .row_key(|index| scroll_rows[index].key.clone());
    let list_response = list.show(|ui, index| {
        let row = &scroll_rows[index];
        let row_h = (row_height * row.scale).clamp(0., row_height);
        if let Some(slot) = heights.get_mut(index) {
            *slot = row_h;
        }
        if let Some(slot) = touched.get_mut(index) {
            *slot = true;
        }
        let selection = selection_block.map(|(_, block_top, block_height)| {
            crate::workspace::sidebar::paint::RowSelection {
                top: block_top - prefix[index],
                height: block_height,
            }
        });
        render_one(&mut scope, ui, row, row_h, selection);
    });
    // 本帧不可见的行按静止行高记（折叠动画中的不可见行在滚入视口时立即校正）。
    for (slot, seen) in heights.iter_mut().zip(touched.iter()) {
        if !seen {
            *slot = row_height;
        }
    }
    ui.local_mut(ROW_HEIGHTS_KEY, Vec::<f32>::new, |stored| *stored = heights);
    // 定位滚动:滚到目标行刚好露出(行可见则不动;最小扰动,不强制居中)。
    if let Some(index) = reveal_index {
        ui.scroll_to_row(&list_response, index);
    }
    if let Some(snapshotable) = pressed_nav {
        crate::gallery::snapshot::press_nav(
            app,
            ui,
            crate::gallery::transition::Dir::Switch,
            snapshotable,
        );
    }
    // 下一帧候选：当前可见的可展开行 + 仍在动画中的路径（收起完成即退出候选）。
    for row in scroll_rows {
        let path = match &row.kind {
            RowKind::Workspace { root, .. } => Some(root),
            RowKind::Entry {
                path,
                kind: Kind::Directory,
                ..
            } => Some(path),
            _ => None,
        };
        if let Some(path) = path {
            next_paths.insert(path.clone());
        }
    }
    ui.local_mut(FOLD_PATHS_KEY, BTreeSet::new, |paths| *paths = next_paths);

    for click in clicks {
        match click {
            RowClick::LibraryChevron => {
                app.library_expanded = !app.library_expanded;
            }
            RowClick::LibraryHeader => {
                // 行本体只进资料库根视图；展开/收叠只走小三角（不在此 toggle）。
                if app.active_surface() != ActiveSurface::LibraryRoots {
                    app.enter_library_roots();
                    crate::gallery::transition::start(app);
                }
            }
            RowClick::AddFolder | RowClick::Empty => {
                app.dialogs.open(
                    ui,
                    crate::shell::dialogs::FileAction::AddFolder,
                    crate::shell::dialogs::FileRequest::Folder,
                );
            }
            RowClick::FormatEmpty => {
                crate::gallery::snapshot::open_settings_with_transition(app, ui);
                app.settings_section = crate::settings::Section::Display;
            }
            RowClick::Workspace(root) => open_workspace_detail(app, root),
            RowClick::RefreshWorkspace(root) => {
                crate::workspace::sidebar::refresh_workspace(app, root);
            }
            RowClick::CollapseAll(root) => {
                app.expanded
                    .retain(|path| !crate::workspace::path_starts_with(path, &root));
            }
            RowClick::Entry { path, is_dir } => activate(app, path, is_dir),
        }
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

#[path = "tree_row.rs"]
mod tree_row;

#[path = "tree_actions.rs"]
mod tree_actions;
use tree_actions::{activate, open_workspace_detail};

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;

//! 自研侧栏树行：虚拟列表 + 自绘行（分组头、资料库条目、扫描树、空态）。
//!
//! 只自研行层：虚拟列表/滚动/右键菜单浮层/主题由 cpui 提供；每行是一个
//! 带无障碍 TreeItem 名称的 canvas，点击与右键语义按行类型分派。

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use aimio_i18n::t;
use cpui::{Align, Color, IconName, Key, Rect, Ui};

use crate::app::{ActiveSurface, App};
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::ui::motion;
use crate::workspace::Kind;
use crate::workspace::sidebar::model::{self, RowKey, RowKind};
use crate::workspace::sidebar::paint::{
    DETAIL_TOOLBAR_WIDTH, NAV_RIGHT_INSET, PaintContext, RowSelection, paint_row, render_row,
};

/// 行尾 `+` 点击热区宽度(从右缘算起,覆盖 24 图标盒与右侧内边距)。
const PLUS_HIT_FROM_RIGHT: f32 = NAV_RIGHT_INSET + 24.;
/// 可展开路径候选集合（上一帧；驱动 `motion::fold` 折叠进度）。
const FOLD_PATHS_KEY: &str = "sidebar-fold-paths";
/// 各行上一帧的实际行高（选中高亮块的内容坐标前缀和用）。
const ROW_HEIGHTS_KEY: &str = "sidebar-row-heights";

enum RowClick {
    LibraryHeader,
    LibraryChevron,
    AddFolder,
    Empty,
    FormatEmpty,
    Workspace(PathBuf),
    RefreshWorkspace(PathBuf),
    CollapseAll(PathBuf),
    Entry { path: PathBuf, is_dir: bool },
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    // 菜单「定位到侧栏」(Q-188 / ADR-0018):手风琴聚焦——分组置展开后直接走
    // `sync_to`(展开目标祖先链 + 收起本工作区其他展开项 + 选中);行号在
    // build_rows 后算,滚动在列表 Response 就绪后执行。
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
    let menus = &mut app.menu;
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
    // 无需在滚轮里算补偿。行高用上一帧的实际值（折叠动画中相差一帧）。
    let mut heights = ui.local_mut(ROW_HEIGHTS_KEY, Vec::<f32>::new, |heights| heights.clone());
    if heights.len() != rows.len() {
        heights = vec![row_height; rows.len()];
    }
    let mut prefix = Vec::with_capacity(rows.len() + 1);
    prefix.push(0.);
    for height in &heights {
        prefix.push(prefix.last().copied().unwrap_or(0.) + *height);
    }
    // 共享高亮块只追踪文件树行（工作区/条目）；分组头（主页/资料库）的当前分组底色
    // 仍由行内即时绘制，否则根视图下「资料库」头先于树行命中，块会落在分组头。
    let icon_slot = crate::ui::tokens::nav_icon_slot(&ui.theme());
    // 选中行号只由（行 kind 的 path, selected_path, library_context）决定：直接 path 比对，
    // 不再对每行构造完整 PaintRow（label/guides 克隆）（审计 41）。
    let selected_index = if library_context {
        selected_path.as_ref().and_then(|selected| {
            rows.iter().position(|row| match &row.kind {
                RowKind::Workspace { root, .. } | RowKind::WorkspaceDetailRoot { root, .. } => {
                    root == selected
                }
                RowKind::Entry { path, .. } => path == selected,
                _ => false,
            })
        })
    } else {
        None
    };
    let selection_block = selected_index.map(|index| {
        let top = ui.spring("sidebar-selected-block", prefix[index] + 1.);
        (index, top, (heights[index] - 2.).max(0.))
    });
    let mut touched = vec![false; rows.len()];
    // 定位目标在可见行序列中的行号(滚动用;目标行在链展开后必在 rows 里)。
    let reveal_index = reveal_target.as_ref().and_then(|target| {
        rows.iter().position(|row| match &row.key {
            RowKey::Workspace(path) | RowKey::Entry(path) => {
                crate::workspace::same_path(path, target)
            }
            _ => false,
        })
    });
    // 不预留额外滚动条槽:高亮左右各留 NAV_PAD_X(14) 已把滚动条让在右侧留白里,
    // 与设置页左导航同口径(高亮不被槽挤窄)。行高随展开/折叠进度伸缩（estimated 行高）。
    let list = ui
        .list(rows.len())
        .estimated_row_height(row_height)
        .fill()
        .row_key(|index| rows[index].key.clone());
    let list_response = list.show(|ui, index| {
        let row = &rows[index];
        let row_h = (row_height * row.scale).clamp(0., row_height);
        if let Some(slot) = heights.get_mut(index) {
            *slot = row_h;
        }
        if let Some(slot) = touched.get_mut(index) {
            *slot = true;
        }
        let paint = paint_row(row, &paint_ctx);
        let is_library = matches!(&row.kind, RowKind::SectionLibrary);
        let is_detail_root = matches!(&row.kind, RowKind::WorkspaceDetailRoot { .. });
        let selection = selection_block.map(|(_, block_top, block_height)| RowSelection {
            top: block_top - prefix[index],
            height: block_height,
        });
        let view = render_row(ui, &paint, row_height, row_h, &add_hint, selection);
        let response = view.response;
        let pill_width = view.pill_width;
        let more_response = view.more_response;
        if view.plus_clicked {
            clicks.push(RowClick::AddFolder);
        }
        if let RowKind::WorkspaceDetailRoot { root, .. } = &row.kind {
            if view.refresh_clicked {
                clicks.push(RowClick::RefreshWorkspace(root.clone()));
            }
            if view.collapse_all_clicked {
                clicks.push(RowClick::CollapseAll(root.clone()));
            }
        }
        let pointer = ui.pointer();
        let rect = response.rect();
        let local_x = pointer.map(|(x, _)| x - rect.x);
        // 资料库行尾的 + 由独立按钮处理（悬停气泡/点击打开文件夹），行按下/点击不重复触发。
        let on_plus = view.plus_clicked
            || (is_library && local_x.is_some_and(|x| x >= rect.w - PLUS_HIT_FROM_RIGHT));
        // 详情首行右侧工具区（刷新 / 折叠所有目录 / 三点菜单）：点击按钮不激活行（Q-234）。
        let on_toolbar = is_detail_root
            && (view.refresh_clicked
                || view.collapse_all_clicked
                || more_response.is_some_and(|more| more.clicked())
                || local_x.is_some_and(|x| {
                    x >= rect.w - crate::ui::tokens::NAV_PAD_X - DETAIL_TOOLBAR_WIDTH
                }));
        // 资料库展开/收叠只认首列小三角热区（图标槽）；行本体只进资料库根视图。
        let on_chevron = is_library
            && !on_plus
            && local_x.is_some_and(|x| {
                let left = crate::workspace::sidebar::paint::NAV_ICON_LEFT;
                (left..=left + icon_slot).contains(&x)
            });
        let chevron_clicked = is_library && !on_plus && on_chevron && response.clicked();
        if !on_plus && !on_chevron && !on_toolbar && response.pressed() {
            // 按下登记转场意图（帧首 poll 捕获旧画面）；点击导航后 start。
            let snapshotable = match &row.kind {
                RowKind::SectionLibrary => (surface != ActiveSurface::LibraryRoots).then_some(true),
                RowKind::Workspace { .. } => Some(true),
                RowKind::Entry { path, kind, .. } => {
                    let is_current_gallery = *kind == Kind::Directory
                        && current_gallery_dir
                            .as_deref()
                            .is_some_and(|current| crate::workspace::same_path(current, path));
                    if is_current_gallery {
                        None
                    } else {
                        Some(*kind == Kind::Directory)
                    }
                }
                RowKind::LibraryEmpty
                | RowKind::LibraryFormatEmpty
                | RowKind::WorkspaceDetailRoot { .. } => None,
            };
            if let Some(snapshotable) = snapshotable {
                pressed_nav = Some(snapshotable);
            }
        }
        if chevron_clicked {
            clicks.push(RowClick::LibraryChevron);
        }
        let activated = (response.clicked() && !on_chevron)
            || ui.key_pressed_on(&response, Key::Enter)
            || ui.key_pressed_on(&response, Key::Space);
        if !on_plus && !on_toolbar && activated {
            match &row.kind {
                RowKind::SectionLibrary => clicks.push(RowClick::LibraryHeader),
                RowKind::LibraryEmpty => clicks.push(RowClick::Empty),
                RowKind::LibraryFormatEmpty => clicks.push(RowClick::FormatEmpty),
                RowKind::Workspace { root, .. } => clicks.push(RowClick::Workspace(root.clone())),
                RowKind::WorkspaceDetailRoot { .. } => {}
                RowKind::Entry { path, kind, .. } => clicks.push(RowClick::Entry {
                    path: path.clone(),
                    is_dir: *kind == Kind::Directory,
                }),
            }
        }
        // 右键菜单目标（Q-236：详情首行不再弹右键菜单——内容已归一到行尾三点菜单，
        // 资料库列表页工作区行保留右键）。
        let target = match &row.kind {
            RowKind::Workspace { root, .. } => Some(MenuTarget::Workspace(root.clone())),
            RowKind::Entry { path, kind, .. } => Some(if *kind == Kind::Directory {
                MenuTarget::Folder(path.clone())
            } else {
                MenuTarget::Document(path.clone())
            }),
            _ => None,
        };
        if let Some(target) = target {
            let items = menu::menu_items(&target, &menu_state, menu::MenuOrigin::SidebarRow);
            if let Some(action) = crate::ui::menu_system::context(ui, menus, &response, |m| {
                crate::shell::menu::fill_entries(m, &items, config);
            }) {
                actions.push(action);
            }
        }
        // 工作区详情首行（Q-233/Q-234）：胶囊点击展开切换面板（过滤当前工作区、锚定胶囊左缘）；
        // 三点菜单单独挂在「更多」按钮上，列出常见文件动作。
        if let RowKind::WorkspaceDetailRoot { root, .. } = &row.kind {
            let current_root = root.clone();
            let has_others = workspaces
                .iter()
                .any(|ws| !crate::workspace::same_path(ws, &current_root));
            if !on_toolbar && has_others {
                let anchor = Rect::new(
                    rect.x + crate::ui::tokens::NAV_PAD_X,
                    rect.y,
                    pill_width.unwrap_or((rect.w - 2. * crate::ui::tokens::NAV_PAD_X).max(0.)),
                    rect.h,
                );
                let chosen = crate::ui::menu_system::dropdown_anchored(
                    ui,
                    menus,
                    &response,
                    anchor,
                    Align::Start,
                    |m| {
                        for (index, ws) in workspaces.iter().enumerate() {
                            if crate::workspace::same_path(ws, &current_root) {
                                continue;
                            }
                            let color = workspace_colors
                                .get(index)
                                .map(|(_, color)| *color)
                                .unwrap_or_else(|| crate::ui::tokens::workspace_color(""));
                            let item =
                                crate::ui::menu_system::Item::new(aimio_workspace::root_label(ws))
                                    .dot(color);
                            m.item(item, index);
                        }
                    },
                );
                if let Some(index) = chosen
                    && let Some(ws) = workspaces.get(index)
                    && !crate::workspace::same_path(ws, &current_root)
                {
                    clicks.push(RowClick::Workspace(ws.clone()));
                }
            }
            if let Some(more) = &more_response {
                // 面板左缘对齐三点按钮左缘（Q-234）；Q-236 归一原右键菜单内容：
                // 补刷新（单根）与移除工作区。
                let picked = crate::ui::menu_system::dropdown(ui, menus, more, Align::Start, |m| {
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-refresh"))
                            .icon(IconName::Refresh),
                        0,
                    );
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-new-file"))
                            .icon(IconName::FilePlus),
                        1,
                    );
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-new-folder"))
                            .icon(IconName::FolderPlus),
                        2,
                    );
                    m.separator();
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-copy-dir-path"))
                            .icon(IconName::Copy),
                        3,
                    );
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-open-in-explorer"))
                            .icon(IconName::ExternalLink),
                        4,
                    );
                    m.separator();
                    m.item(
                        crate::ui::menu_system::Item::new(t!("workspace-remove-workspace"))
                            .icon(IconName::Close)
                            .danger(),
                        5,
                    );
                });
                if let Some(picked) = picked {
                    let action = match picked {
                        0 => MenuAction::Rescan(current_root.clone()),
                        1 => MenuAction::NewDocument(current_root.clone()),
                        2 => MenuAction::NewFolder(current_root.clone()),
                        3 => MenuAction::CopyPath(current_root.clone()),
                        4 => MenuAction::Reveal(current_root.clone()),
                        _ => MenuAction::RemoveWorkspace(current_root.clone()),
                    };
                    actions.push(action);
                }
            }
        }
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
    for row in &rows {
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

#[path = "tree_actions.rs"]
mod tree_actions;
use tree_actions::{activate, open_workspace_detail};

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;

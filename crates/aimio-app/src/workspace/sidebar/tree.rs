//! 自研侧栏树行：虚拟列表 + 自绘行（分组头、资料库条目、扫描树、空态）。
//!
//! 只自研行层：虚拟列表/滚动/右键菜单浮层/主题由 cpui 提供；每行是一个
//! 带无障碍 TreeItem 名称的 canvas，点击与右键语义按行类型分派。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::PathBuf;

use cpui::{IconName, Sizing, Ui, accesskit::Role};

use crate::app::{ActiveSurface, App};
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::ui::motion::Presence;
use crate::workspace::Kind;
use crate::workspace::sidebar::model::{self, RowKey, RowKind};
use crate::workspace::sidebar::paint::{NAV_RIGHT_INSET, PaintContext, draw_row, paint_row};

/// 行尾 `+` 点击热区宽度(从右缘算起,覆盖 24 图标盒与右侧内边距)。
const PLUS_HIT_FROM_RIGHT: f32 = NAV_RIGHT_INSET + 24.;
/// 侧栏展开/折叠进度状态（按路径持久化在 ui.local）。
const FOLD_KEY: &str = "sidebar-fold";

enum RowClick {
    Home,
    LibraryHeader,
    AddFolder,
    Empty,
    FormatEmpty,
    Workspace(PathBuf),
    Entry { path: PathBuf, is_dir: bool },
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let now = ui.elapsed();
    let motion = ui.theme().motion;
    let reduced = app.config.reduce_motion;
    // 菜单「定位到侧栏」(Q-188 / ADR-0018):手风琴聚焦——分组置展开后直接走
    // `sync_to`(展开目标祖先链 + 收起本工作区其他展开项 + 选中);行号在
    // build_rows 后算,滚动在列表 Response 就绪后执行。
    let mut reveal_target = app.sidebar_reveal.take();
    let mut reveal_fast: Vec<PathBuf> = Vec::new();
    if let Some(target) = &reveal_target {
        let chain = crate::workspace::sidebar::chain_to_root(app, target);
        if let Some((_, chain)) = &chain {
            // 链上目录(reveal 快进用;文件目标不进 expanded)。
            reveal_fast = chain[1..].to_vec();
            if target.is_dir() {
                reveal_fast.push(chain[0].clone());
            }
        }
        if chain.is_some() {
            app.library_expanded = true;
            crate::workspace::sidebar::sync_to(app, target);
        } else {
            // 目标不在任何工作区内:忽略请求。
            reveal_target = None;
        }
    }
    let expanded_target = app.expanded.clone();
    let (shown, fold_animating) =
        ui.local_mut(FOLD_KEY, HashMap::<PathBuf, Presence>::new, |states| {
            // 定位帧全部变化直接终态(展开链落 1、被收起项落 0;行高稳定,滚动才准)。
            if reveal_target.is_some() {
                for path in states.keys().cloned().collect::<Vec<_>>() {
                    if !expanded_target.contains(&path)
                        && let Some(state) = states.get_mut(&path)
                    {
                        *state = Presence::default();
                        state.update(now, motion, reduced, false);
                    }
                }
                for path in &reveal_fast {
                    if let Some(state) = states.get_mut(path) {
                        *state = Presence::default();
                        state.update(now, motion, reduced, true);
                    }
                }
            }
            let mut animating = false;
            let mut shown = HashMap::new();
            for path in &expanded_target {
                let state = states.entry(path.clone()).or_default();
                let value = state.update(now, motion, reduced, true);
                animating |= value.animating;
                shown.insert(path.clone(), value.share);
            }
            for (path, state) in states.iter_mut() {
                if expanded_target.contains(path) {
                    continue;
                }
                let value = state.update(now, motion, reduced, false);
                animating |= value.animating;
                if value.share > 0.001 {
                    shown.insert(path.clone(), value.share);
                }
            }
            (shown, animating)
        });
    if fold_animating {
        ui.request_repaint();
    }
    let library = ui.local_mut("sidebar-library-fold", Presence::default, |state| {
        if reveal_target.is_some() {
            // 定位展开资料库分组也直接终态(首次声明本就落终态;已存在状态则重建)。
            *state = Presence::default();
        }
        state.update(now, motion, reduced, app.library_expanded)
    });
    if library.animating {
        ui.request_repaint();
    }
    crate::workspace::filter::ensure_visible(app);
    let formats_empty = app.config.display.library.formats.is_empty();
    let rows = model::build_rows(
        &app.workspaces,
        &app.visibility.visible,
        &app.expanded,
        app.library_expanded,
        library.share,
        &shown,
        formats_empty,
    );
    let surface = app.active_surface();
    let home_selected = surface == ActiveSurface::Home;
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
    let config = &app.config;
    let menus = &mut app.menu;
    let add_hint =
        crate::shell::shortcuts::tooltip(config, "add_folder", t!("workspace-add-folder"));
    let mut clicks: Vec<RowClick> = Vec::new();
    let mut actions: Vec<MenuAction> = Vec::new();
    let mut pressed_nav: Option<bool> = None;

    let paint_ctx = PaintContext {
        shown: &shown,
        selected_path: &selected_path,
        library_context,
        home_selected,
        library_roots_selected,
        library_current,
        library_turn: library.share,
    };
    let row_height = ui.theme().row_height;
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
        let paint = paint_row(row, &paint_ctx);
        let label = paint.label.clone();
        let is_library = matches!(&row.kind, RowKind::SectionLibrary);
        let (response, _) = ui
            .column()
            .w_fill()
            .h(row_h)
            .overflow_hidden()
            .children_with_response(|ui| {
                let scale = ui.scale_factor();
                let response = ui
                    .canvas(Sizing::FILL, Sizing::FILL)
                    .aria_role(Role::TreeItem)
                    .aria_label(label)
                    .paint(move |p| draw_row(p, paint, row_height, scale));
                if is_library {
                    ui.column()
                        .absolute()
                        .right(NAV_RIGHT_INSET)
                        .top((row_height - 24.) / 2.)
                        .w(24.)
                        .h(24.)
                        .children(|ui| {
                            if crate::ui::components::icon_button(ui, IconName::Plus, &add_hint)
                                .clicked()
                            {
                                clicks.push(RowClick::AddFolder);
                            }
                        });
                }
                response
            });
        let pointer = ui.pointer();
        let rect = response.rect();
        let local_x = pointer.map(|(x, _)| x - rect.x);
        // 资料库行尾的 + 由独立按钮处理（悬停气泡/点击打开文件夹），行按下/点击不重复触发。
        let on_plus = is_library && local_x.is_some_and(|x| x >= rect.w - PLUS_HIT_FROM_RIGHT);
        if !on_plus && response.pressed() {
            // 按下登记转场意图（帧首 poll 捕获旧画面）；点击导航后 start。
            let snapshotable = match &row.kind {
                RowKind::SectionHome => (surface != ActiveSurface::Home).then_some(true),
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
                RowKind::LibraryEmpty | RowKind::LibraryFormatEmpty => None,
            };
            if let Some(snapshotable) = snapshotable {
                pressed_nav = Some(snapshotable);
            }
        }
        if !on_plus && response.clicked() {
            match &row.kind {
                RowKind::SectionHome => clicks.push(RowClick::Home),
                RowKind::SectionLibrary => clicks.push(RowClick::LibraryHeader),
                RowKind::LibraryEmpty => clicks.push(RowClick::Empty),
                RowKind::LibraryFormatEmpty => clicks.push(RowClick::FormatEmpty),
                RowKind::Workspace { root, .. } => clicks.push(RowClick::Workspace(root.clone())),
                RowKind::Entry { path, kind, .. } => clicks.push(RowClick::Entry {
                    path: path.clone(),
                    is_dir: *kind == Kind::Directory,
                }),
            }
        }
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
    });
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
    // 可见的可展开行登记进进度表（初始为收起），点击展开时才有 0 → 1 的过渡。
    ui.local_mut(FOLD_KEY, HashMap::<PathBuf, Presence>::new, |states| {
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
            if let Some(path) = path
                && !states.contains_key(path)
            {
                let mut presence = Presence::default();
                presence.update(now, motion, reduced, expanded_target.contains(path));
                states.insert(path.clone(), presence);
            }
        }
    });

    for click in clicks {
        match click {
            RowClick::Home => {
                app.enter_home();
                crate::gallery::transition::start(app);
            }
            RowClick::LibraryHeader => {
                if app.active_surface() == ActiveSurface::LibraryRoots {
                    app.library_expanded = !app.library_expanded;
                } else {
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
            RowClick::Workspace(root) => activate(app, root, true),
            RowClick::Entry { path, is_dir } => activate(app, path, is_dir),
        }
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

#[path = "tree_actions.rs"]
mod tree_actions;
use tree_actions::activate;

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;

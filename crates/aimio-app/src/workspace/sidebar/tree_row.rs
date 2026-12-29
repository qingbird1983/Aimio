//! 侧栏单行渲染与交互收集（自 `tree.rs` 外移守 600 行，Q-237）。
//!
//! 固定区行与滚动区行共用同一条「渲染 + 交互」路径：绘制交 `paint::render_row`，
//! 点击/小三角/行尾 +/详情工具区/右键菜单/胶囊切换面板在此收集成
//! [`RowClick`] / `MenuAction` / 转场意图，消费统一在 `tree::render` 末尾。

use std::path::{Path, PathBuf};

use aimio_i18n::t;
use cpui::{Align, Color, IconName, Key, Rect, Ui};

use crate::app::ActiveSurface;
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::workspace::Kind;
use crate::workspace::sidebar::model::{Row, RowKind};
use crate::workspace::sidebar::paint::{
    DETAIL_TOOLBAR_WIDTH, NAV_RIGHT_INSET, PaintContext, RowSelection, paint_row, render_row,
};

/// 行尾 `+` 点击热区宽度(从右缘算起,覆盖 24 图标盒与右侧内边距)。
const PLUS_HIT_FROM_RIGHT: f32 = NAV_RIGHT_INSET + 24.;

pub(crate) enum RowClick {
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

/// 单行渲染与交互收集的共享环境（固定区与滚动区共用，Q-237）。
pub(crate) struct RowScope<'a> {
    pub(crate) surface: ActiveSurface,
    pub(crate) current_gallery_dir: Option<&'a Path>,
    pub(crate) menu_state: MenuState,
    pub(crate) menus: &'a mut crate::ui::menu_system::MenuSystem,
    pub(crate) config: &'a aimio_config::Config,
    pub(crate) icon_slot: f32,
    pub(crate) row_height: f32,
    pub(crate) add_hint: &'a str,
    pub(crate) paint_ctx: PaintContext<'a>,
    pub(crate) workspaces: &'a [PathBuf],
    pub(crate) workspace_colors: &'a [(PathBuf, Color)],
    pub(crate) clicks: &'a mut Vec<RowClick>,
    pub(crate) actions: &'a mut Vec<MenuAction>,
    pub(crate) pressed_nav: &'a mut Option<bool>,
}

/// 单行渲染 + 交互收集（固定区与滚动区共用；点击/菜单只收集，消费在 `tree::render` 末尾）。
pub(crate) fn render_one(
    scope: &mut RowScope<'_>,
    ui: &mut Ui<'_>,
    row: &Row,
    row_h: f32,
    selection: Option<RowSelection>,
) {
    let paint = paint_row(row, &scope.paint_ctx);
    let is_library = matches!(&row.kind, RowKind::SectionLibrary);
    let is_detail_root = matches!(&row.kind, RowKind::WorkspaceDetailRoot { .. });
    let view = render_row(
        ui,
        &paint,
        scope.row_height,
        row_h,
        scope.add_hint,
        selection,
    );
    let response = view.response;
    let pill_width = view.pill_width;
    let more_response = view.more_response;
    if view.plus_clicked {
        scope.clicks.push(RowClick::AddFolder);
    }
    if let RowKind::WorkspaceDetailRoot { root, .. } = &row.kind {
        if view.refresh_clicked {
            scope.clicks.push(RowClick::RefreshWorkspace(root.clone()));
        }
        if view.collapse_all_clicked {
            scope.clicks.push(RowClick::CollapseAll(root.clone()));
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
            (left..=left + scope.icon_slot).contains(&x)
        });
    let chevron_clicked = is_library && !on_plus && on_chevron && response.clicked();
    if !on_plus && !on_chevron && !on_toolbar && response.pressed() {
        // 按下登记转场意图（帧首 poll 捕获旧画面）；点击导航后 start。
        let snapshotable = match &row.kind {
            RowKind::SectionLibrary => {
                (scope.surface != ActiveSurface::LibraryRoots).then_some(true)
            }
            RowKind::Workspace { .. } => Some(true),
            RowKind::Entry { path, kind, .. } => {
                let is_current_gallery = *kind == Kind::Directory
                    && scope
                        .current_gallery_dir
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
            *scope.pressed_nav = Some(snapshotable);
        }
    }
    if chevron_clicked {
        scope.clicks.push(RowClick::LibraryChevron);
    }
    let activated = (response.clicked() && !on_chevron)
        || ui.key_pressed_on(&response, Key::Enter)
        || ui.key_pressed_on(&response, Key::Space);
    if !on_plus && !on_toolbar && activated {
        match &row.kind {
            RowKind::SectionLibrary => scope.clicks.push(RowClick::LibraryHeader),
            RowKind::LibraryEmpty => scope.clicks.push(RowClick::Empty),
            RowKind::LibraryFormatEmpty => scope.clicks.push(RowClick::FormatEmpty),
            RowKind::Workspace { root, .. } => scope.clicks.push(RowClick::Workspace(root.clone())),
            RowKind::WorkspaceDetailRoot { .. } => {}
            RowKind::Entry { path, kind, .. } => scope.clicks.push(RowClick::Entry {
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
        let items = menu::menu_items(&target, &scope.menu_state, menu::MenuOrigin::SidebarRow);
        if let Some(action) = crate::ui::menu_system::context(ui, scope.menus, &response, |m| {
            crate::shell::menu::fill_entries(m, &items, scope.config);
        }) {
            scope.actions.push(action);
        }
    }
    // 工作区详情首行（Q-233/Q-234）：胶囊点击展开切换面板（过滤当前工作区、锚定胶囊左缘）；
    // 三点菜单单独挂在「更多」按钮上，列出常见文件动作。
    if let RowKind::WorkspaceDetailRoot { root, .. } = &row.kind {
        let current_root = root.clone();
        let has_others = scope
            .workspaces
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
                scope.menus,
                &response,
                anchor,
                Align::Start,
                |m| {
                    for (index, ws) in scope.workspaces.iter().enumerate() {
                        if crate::workspace::same_path(ws, &current_root) {
                            continue;
                        }
                        let color = scope
                            .workspace_colors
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
                && let Some(ws) = scope.workspaces.get(index)
                && !crate::workspace::same_path(ws, &current_root)
            {
                scope.clicks.push(RowClick::Workspace(ws.clone()));
            }
        }
        if let Some(more) = &more_response {
            // 面板左缘对齐三点按钮左缘（Q-234）；Q-236 归一原右键菜单内容：
            // 补刷新（单根）与移除工作区。
            let picked =
                crate::ui::menu_system::dropdown(ui, scope.menus, more, Align::Start, |m| {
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
                scope.actions.push(action);
            }
        }
    }
}

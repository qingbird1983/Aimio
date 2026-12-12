//! 文件夹侧栏:当前工作区树 + 其他工作区根行、添加工作区、底部设置入口。
//!
//! 结构对齐原版实物(briefs/111):侧栏占满窗口高度、自带头部;顶部右侧两个图标
//! (添加文件夹 / 收起);下面是当前工作区行(高亮、∨)+ 其内容树(缩进一级),
//! 其他工作区以根行列在内容之后(点行切换);底部齿轮「设置」。
//!
//! 扫描规则在 [`crate::workspace::scan`](纯逻辑迁自原版);后台扫描用
//! `std::thread` + `mpsc`(cpui 官方后台模式),代次丢弃过期结果。

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, MainView};
use crate::config_store::save_config;
use crate::menu::{self, MenuAction, MenuTarget};
use crate::tokens::{RADIUS_ITEM, SPACE_1, SPACE_2};
use crate::workspace::{self, Entry, Kind};

/// 侧栏宽度上限(与配置钳位一致;原版 rail 常量)。
pub(crate) const SIDEBAR_WIDTH_MIN: f32 = 240.;
pub(crate) const SIDEBAR_WIDTH_MAX: f32 = 800.;

/// 添加一个工作区目录:入配置(去重)→ 后台重扫 → 写回配置。
pub(crate) fn add_workspace(app: &mut App, root: PathBuf) {
    let root = workspace::absolute(&workspace::native(&root));
    if !root.is_dir() {
        return;
    }
    if !app.workspaces.contains(&root) {
        app.workspaces.push(root.clone());
        app.config.workspaces.push(root.display().to_string());
        save_config(app);
    }
    // 第一个工作区自动成为当前显示;新工作区默认展开到根。
    if app.active_workspace.is_none() {
        app.active_workspace = Some(root.clone());
    }
    app.expanded.insert(root.clone());
    rescan(app);
}

/// 移除一个工作区:摘除配置与内存;派生缓存清理随 M3 接入(译文缓存 purge)。
pub(crate) fn remove_workspace(app: &mut App, root: &PathBuf) {
    app.workspaces.retain(|entry| entry != root);
    app.config
        .workspaces
        .retain(|entry| Path::new(entry) != root.as_path());
    app.scanned.retain(|(entry, _)| entry != root);
    if app.active_workspace.as_ref() == Some(root) {
        app.active_workspace = app.workspaces.first().cloned();
    }
    app.gallery_stack.clear();
    save_config(app);
}

/// 后台重扫全部工作区(一个工作线程扫全部;完成后一次回传)。
pub(crate) fn rescan(app: &mut App) {
    app.scan_generation += 1;
    let generation = app.scan_generation;
    let roots = app.workspaces.clone();
    let (tx, rx) = mpsc::channel();
    app.scan_rx = Some(rx);
    std::thread::spawn(move || {
        let trees: Vec<(PathBuf, Vec<Entry>)> = roots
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
    let Some(rx) = app.scan_rx.as_ref() else {
        return;
    };
    let Ok((generation, trees)) = rx.try_recv() else {
        return;
    };
    app.scan_rx = None;
    if generation == app.scan_generation {
        app.scanned = trees;
    }
}

/// 工作区根名(行标签与面包屑共用)。
fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

/// 侧栏:全高、纯色底分层;头部 + 工作区区(滚动)+ 底部设置。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let height = ui.window_size().1;
    ui.column().h(height).w_fill().bg_muted().children(|ui| {
        render_header(app, ui);
        render_workspaces(app, ui);
        render_footer(app, ui);
    });
    // 侧栏与内容区的分隔线(cpui 无逐边 border,用独立分隔件)。
    ui.vertical_separator();
}

/// 头部(高 48,与主区顶栏对齐):右侧添加文件夹 / 收起两个图标。
fn render_header(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let add_label = app.tr(Text::AddFolder);
    ui.row()
        .w_fill()
        .h(crate::title_bar::BAR_HEIGHT)
        .items_center()
        .justify_end()
        .gap(SPACE_1)
        .px(SPACE_2)
        .children(|ui| {
            if ui
                .button("")
                .ghost()
                .small()
                .icon(IconName::FolderPlus)
                .tooltip(add_label)
                .clicked()
            {
                ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
            }
            if ui
                .button("")
                .ghost()
                .small()
                .icon(IconName::SidebarCollapsed)
                .clicked()
            {
                app.sidebar_open = false;
            }
        });
    if let Some(paths) = ui.file_dialog_result("add-folder")
        && let Some(root) = paths.first()
    {
        add_workspace(app, root.clone());
    }
}

/// 工作区区:当前工作区行(高亮)+ 内容树(缩进一级)+ 其他工作区根行。
fn render_workspaces(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().gap(1.).p(SPACE_1).children(|ui| {
            render_active_header(app, ui);
            // 内容树缩进一级(原版:目录/文件比工作区行深 14)。
            ui.column().w_fill().pl(14.).children(|ui| {
                render_tree(app, ui);
            });
            render_other_workspaces(app, ui);
        });
    });
}

/// 当前工作区行:高亮胶囊 + 文件夹图标 + 名称 + ∨。
fn render_active_header(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(active) = app.active_workspace.clone() else {
        return;
    };
    let label = root_label(&active);
    let (row_height, chevron, selected) = (
        ui.theme().row_height,
        ui.theme().muted_foreground,
        ui.theme().secondary,
    );
    let response = ui
        .row()
        .w_fill()
        .h(row_height)
        .items_center()
        .gap(6.)
        .px(SPACE_2)
        .rounded(RADIUS_ITEM)
        .bg(selected)
        .children_with_response(|ui| {
            ui.icon(IconName::FolderOpen);
            ui.text(label).w_fill().truncate();
            ui.icon(IconName::ChevronDown).size(12.).text_color(chevron);
        })
        .1;
    // 工作区右键菜单(刷新 / 移除)。
    let mut actions: Vec<MenuAction> = Vec::new();
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let locale = app.locale;
    for item in menu::menu_items(&MenuTarget::Workspace(active), &menu_state) {
        push_menu(ui, &response, item, &mut actions, locale);
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

/// 其他工作区根行:点行切换当前工作区(原版根行列表)。
fn render_other_workspaces(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(active) = app.active_workspace.clone() else {
        return;
    };
    let others: Vec<PathBuf> = app
        .workspaces
        .iter()
        .filter(|root| **root != active)
        .cloned()
        .collect();
    if others.is_empty() {
        return;
    }
    let mut current = Some(active.clone());
    for root in others {
        let label = root_label(&root);
        ui.sidebar_item(&mut current, Some(root.clone()), label)
            .icon(IconName::Folder);
    }
    if current.as_ref() != Some(&active)
        && let Some(new) = current
    {
        app.active_workspace = Some(new);
        app.gallery_stack.clear();
    }
}

/// 底部:设置入口(齿轮 + 文案;再次点击回文档)。
fn render_footer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let settings = app.tr(Text::Settings);
    ui.column().w_fill().p(SPACE_2).children(|ui| {
        if ui
            .button(settings)
            .ghost()
            .icon(IconName::Settings)
            .w_fill()
            .clicked()
        {
            app.main_view = if app.main_view == MainView::Settings {
                MainView::Document
            } else {
                MainView::Settings
            };
        }
    });
}

/// 当前工作区的内容树:文件行点击收集后统一打开;右键菜单命中的动作渲染完统一执行。
fn render_tree(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let locale = app.locale;
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let mut open_doc: Option<PathBuf> = None;
    let mut actions: Vec<MenuAction> = Vec::new();
    {
        // 解构出树的借用面:树持有 selected/expanded,闭包只读 scanned,三者互不相交。
        let App {
            sidebar_selected,
            expanded,
            scanned,
            active_workspace,
            ..
        } = app;
        let Some(active) = active_workspace.as_ref() else {
            return;
        };
        let Some((_, entries)) = scanned.iter().find(|(root, _)| root == active) else {
            return;
        };
        ui.tree(sidebar_selected)
            .expanded(expanded)
            .children(|tree| {
                render_entries(
                    tree,
                    entries,
                    &mut open_doc,
                    &mut actions,
                    &menu_state,
                    locale,
                );
            });
    }
    if let Some(path) = open_doc {
        app.sidebar_selected = Some(path.clone());
        app.open_document(path);
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

/// 行右键菜单:cpui `context_menu` 挂在行 response 上;命中的动作收集待执行。
fn push_menu(
    ui: &mut cpui::Ui<'_>,
    response: &cpui::Response,
    entry: menu::MenuEntry,
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    let label = aimio_i18n::tr(locale, entry.label);
    ui.context_menu(response).children(|ui| {
        let item = ui.menu_item(label).icon(entry.icon);
        let item = if entry.danger { item.danger() } else { item };
        let item = item.disabled(!entry.enabled);
        if item.clicked() {
            actions.push(entry.action);
        }
        if entry.divider_after {
            ui.menu_separator();
        }
    });
}

/// 递归渲染目录树;文件行点击收集到 `open_doc`,目录行挂右键菜单。
fn render_entries(
    tree: &mut cpui::TreeUi<'_, '_, PathBuf>,
    entries: &[Entry],
    open_doc: &mut Option<PathBuf>,
    actions: &mut Vec<MenuAction>,
    menu_state: &menu::MenuState,
    locale: aimio_i18n::Locale,
) {
    for entry in entries {
        match entry.kind {
            Kind::Directory => {
                let children = entry.children.clone();
                let path = entry.path.clone();
                let response = tree
                    .item(path.clone(), entry.name.clone())
                    .icon(IconName::Folder)
                    .children(|tree| {
                        render_entries(tree, &children, open_doc, actions, menu_state, locale)
                    });
                for item in menu::menu_items(&MenuTarget::Folder(path), menu_state) {
                    push_menu(tree.ui(), &response, item, actions, locale);
                }
            }
            Kind::File => {
                let response = tree
                    .item(entry.path.clone(), entry.name.clone())
                    .icon(IconName::FileText)
                    .show();
                if response.clicked() {
                    *open_doc = Some(entry.path.clone());
                }
                for item in menu::menu_items(&MenuTarget::Document(entry.path.clone()), menu_state)
                {
                    push_menu(tree.ui(), &response, item, actions, locale);
                }
            }
        }
    }
}

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

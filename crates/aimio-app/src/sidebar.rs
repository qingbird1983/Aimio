//! 文件夹侧栏:工作区扫描(后台线程)、树渲染(cpui tree)、添加/移除工作区。
//!
//! 扫描规则在 [`crate::workspace::scan`](纯逻辑迁自原版);后台扫描用
//! `std::thread` + `mpsc`(cpui 官方后台模式),代次丢弃过期结果。
//! 侧栏动效(弹簧收放/毛玻璃)随 M6 精修;M1 先立列布局与功能。

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::App;
use crate::config_store::save_config;
use crate::menu::{self, MenuAction, MenuTarget};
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
    // 新工作区默认展开到根,树里立刻可见。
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

/// 工作区根名(树的第一层)。
fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

/// 侧栏渲染:顶部动作行 + 工作区树。宽度由根布局的列宽控制(拖宽随 M1 后半)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().h_fill().w_fill().bg_surface().children(|ui| {
        render_actions(app, ui);
        render_tree(app, ui);
    });
    // 侧栏与内容区的分隔线(cpui 无逐边 border,用独立分隔件)。
    ui.vertical_separator();
}

/// 顶部动作行:添加文件夹(系统目录选择器)+ 收起。
fn render_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.row().p(8).gap(6).children(|ui| {
        if ui
            .button(app.tr(Text::AddFolder))
            .small()
            .w_fill()
            .clicked()
        {
            ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
        }
        if ui
            .button("")
            .small()
            .ghost()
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

/// 工作区树。文件行点击收集后统一打开;右键菜单命中的动作渲染完统一执行
/// (闭包借用结束再动 app,避免借用交叠)。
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
            ..
        } = app;
        ui.tree(sidebar_selected)
            .expanded(expanded)
            .children(|tree| {
                for (root, entries) in scanned.iter() {
                    let label = root_label(root);
                    let response = tree
                        .item(root.clone(), label)
                        .icon(IconName::Folder)
                        .children(|tree| {
                            render_entries(
                                tree,
                                entries,
                                &mut open_doc,
                                &mut actions,
                                &menu_state,
                                locale,
                            )
                        });
                    for item in menu::menu_items(&MenuTarget::Workspace(root.clone()), &menu_state)
                    {
                        // 树的行在 TreeUi 里:context_menu 也走它的 ui 句柄。
                        push_menu(tree.ui(), &response, item, &mut actions, locale);
                    }
                }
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

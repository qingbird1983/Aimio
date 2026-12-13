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
/// 右侧发丝线由 `title_bar::sidebar_split` 画在侧栏边界上(不在这里画,避免错位)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().w_fill().h_fill().bg_muted().children(|ui| {
        render_header(app, ui);
        render_workspaces(app, ui);
        render_footer(app, ui);
    });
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

/// 工作区区:当前工作区行(高亮)+ 顶层目录/文件列表 + 其他工作区根行。
fn render_workspaces(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().gap(1.).p(SPACE_1).children(|ui| {
            render_active_header(app, ui);
            render_entries(app, ui);
            render_other_workspaces(app, ui);
        });
    });
}

/// 当前工作区行:与树行同一网格(12 箭头槽 + 图标 18 + 名称),高亮 28 圆角 9。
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
    let locale = app.locale;
    let hovered = ui.local_mut(("ws-hover", &active), || false, |state| *state);
    let mut dots = None;
    let mut plus = None;
    let response = ui
        .row()
        .w_fill()
        .h(row_height)
        .pr(4.)
        .children_with_response(|ui| {
            ui.row()
                .w_fill()
                .h(row_height - 2.)
                .items_center()
                .gap(4.)
                .px(6.)
                .rounded(RADIUS_ITEM)
                .bg(selected)
                .children(|ui| {
                    // 与树行对齐的箭头槽(工作区行没有展开动作)。
                    ui.column().w(12.);
                    ui.icon(IconName::FolderOpen).size(18.);
                    ui.text(label).w_fill().truncate();
                    ui.icon(IconName::ChevronDown).size(12.).text_color(chevron);
                    // 行尾「…」与「+」:悬停出现(原版工作区行口径)。
                    dots = dots_button(ui, hovered, locale);
                    plus = plus_button(ui, hovered, locale);
                });
        })
        .1;
    ui.local_mut(
        ("ws-hover", &active),
        || false,
        |state| *state = response.hovered(),
    );
    // 点当前工作区行:进入它的宫格,展开中的树同时收起(原版 sidebar.rs 口径)。
    if response.clicked() {
        if app.expanded.contains(&active) {
            app.expanded.remove(&active);
        }
        crate::gallery::open(app, active.clone());
    }
    // 工作区菜单(刷新 / 新建 / 移除),右键、行尾「…」与「+」共用一份数据。
    let mut actions: Vec<MenuAction> = Vec::new();
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let items = menu::menu_items(&MenuTarget::Workspace(active), &menu_state);
    if let Some(dots) = dots {
        popover_menu(ui, &dots, &items, &mut actions, locale);
    }
    if let Some(plus) = plus {
        let created: Vec<menu::MenuEntry> = items
            .iter()
            .filter(|item| {
                matches!(
                    item.action,
                    MenuAction::NewDocument(_) | MenuAction::NewFolder(_)
                )
            })
            .cloned()
            .collect();
        popover_menu(ui, &plus, &created, &mut actions, locale);
    }
    push_menu(ui, &response, &items, &mut actions, locale);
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
        // 点根行:切到该工作区并进入它的宫格(原版根行行为)。
        crate::gallery::open(app, new.clone());
        app.active_workspace = Some(new);
    }
}

/// 底部:设置入口(左对齐,与树行同一网格;原版齿轮 + 文字在左下)。
fn render_footer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let settings = app.tr(Text::Settings);
    let (row_height, icon, muted) = (
        ui.theme().row_height,
        IconName::Settings,
        ui.theme().muted_foreground,
    );
    ui.column().w_fill().p(SPACE_1).children(|ui| {
        let response = ui
            .row()
            .w_fill()
            .h(row_height)
            .items_center()
            .gap(6.)
            .px(8.)
            .rounded(RADIUS_ITEM)
            .children_with_response(|ui| {
                ui.icon(icon).size(16.).text_color(muted);
                ui.text(settings).muted();
            })
            .1;
        if response.clicked() {
            app.main_view = if app.main_view == MainView::Settings {
                MainView::Document
            } else {
                MainView::Settings
            };
        }
    });
}

/// 当前工作区文件树(递归展开):目录行点击展开/收起,文件行点击打开。
/// 规格(原版):行高 30 / 高亮 28 / 圆角 9 / 每级缩进 14 / 图标 18;
/// 文件图标主题蓝、目录图标灰(cpui tree 的常量改不了,故自绘)。
fn render_entries(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(active) = app.active_workspace.clone() else {
        return;
    };
    let Some(entries) = app
        .scanned
        .iter()
        .find(|(root, _)| root == &active)
        .map(|(_, entries)| entries.clone())
    else {
        return;
    };
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let locale = app.locale;
    let selected = app.sidebar_selected.clone();
    let expanded = app.expanded.clone();
    let mut open_doc: Option<PathBuf> = None;
    let mut open_gallery: Option<PathBuf> = None;
    let mut toggle: Option<PathBuf> = None;
    let mut actions: Vec<MenuAction> = Vec::new();
    render_entries_at(
        ui,
        &entries,
        0,
        &expanded,
        selected.as_deref(),
        &mut open_doc,
        &mut open_gallery,
        &mut toggle,
        &mut actions,
        &menu_state,
        locale,
    );
    if let Some(path) = open_doc {
        app.sidebar_selected = Some(path.clone());
        app.open_document(path);
    }
    if let Some(path) = toggle
        && !app.expanded.remove(&path)
    {
        app.expanded.insert(path);
    }
    // 目录整行点击:进入该目录宫格(原版 sidebar.rs 口径),并切换树的展开状态。
    if let Some(path) = open_gallery {
        crate::gallery::open(app, path);
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

/// 子树的可见行数(递归:已展开的目录算上后代),用于高度过渡的目标高度。
fn visible_rows(entries: &[Entry], expanded: &std::collections::BTreeSet<PathBuf>) -> usize {
    entries
        .iter()
        .map(|entry| {
            let children = if entry.kind == Kind::Directory && expanded.contains(&entry.path) {
                visible_rows(&entry.children, expanded)
            } else {
                0
            };
            1 + children
        })
        .sum()
}

/// 递归一层:目录展开时继续渲染子项(depth 控制缩进)。
#[allow(clippy::too_many_arguments)]
fn render_entries_at(
    ui: &mut cpui::Ui<'_>,
    entries: &[Entry],
    depth: usize,
    expanded: &std::collections::BTreeSet<PathBuf>,
    selected: Option<&Path>,
    open_doc: &mut Option<PathBuf>,
    open_gallery: &mut Option<PathBuf>,
    toggle: &mut Option<PathBuf>,
    actions: &mut Vec<MenuAction>,
    menu_state: &menu::MenuState,
    locale: aimio_i18n::Locale,
) {
    for entry in entries {
        let is_dir = entry.kind == Kind::Directory;
        let is_expanded = is_dir && expanded.contains(&entry.path);
        let is_selected = !is_dir && selected == Some(entry.path.as_path());
        let (response, dots) = entry_row(ui, entry, depth, is_expanded, is_selected, locale);
        if response.clicked() {
            if is_dir {
                // 整行可点:宫格跳到这个目录(原版口径),同时切换树的展开状态。
                *open_gallery = Some(entry.path.clone());
                *toggle = Some(entry.path.clone());
            } else {
                *open_doc = Some(entry.path.clone());
            }
        }
        // 子树高度过渡:展开 0→H,收起 H→0(原版 FOLD_MOTION 口径);动画期间仍渲染内容。
        if is_dir {
            let ratio = ui.animate(
                ("sidebar-fold", &entry.path),
                if is_expanded { 1.0 } else { 0.0 },
            );
            if is_expanded || ratio > 0.001 {
                let row_height = ui.theme().row_height;
                let total = visible_rows(&entry.children, expanded) as f32 * row_height;
                ui.column()
                    .w_fill()
                    .h(total * ratio)
                    .overflow_hidden()
                    .children(|ui| {
                        render_entries_at(
                            ui,
                            &entry.children,
                            depth + 1,
                            expanded,
                            selected,
                            open_doc,
                            open_gallery,
                            toggle,
                            actions,
                            menu_state,
                            locale,
                        );
                    });
            }
        }
        let target = if is_dir {
            MenuTarget::Folder(entry.path.clone())
        } else {
            MenuTarget::Document(entry.path.clone())
        };
        let items = menu::menu_items(&target, menu_state);
        // 行尾「…」与右键共用同一份菜单(原版 sidebar_row 口径)。
        if let Some(dots) = dots {
            popover_menu(ui, &dots, &items, actions, locale);
        }
        push_menu(ui, &response, &items, actions, locale);
    }
}

/// 一行目录 / 文件:箭头(目录,悬停才显现)+ 图标 18 + 名称;高亮 28 圆角 9、缩进 14/级。
fn entry_row(
    ui: &mut cpui::Ui<'_>,
    entry: &Entry,
    depth: usize,
    is_expanded: bool,
    selected: bool,
    locale: aimio_i18n::Locale,
) -> (cpui::Response, Option<cpui::Response>) {
    let theme = ui.theme();
    // 上一帧的悬停态(自绘行没有内置 hover 样式)。
    let hovered = ui.local_mut(entry.path.as_os_str(), || false, |hovered| *hovered);
    let (icon, color) = match entry.kind {
        Kind::Directory => (
            if is_expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            },
            theme.muted_foreground,
        ),
        Kind::File => (IconName::FileText, theme.accent),
    };
    let arrow = match entry.kind {
        Kind::Directory if is_expanded => Some(IconName::ChevronDown),
        Kind::Directory => Some(IconName::ChevronRight),
        Kind::File => None,
    };
    // 目录箭头:展开时常显(∨),收起时悬停/选中才显现;原版静态截图里看不到收起目录的箭头。
    let arrow_color = if is_expanded || hovered || selected {
        theme.muted_foreground
    } else {
        theme.muted
    };
    let row = ui
        .row()
        .w_fill()
        .h(theme.row_height)
        .items_center()
        .pl(14. * depth as f32)
        .pr(4.);
    let mut dots: Option<cpui::Response> = None;
    let response = row
        .children_with_response(|ui| {
            let inner = ui
                .row()
                .w_fill()
                .h(theme.row_height - 2.)
                .items_center()
                .gap(4.)
                .px(6.)
                .rounded(RADIUS_ITEM);
            let inner = if selected {
                inner.bg(theme.secondary)
            } else if hovered {
                inner.bg(theme.secondary.alpha(0.5))
            } else {
                inner
            };
            inner.children(|ui| {
                if let Some(arrow) = arrow {
                    ui.icon(arrow).size(12.).text_color(arrow_color);
                } else {
                    // 文件行留出箭头宽度,名称与目录行对齐。
                    ui.column().w(12.);
                }
                ui.icon(icon).size(18.).text_color(color);
                ui.text(entry.name.clone()).truncate();
                ui.spacer();
                // 行尾「…」入口:悬停 / 选中时出现(原版 sidebar_row 口径)。
                dots = dots_button(ui, hovered || selected, locale);
            });
        })
        .1;
    ui.local_mut(
        entry.path.as_os_str(),
        || false,
        |state| *state = response.hovered(),
    );
    (response, dots)
}

/// 行尾「…」入口:悬浮或选中时出现,点击展开与右键同一份菜单。
///
/// 按钮占位与非悬停时等宽,名称不被挤压;原版是行级横坐标判定,这里用按钮的点击区。
fn dots_button(
    ui: &mut cpui::Ui<'_>,
    visible: bool,
    locale: aimio_i18n::Locale,
) -> Option<cpui::Response> {
    if !visible {
        ui.column().w(24.);
        return None;
    }
    Some(
        ui.button("")
            .ghost()
            .small()
            .icon(IconName::More)
            .icon_only()
            .tooltip(aimio_i18n::tr(locale, Text::More))
            .response(),
    )
}

/// 文件夹行并列的「+」:与「…」同一套显隐,只含「新建文档 / 新建文件夹」。
fn plus_button(
    ui: &mut cpui::Ui<'_>,
    visible: bool,
    locale: aimio_i18n::Locale,
) -> Option<cpui::Response> {
    if !visible {
        ui.column().w(24.);
        return None;
    }
    let hint = aimio_i18n::tr(locale, Text::MenuNew);
    Some(
        ui.button("")
            .ghost()
            .small()
            .icon(IconName::Plus)
            .icon_only()
            .tooltip(hint)
            .response(),
    )
}

/// 把一组菜单条目渲染进 popover(与右键菜单同一份数据)。
fn popover_menu(
    ui: &mut cpui::Ui<'_>,
    trigger: &cpui::Response,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    ui.popover(trigger).children(|ui| {
        for item in items {
            let label = aimio_i18n::tr(locale, item.label);
            let entry = ui.menu_item(label).icon(item.icon).disabled(!item.enabled);
            let entry = if item.danger { entry.danger() } else { entry };
            if entry.clicked() {
                actions.push(item.action.clone());
                ui.close_popover();
            }
            if item.divider_after {
                ui.menu_separator();
            }
        }
    });
}

/// 行右键菜单:一次注册整组条目(原版是同一份菜单从指针处展开)。
fn push_menu(
    ui: &mut cpui::Ui<'_>,
    response: &cpui::Response,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    ui.context_menu(response).children(|ui| {
        for entry in items {
            let label = aimio_i18n::tr(locale, entry.label);
            let item = ui.menu_item(label).icon(entry.icon);
            let item = if entry.danger { item.danger() } else { item };
            let item = item.disabled(!entry.enabled);
            if item.clicked() {
                actions.push(entry.action.clone());
            }
            if entry.divider_after {
                ui.menu_separator();
            }
        }
    });
}

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

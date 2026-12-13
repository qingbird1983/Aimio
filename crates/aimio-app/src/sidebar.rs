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
use crate::sidebar_row::{dots_button, entry_row, plus_button, popover_menu, push_menu};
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
    let collapse_label = app.tr(Text::ToggleSidebar);
    ui.row()
        .w_fill()
        .h(crate::title_bar::BAR_HEIGHT)
        .items_center()
        .justify_end()
        .gap(SPACE_1)
        .px(SPACE_2)
        .children(|ui| {
            if crate::components::toolbar_button(ui, IconName::FolderPlus, add_label).clicked() {
                ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
            }
            if crate::components::toolbar_button(ui, IconName::SidebarCollapsed, collapse_label)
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

/// 工作区区:工作区根行按添加顺序固定排列;当前工作区行高亮,树跟在它下面,
/// 点其他行只切当前工作区,不移动行的位置。
fn render_workspaces(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().p(SPACE_1).children(|ui| {
            let roots = app.workspaces.clone();
            for root in &roots {
                let active = Some(root) == app.active_workspace.as_ref();
                workspace_row(app, ui, root, active);
                if active {
                    render_entries(app, ui);
                }
            }
        });
    });
}

/// 工作区根行:两种行共用同一网格(12 箭头槽 + 图标 18 + 名称 + 箭头),两个根
/// 左对齐;当前工作区行高亮并带展开箭头与行尾「…」「+」,其他行只有悬停底色。
fn workspace_row(app: &mut App, ui: &mut cpui::Ui<'_>, root: &Path, is_active: bool) {
    let label = root_label(root);
    let theme = ui.theme();
    let (hover_fill, selected_fill) = crate::tokens::row_fills(&theme);
    let (row_height, chevron) = (theme.row_height, theme.muted_foreground);
    // 工作区根是否展开:收起时整棵树折成这一行,展开后从顶层逐级向下。
    let open = app.expanded.contains(root);
    let locale = app.locale;
    let hovered = ui.local_mut(("ws-hover", root), || false, |state| *state);
    let mut dots = None;
    let mut plus = None;
    let response = ui
        .row()
        .w_fill()
        .h(row_height)
        .pr(4.)
        .children_with_response(|ui| {
            let inner = ui
                .row()
                .w_fill()
                .h(row_height - 2.)
                .items_center()
                .gap(4.)
                .px(6.)
                .rounded(RADIUS_ITEM)
                .text_color(if is_active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                });
            let inner = if hovered {
                inner.bg(hover_fill)
            } else if is_active {
                inner.bg(selected_fill)
            } else {
                inner
            };
            inner.children(|ui| {
                // 与树行对齐的箭头槽;只有当前工作区行画展开箭头。
                ui.column().w(12.);
                ui.icon(if is_active && open {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                })
                .size(crate::tokens::ICON_MD);
                ui.text(label).w_fill().truncate();
                if is_active {
                    ui.icon(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(crate::tokens::ICON_SM)
                    .text_color(chevron);
                    // 行尾「…」与「+」:悬停出现(原版工作区行口径)。
                    dots = dots_button(ui, hovered, locale);
                    plus = plus_button(ui, hovered, locale);
                }
            });
        })
        .1;
    ui.local_mut(
        ("ws-hover", root),
        || false,
        |state| *state = response.hovered(),
    );
    if response.clicked() {
        if is_active {
            // 当前工作区行:整棵树折成这一行 / 从顶层逐级展开;不切走当前视图。
            if !app.expanded.remove(root) {
                app.expanded.insert(root.to_path_buf());
            }
        } else {
            // 其他工作区行:切为当前工作区并进入它的宫格;行位置不变。
            app.active_workspace = Some(root.to_path_buf());
            crate::gallery::open(app, root.to_path_buf());
        }
    }
    if !is_active {
        return;
    }
    // 工作区菜单(刷新 / 新建 / 移除),右键、行尾「…」与「+」共用一份数据。
    let mut actions: Vec<MenuAction> = Vec::new();
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let items = menu::menu_items(&MenuTarget::Workspace(root.to_path_buf()), &menu_state);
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

/// 宫格目录变化后让树跟随:展开到当前目录并高亮它,本工作区内其余展开项收起
/// (面包屑回退逐级收叠);其他工作区的展开状态不受影响。
pub(crate) fn sync_to(app: &mut App, dir: &Path) {
    // 宫格栈存 canonicalize 过的路径;树与工作区用去掉 `\\?\` 前缀的普通绝对路径。
    let dir = crate::workspace::absolute(dir);
    let Some(root) = app
        .workspaces
        .iter()
        .filter(|root| dir.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
    else {
        return;
    };
    // 当前路径:工作区根 → 当前目录。
    let mut path = vec![dir.clone()];
    let mut current = dir.parent();
    while let Some(at) = current {
        path.push(at.to_path_buf());
        if at == root.as_path() {
            break;
        }
        current = at.parent();
    }
    app.expanded
        .retain(|open| !open.starts_with(&root) || path.contains(open));
    app.expanded.extend(path);
    app.sidebar_selected = Some(dir);
}

/// 底部:设置入口(左对齐,与树行同一网格;原版齿轮 + 文字在左下)。
fn render_footer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let settings = app.tr(Text::Settings);
    let theme = ui.theme();
    let (hover_fill, _) = crate::tokens::row_fills(&theme);
    let (row_height, icon, muted) = (theme.row_height, IconName::Settings, theme.muted_foreground);
    ui.column().w_fill().p(SPACE_1).children(|ui| {
        // 读与写必须在同一 parent 下(local 的键带容器 id),所以放在闭包内。
        let hovered = ui.local_mut("settings-row", || false, |state| *state);
        let row = ui
            .row()
            .w_fill()
            .h(row_height)
            .items_center()
            .gap(6.)
            .px(8.)
            .rounded(RADIUS_ITEM);
        let row = if hovered { row.bg(hover_fill) } else { row };
        let response = row
            .children_with_response(|ui| {
                ui.icon(icon).size(crate::tokens::ICON_MD).text_color(muted);
                ui.text(settings).muted();
            })
            .1;
        ui.local_mut(
            "settings-row",
            || false,
            |state| *state = response.hovered(),
        );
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
    // 工作区根收起时整棵树折成名称一行;展开后从顶层逐级向下,高度与目录折叠同一套过渡。
    let open = app.expanded.contains(&active);
    let ratio = crate::motion::fold(ui, ("sidebar-root", &active), open);
    if !open && ratio <= 0.001 {
        return;
    }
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
    let mut actions: Vec<MenuAction> = Vec::new();
    let row_height = ui.theme().row_height;
    let total = visible_rows(&entries, &expanded) as f32 * row_height;
    ui.column()
        .w_fill()
        .h(total * ratio)
        .overflow_hidden()
        .children(|ui| {
            render_entries_at(
                ui,
                &entries,
                0,
                &expanded,
                selected.as_deref(),
                &mut open_doc,
                &mut open_gallery,
                &mut actions,
                &menu_state,
                locale,
            );
        });
    if let Some(path) = open_doc {
        app.sidebar_selected = Some(path.clone());
        app.open_document(path);
    }
    // 目录整行点击:进入该目录宫格(树由宫格同步展开到该目录)。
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
    actions: &mut Vec<MenuAction>,
    menu_state: &menu::MenuState,
    locale: aimio_i18n::Locale,
) {
    for entry in entries {
        let is_dir = entry.kind == Kind::Directory;
        let is_expanded = is_dir && expanded.contains(&entry.path);
        // 宫格当前目录与当前文档都用同一个选中高亮。
        let is_selected = selected == Some(entry.path.as_path());
        let (response, dots) = entry_row(ui, entry, depth, is_expanded, is_selected, locale);
        if response.clicked() {
            if is_dir {
                // 整行可点:宫格跳到这个目录(树由宫格同步展开到该目录)。
                *open_gallery = Some(entry.path.clone());
            } else {
                *open_doc = Some(entry.path.clone());
            }
        }
        // 子树高度过渡:展开 0→H,收起 H→0(原版 FOLD_MOTION 口径);动画期间仍渲染内容。
        if is_dir {
            let ratio = crate::motion::fold(ui, ("sidebar-fold", &entry.path), is_expanded);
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

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

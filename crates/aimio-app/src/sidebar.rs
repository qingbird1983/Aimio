//! 文件夹侧栏:当前工作区树 + 其他工作区根行、添加工作区、底部设置入口。
//!
//! 结构对齐原版实物(briefs/111):侧栏占满窗口高度、自带头部;顶部右侧两个图标
//! (添加文件夹 / 收起);下面是当前工作区行(高亮、∨)+ 其内容树(缩进一级),
//! 其他工作区以根行列在内容之后(点行切换);底部齿轮「设置」。
//!
//! 扫描规则在 [`crate::workspace::scan`](纯逻辑迁自原版);后台扫描用
//! `std::thread` + `mpsc`(cpui 官方后台模式),代次丢弃过期结果。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, MainView};
use crate::config_store::save_config;
use crate::menu::{self, MenuAction, MenuTarget};
use crate::sidebar_row::{dots_button, plus_button, popover_menu, push_menu};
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

/// 一行树项(扁平化后的可见行;只带绘制/点击需要的字段,不复制子树)。
struct TreeRow {
    path: PathBuf,
    name: String,
    depth: usize,
    dir: bool,
    open: bool,
}

/// 展开后的可见行:每个工作区根 + 已展开目录的子项。
fn visible_rows(app: &App) -> Vec<TreeRow> {
    fn walk(entries: &[Entry], depth: usize, expanded: &BTreeSet<PathBuf>, out: &mut Vec<TreeRow>) {
        for entry in entries {
            let dir = entry.kind == Kind::Directory;
            let open = dir && expanded.contains(&entry.path);
            out.push(TreeRow {
                path: entry.path.clone(),
                name: entry.name.clone(),
                depth,
                dir,
                open,
            });
            if open {
                walk(&entry.children, depth + 1, expanded, out);
            }
        }
    }
    let mut rows = Vec::new();
    for root in &app.workspaces {
        let open = app.expanded.contains(root);
        rows.push(TreeRow {
            path: root.clone(),
            name: root_label(root),
            depth: 0,
            dir: true,
            open,
        });
        if open && let Some((_, entries)) = app.scanned.iter().find(|(dir, _)| dir == root) {
            walk(entries, 1, &app.expanded, &mut rows);
        }
    }
    rows
}

/// 文件树:扁平可见行 + 虚拟列表(`ui.list` 只构建视口附近的行)。
/// 行内自绘:目录悬停换成折叠三角、移走还原文件夹;点击行选中并展开/收叠,
/// 同时同步宫格;行尾悬停出现「…」「+」(右键是同一份菜单)。
fn render_workspaces(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let rows = visible_rows(app);
    let locale = app.locale;
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let selected = app.sidebar_selected.clone();
    let row_height = ui.theme().row_height;
    let mut picked: Option<usize> = None;
    let mut actions: Vec<MenuAction> = Vec::new();
    ui.list(rows.len())
        .row_height(row_height)
        .fill()
        .show(|ui, index| {
            let row = &rows[index];
            let theme = ui.theme();
            let (hover_fill, selected_fill) = crate::tokens::row_fills(&theme);
            let hovered = ui.local_mut(("tree-hover", &row.path), || false, |state| *state);
            let is_selected = selected.as_deref() == Some(row.path.as_path());
            let lit = hovered || is_selected;
            let color = if lit {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            // 悬停时文件夹位换成折叠三角,移走再还原(原版树行口径)。
            let icon = if row.dir {
                match (hovered, row.open) {
                    (true, true) => IconName::ChevronDown,
                    (true, false) => IconName::ChevronRight,
                    (false, true) => IconName::FolderOpen,
                    (false, false) => IconName::Folder,
                }
            } else {
                IconName::FileText
            };
            let target = if row.depth == 0 {
                MenuTarget::Workspace(row.path.clone())
            } else if row.dir {
                MenuTarget::Folder(row.path.clone())
            } else {
                MenuTarget::Document(row.path.clone())
            };
            let items = menu::menu_items(&target, &menu_state);
            let mut dots = None;
            let mut plus = None;
            let response = ui
                .row()
                .w_fill()
                .h(row_height)
                .pl(4. + 14. * row.depth as f32)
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
                        .text_color(color);
                    let inner = if is_selected {
                        inner.bg(selected_fill)
                    } else if hovered {
                        inner.bg(hover_fill)
                    } else {
                        inner
                    };
                    inner.children(|ui| {
                        ui.icon(icon).size(crate::tokens::ICON_MD);
                        ui.text(row.name.clone()).w_fill().truncate();
                        dots = dots_button(ui, hovered, locale);
                        if row.dir {
                            plus = plus_button(ui, hovered, locale);
                        } else {
                            ui.column().w(24.);
                        }
                    });
                })
                .1;
            ui.local_mut(
                ("tree-hover", &row.path),
                || false,
                |state| *state = response.hovered(),
            );
            let (dots_clicked, plus_clicked) = (
                dots.as_ref().is_some_and(|button| button.clicked()),
                plus.as_ref().is_some_and(|button| button.clicked()),
            );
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
            if response.clicked() && !dots_clicked && !plus_clicked {
                picked = Some(index);
            }
        });
    if let Some(index) = picked {
        let row = &rows[index];
        let path = row.path.clone();
        let (dir, was_open) = (row.dir, row.open);
        if row.depth == 0 {
            app.active_workspace = Some(path.clone());
        } else if let Some(root) = app
            .workspaces
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.as_os_str().len())
        {
            app.active_workspace = Some(root.clone());
        }
        if dir {
            // 原版口径:先进该目录宫格(树同步展开路径);已展开的再收起。
            crate::gallery::open(app, path.clone());
            if was_open {
                app.expanded.remove(&path);
            }
        } else {
            app.sidebar_selected = Some(path.clone());
            app.open_document(path);
        }
    }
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

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

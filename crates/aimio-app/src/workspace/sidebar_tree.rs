//! 文件树:cpui 原生 tree(虚拟化、内置悬停与键盘)。
//!
//! 单击行 = 选中并展开 / 再点收起,同时同步宫格或打开文档;右键是全量菜单。
//! 左右各留 4px,行高亮不贴侧栏边。

use std::path::{Path, PathBuf};

use cpui::{IconName, Ui};

use aimio_i18n::{Text, tr};

use crate::app::App;
use crate::shell::menu::{self, MenuAction, MenuTarget};
use crate::workspace::{Entry, Kind};

/// 树的左右页边:右侧给滚动条让位,左侧同样缩进以保持对称。
const PAD: f32 = 8.;

/// 文件树:工作区根与扫描树都挂在同一棵 cpui tree 上。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let roots = &app.workspaces;
    let scanned = &app.scanned;
    let locale = app.locale;
    let config = &app.config;
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let mut clicks: Vec<PathBuf> = Vec::new();
    let mut actions: Vec<MenuAction> = Vec::new();
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().p(PAD).children(|ui| {
            ui.tree(&mut app.sidebar_selected)
                .expanded(&mut app.expanded)
                .children(|tree| {
                    for root in roots {
                        let path = root.clone();
                        // 扫描被上限截断时(误加整盘做工作区),根行名后带提示(Q-083)。
                        let truncated = scanned
                            .iter()
                            .find(|(dir, _)| dir == &path)
                            .is_some_and(|(_, outcome)| outcome.truncated);
                        let label = if truncated {
                            format!("{}{}", root_label(root), tr(locale, Text::ScanTruncated))
                        } else {
                            root_label(root)
                        };
                        let response = tree
                            .item(path.clone(), label)
                            .icon(IconName::Folder)
                            .children(|tree| {
                                if let Some((_, outcome)) =
                                    scanned.iter().find(|(dir, _)| dir == &path)
                                {
                                    tree_items(
                                        tree,
                                        &outcome.entries,
                                        &menu_state,
                                        locale,
                                        config,
                                        &mut clicks,
                                        &mut actions,
                                    );
                                }
                            });
                        if response.clicked() {
                            clicks.push(path.clone());
                        }
                        let items = menu::menu_items(&MenuTarget::Workspace(path), &menu_state);
                        tree.ui().context_menu(&response).children(|ui| {
                            crate::workspace::sidebar_row::menu_items(
                                ui,
                                &items,
                                &mut actions,
                                locale,
                                config,
                            )
                        });
                    }
                });
        });
    });
    for path in clicks {
        activate(app, &path);
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

/// 扫描树的一项:目录带子项,文件是叶子;右键挂同一份菜单。
fn tree_items(
    tree: &mut cpui::TreeUi<'_, '_, PathBuf>,
    entries: &[Entry],
    menu_state: &menu::MenuState,
    locale: aimio_i18n::Locale,
    config: &aimio_config::Config,
    clicks: &mut Vec<PathBuf>,
    actions: &mut Vec<MenuAction>,
) {
    for entry in entries {
        let path = entry.path.clone();
        let item = tree
            .item(path.clone(), entry.name.clone())
            .icon(match entry.kind {
                Kind::Directory => IconName::Folder,
                Kind::File => IconName::FileText,
            });
        let response = if entry.kind == Kind::Directory {
            item.children(|tree| {
                tree_items(
                    tree,
                    &entry.children,
                    menu_state,
                    locale,
                    config,
                    clicks,
                    actions,
                );
            })
        } else {
            item.show()
        };
        if response.clicked() {
            clicks.push(path.clone());
        }
        let target = if entry.kind == Kind::Directory {
            MenuTarget::Folder(path)
        } else {
            MenuTarget::Document(path)
        };
        let items = menu::menu_items(&target, menu_state);
        tree.ui().context_menu(&response).children(|ui| {
            crate::workspace::sidebar_row::menu_items(ui, &items, actions, locale, config)
        });
    }
}

/// 单击一行:目录选中并展开 / 再点收起(不靠双击),文件打开文档。
fn activate(app: &mut App, path: &Path) {
    let dir = path.is_dir();
    let was_open = app.expanded.contains(path);
    let is_root = app.workspaces.iter().any(|root| root == path);
    let was_active = app.active_workspace.as_deref() == Some(path);
    if let Some(root) = app
        .workspaces
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
    {
        app.active_workspace = Some(root.clone());
    }
    if dir {
        // 先进该目录宫格(树同步展开路径);已展开的那一层再收起。
        crate::gallery::open(app, path.to_path_buf());
        if is_root {
            // 手风琴:点工作区根时,其它工作区的展开项一起收起。
            let workspaces = app.workspaces.clone();
            app.expanded.retain(|open| {
                !workspaces
                    .iter()
                    .any(|root| root != path && open.starts_with(root))
            });
        }
        if is_root && !was_active {
            // 切到别的工作区时总是展开它,而不是把原本展开的那行折起来。
            app.expanded.insert(path.to_path_buf());
        } else if was_open {
            app.expanded.remove(path);
        } else {
            app.expanded.insert(path.to_path_buf());
        }
    } else {
        app.sidebar_selected = Some(path.to_path_buf());
        app.open_document(path.to_path_buf());
    }
}

fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

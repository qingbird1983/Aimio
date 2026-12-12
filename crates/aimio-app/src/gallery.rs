//! 文档库宫格(M6 基础版):目录栈下钻 + 文档 / 文件夹卡片网格。
//!
//! 数据直接用 `App.scanned` 的扫描树,不重扫盘(原版口径);卡片为基础形态
//! (图标 + 名称,`children_with_response` 承载整卡点击与右键菜单)。
//! 原版的排版缩略快照(离屏渲染)降级决策见 ADR-0001,正文微缩预览与
//! 缩放过场动效随精修阶段补。

use std::path::{Path, PathBuf};

use aimio_i18n::tr;
use cpui::{IconName, Ui};

use crate::app::{App, MainView};
use crate::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::workspace::{Entry, Kind};

/// 进入某个目录的宫格(目录栈下钻;根 = 工作区根)。
pub(crate) fn open(app: &mut App, dir: PathBuf) {
    app.gallery_stack.clear();
    app.gallery_stack.push(dir);
    app.main_view = MainView::Gallery;
}

/// 宫格入口(侧栏 / 顶栏共用):栈空时从当前工作区根开始,否则回到原目录。
pub(crate) fn show(app: &mut App) {
    if app.gallery_stack.is_empty()
        && let Some(root) = app
            .active_workspace
            .clone()
            .or_else(|| app.workspaces.first().cloned())
    {
        open(app, root);
        return;
    }
    app.main_view = MainView::Gallery;
}

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 宫格页渲染:面包屑 + 卡片网格。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        // 顶面包屑:栈上的目录链(可点回退)。
        ui.row()
            .w_fill()
            .items_center()
            .gap(6)
            .px(16)
            .py(10)
            .children(|ui| {
                let mut names: Vec<String> = Vec::new();
                for (index, dir) in app.gallery_stack.iter().enumerate() {
                    if index == 0 {
                        names.push(root_label(dir));
                    } else {
                        names.push(
                            dir.file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or("")
                                .to_owned(),
                        );
                    }
                }
                let last = names.len().saturating_sub(1);
                for (index, name) in names.iter().enumerate() {
                    if index > 0 {
                        ui.icon(IconName::ChevronRight);
                    }
                    ui.text(name.clone())
                        .truncate()
                        .when(index != last, |text| text.muted());
                }
            });
        ui.separator();

        // 卡片网格:当前目录的直接子项(目录在前、文件在后,与扫描树一致)。
        let entries = entries_for(app);
        ui.grid(200.).w_fill().p(16).gap(12).children(|ui| {
            for entry in &entries {
                card(app, ui, entry);
            }
        });
    });
}

/// 工作区根的显示名(面包屑第一级)。
fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

/// 当前目录的直接子项(从扫描树摘出;目录在前)。
fn entries_for(app: &App) -> Vec<Entry> {
    let Some(dir) = current_dir(app) else {
        return Vec::new();
    };
    for (_, entries) in &app.scanned {
        if let Some(children) = subtree_for(entries, &dir) {
            let mut items = children.clone();
            items.sort_by_key(|entry| !matches!(entry.kind, Kind::Directory));
            return items;
        }
    }
    Vec::new()
}

/// 在扫描树里找 `dir` 的直接子项。
fn subtree_for<'a>(entries: &'a [Entry], dir: &Path) -> Option<&'a Vec<Entry>> {
    for entry in entries {
        if entry.path == dir {
            return Some(&entry.children);
        }
        if matches!(entry.kind, Kind::Directory)
            && let Some(found) = subtree_for(&entry.children, dir)
        {
            return Some(found);
        }
    }
    None
}

/// 一张卡片:文件夹卡(下钻)或文档卡(打开);右键菜单与侧栏同一真源。
fn card(app: &mut App, ui: &mut Ui<'_>, entry: &Entry) {
    let locale = app.locale;
    let (icon, name) = match entry.kind {
        Kind::Directory => (IconName::Folder, entry.name.clone()),
        Kind::File => (IconName::FileText, entry.name.clone()),
    };
    let theme = ui.theme();
    let ((), response) = ui
        .column()
        .w_fill()
        .p(14)
        .gap(10)
        .bg(theme.surface)
        .border(1, theme.border)
        .rounded(theme.radius_lg)
        .children_with_response(|ui| {
            ui.icon(icon);
            ui.text(name).truncate();
        });

    if response.clicked() {
        match entry.kind {
            Kind::Directory => app.gallery_stack.push(entry.path.clone()),
            Kind::File => {
                // 先回文档视图,再走打开(未保存确认在 open_document 里)。
                app.main_view = MainView::Document;
                app.open_document(entry.path.clone());
            }
        }
    }

    if response.secondary_clicked() {
        let target = match entry.kind {
            Kind::Directory => MenuTarget::Folder(entry.path.clone()),
            Kind::File => MenuTarget::Document(entry.path.clone()),
        };
        let state = MenuState {
            dir_count: app.dir_count(),
        };
        let mut actions: Vec<MenuAction> = Vec::new();
        ui.context_menu(&response).children(|ui| {
            for item in menu::menu_items(&target, &state) {
                let element = ui.menu_item(tr(locale, item.label)).icon(item.icon);
                let element = if item.danger {
                    element.danger()
                } else {
                    element
                };
                let element = element.disabled(!item.enabled);
                if element.clicked() {
                    actions.push(item.action);
                }
                if item.divider_after {
                    ui.menu_separator();
                }
            }
        });
        for action in actions {
            app.menu_action(action, ui);
        }
    }
}

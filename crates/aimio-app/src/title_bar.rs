//! 窗口壳与顶栏:侧栏全高(含自己的头部),顶栏只覆盖主区。
//!
//! 原 Aimio 隐藏系统标题栏自绘;cpui 用 `decorations(false)` 达成同一形态
//! (`integrated_title_bar` 仅 macOS 生效):拖拽区标 `.drag_window()`,
//! 窗口按钮调 `minimize_window` / `set_window_maximized` / `request_close`。
//!
//! 顶栏动作对齐原版:文档页 = 面包屑 + 布局分段 + 主题 + 更多(…)+ 窗口控制;
//! 打开文件/文件夹、宫格、设置、翻译与导出收进「更多」,不再铺满顶栏。

use aimio_i18n::Text;
use cpui::IconName;
use std::path::PathBuf;

use crate::app::{App, Layout, MainView};
use crate::document_trail::document_trail;

/// 顶栏高度(原版 title_bar 口径)。
pub(crate) const BAR_HEIGHT: f32 = 48.;

/// 侧栏拖宽落盘防抖(350ms 无变化即写配置;原版 rail 口径)。
const SIDEBAR_SAVE_DEBOUNCE: f64 = 0.35;

/// 根界面:侧栏 = 流内占位 + 左侧浮层面板 + 边界外侧拖拽把手;
/// 设置页整页替换主区(不画文档侧栏与顶栏)。
pub(crate) fn root(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let width = ui.window_size().0;
    let sidebar = app.main_view != MainView::Settings && app.sidebar_visible(width);
    ui.column().w_fill().h_fill().children(|ui| {
        // 主区(占位让位,与侧栏同宽)。
        ui.row().w_fill().h_fill().children(|ui| {
            if sidebar {
                ui.column().w(app.sidebar_width).h_fill().children(|_| {});
            }
            ui.column()
                .w_fill()
                .h_fill()
                .children(|ui| main_column(app, ui));
        });
        if sidebar {
            // 浮层面板:底色 + 右缘 1px 线,盖在占位之上(宽度由状态定,拖动即改)。
            let panel_width = app.sidebar_width;
            let panel_background = ui.theme().muted;
            let border = ui.theme().border;
            ui.row()
                .absolute()
                .left(0.)
                .top(0.)
                .bottom(0.)
                .w(panel_width)
                .children(|ui| {
                    ui.column()
                        .w_fill()
                        .h_fill()
                        .bg(panel_background)
                        .children(|ui| crate::sidebar::render(app, ui));
                    ui.column().w(1.).h_fill().bg(border).children(|_| {});
                });
            // 把手在侧栏边界外侧(躲开侧栏滚动条的命中带)。
            let grab = ui
                .column()
                .absolute()
                .left(panel_width)
                .top(0.)
                .bottom(0.)
                .w(SPLIT_GRAB)
                .children_with_response(|_| {})
                .1;
            sidebar_drag(app, ui, &grab);
        }
    });
    crate::document::render_unsaved(app, ui);
    crate::prompts::render(app, ui);
    crate::document::render_translate_prompts(app, ui);
    crate::notice::render(app, ui);
}

/// 主区:顶栏 + 当前视图内容;设置页整页替换(自带顶栏,不画文档顶栏)。
fn main_column(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.main_view == MainView::Settings {
        crate::settings::render(app, ui);
        return;
    }
    ui.column().w_fill().h_fill().children(|ui| {
        bar(app, ui);
        match app.main_view {
            MainView::Document => crate::panes::render_body(app, ui),
            MainView::Gallery => crate::gallery::render(app, ui),
            MainView::Settings => {}
        }
    });
}

/// 侧栏分隔抓取区宽度(放在侧栏右缘内侧,线贴边)。
const SPLIT_GRAB: f32 = 4.;

/// 侧栏拖宽:按下抓取区后以指针 x 定宽,释放后 350ms 落盘。
fn sidebar_drag(app: &mut App, ui: &mut cpui::Ui<'_>, response: &cpui::Response) {
    let input = ui.input();
    if response.hovered() && input.pressed {
        app.sidebar_dragging = true;
    }
    if !input.down {
        app.sidebar_dragging = false;
    }
    if app.sidebar_dragging
        && let Some((x, _)) = ui.pointer()
    {
        let width = crate::sidebar::clamp_width(x + SPLIT_GRAB / 2.);
        if width != app.sidebar_width {
            app.sidebar_width = width;
            app.sidebar_width_changed_at = Some(ui.elapsed().as_secs_f64());
        }
    }
    if !app.sidebar_dragging
        && let Some(changed_at) = app.sidebar_width_changed_at
        && ui.elapsed().as_secs_f64() - changed_at > SIDEBAR_SAVE_DEBOUNCE
    {
        app.sidebar_width_changed_at = None;
        let width = crate::sidebar::clamp_width(app.sidebar_width);
        if (app.config.sidebar_width as f32) != width {
            app.config.sidebar_width = width as u32;
            crate::config_store::save_config(app);
        }
    }
}

/// 主区顶栏:展开侧栏(仅侧栏不可见) + 面包屑 + 拖拽区 + 动作组 + 窗口控制。
fn bar(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let window_width = ui.window_size().0;
    let sidebar = app.sidebar_visible(window_width);
    // 动作按可用宽度预算逐级让位(原版 render_title_actions 口径):
    // 先舍布局分段,再舍翻译组;窗控与面包屑优先。
    let pad = if sidebar { 28. } else { 12. };
    let available = window_width - if sidebar { app.sidebar_width } else { 0. };
    let mut budget = available - pad - 40. - 132. - 168.;
    if !sidebar {
        budget -= 32.;
    }
    let show_translate = app.main_view == MainView::Document && budget >= 64.;
    let show_pane = app.main_view == MainView::Document && budget >= 64. + 13. + 100.;
    ui.row()
        .w_fill()
        .h(BAR_HEIGHT)
        .items_center()
        .gap(4.)
        .pl(pad)
        .pr(16.)
        .bg_surface()
        .children(|ui| {
            // 侧栏不可见(手动收起或窄窗)时给唯一的展开入口。
            if !sidebar && ui.button("").ghost().icon(IconName::Sidebar).clicked() {
                app.sidebar_open = true;
            }

            breadcrumb(app, ui);

            // 空白区交给系统拖拽(双击最大化由系统处理)。
            ui.column().h_fill().w_fill().drag_window();

            if app.main_view == MainView::Gallery {
                gallery_actions(app, ui);
                divider(ui);
            } else if app.main_view == MainView::Document {
                if show_pane {
                    layout_segment(app, ui);
                    divider(ui);
                }
                if show_translate {
                    crate::translate_group::progress(app, ui);
                    more_menu(app, ui);
                    divider(ui);
                }
            }
            window_controls(app, ui);
        });
}

/// 宫格顶栏动作:新建文档(+)与当前目录菜单(⋯);宫格没有布局/翻译动作。
fn gallery_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(dir) = app.gallery_stack.last().cloned() else {
        return;
    };
    let new_hint = app.tr(Text::MenuNewDocument);
    if ui
        .button("")
        .ghost()
        .icon(IconName::Plus)
        .icon_only()
        .tooltip(new_hint)
        .clicked()
    {
        app.create_document(dir.clone());
    }
    let more_hint = app.tr(Text::More);
    let trigger = ui
        .button("")
        .ghost()
        .icon(IconName::More)
        .icon_only()
        .tooltip(more_hint)
        .response();
    let dir_count = app.dir_count();
    let target = crate::menu::MenuTarget::Folder(dir);
    let state = crate::menu::MenuState { dir_count };
    let mut actions: Vec<crate::menu::MenuAction> = Vec::new();
    ui.popover(&trigger).children(|ui| {
        for item in crate::menu::menu_items(&target, &state) {
            let element = ui
                .menu_item(aimio_i18n::tr(app.locale, item.label))
                .icon(item.icon);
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

/// 组间竖线(1px × 20,左右 8;原版顶栏分组节奏)。
fn divider(ui: &mut cpui::Ui<'_>) {
    let color = ui.theme().border;
    ui.column().w(1.).h(20.).mx(8.).bg(color);
}

/// 面包屑:工作区根 → 各级目录 → 文件名;父级 muted,当前项 500。
///
/// 按可用宽度截断(≥1260 全显 / ≥900 两段 / 否则一段,截断前置 「… ›」);
/// 中间目录段可点,进入该目录的宫格(原版 title_bar 口径)。
fn breadcrumb(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let size = ui.theme().font_size_sm + 1.;
    match app.main_view {
        MainView::Settings => {
            ui.text(app.tr(Text::Settings))
                .font_medium()
                .text_size(size);
            return;
        }
        MainView::Gallery => {
            crate::gallery::breadcrumb(app, ui);
            return;
        }
        MainView::Document => {}
    }
    let Some(path) = app.document_path.clone() else {
        ui.text(app.tr(Text::NoDocumentName))
            .muted()
            .text_size(size);
        return;
    };
    let trail = document_trail(&path, &app.workspaces);
    let sidebar = app.sidebar_visible(ui.window_size().0);
    let available = ui.window_size().0 - if sidebar { app.sidebar_width } else { 0. };
    let keep = if available >= 1260. {
        usize::MAX
    } else if available >= 900. {
        2
    } else {
        1
    };
    let start = trail.len().saturating_sub(keep);
    let chevron = ui.theme().border_strong;
    let last = trail.len().saturating_sub(1);
    let mut open_dir: Option<PathBuf> = None;
    ui.row()
        .gap(6.)
        .items_center()
        .text_size(size)
        .children(|ui| {
            if start > 0 {
                ui.text("…").muted();
                ui.icon(IconName::ChevronRight)
                    .size(10.)
                    .text_color(chevron);
            }
            for (index, (label, dir)) in trail.iter().enumerate().skip(start) {
                if index > start {
                    ui.icon(IconName::ChevronRight)
                        .size(10.)
                        .text_color(chevron);
                }
                if index == last {
                    ui.text(label.clone()).font_medium().truncate();
                } else if let Some(dir) = dir {
                    // 中间目录段:可点进宫格(1 帧 hover 变色,与原版 hover 同义)。
                    let key = ("crumb", dir.clone());
                    let hovered = ui.local_mut(&key, || false, |state| *state);
                    let color = if hovered {
                        ui.theme().foreground
                    } else {
                        ui.theme().muted_foreground
                    };
                    let response = ui
                        .row()
                        .children_with_response(|ui| {
                            ui.text(label.clone()).text_color(color).truncate();
                        })
                        .1;
                    ui.local_mut(&key, || false, |state| *state = response.hovered());
                    if response.clicked() {
                        open_dir = Some(dir.clone());
                    }
                } else {
                    ui.text(label.clone()).muted().truncate();
                }
            }
        });
    if let Some(dir) = open_dir {
        crate::gallery::open(app, dir);
    }
}

/// 布局分段:源码 / 分栏 / 预览(图标 + tooltip)。
fn layout_segment(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (source, split, preview) = (
        app.tr(Text::LayoutSource),
        app.tr(Text::LayoutSplit),
        app.tr(Text::PanePreview),
    );
    ui.segmented(&mut app.layout).children(|group| {
        group
            .item(Layout::Source, source)
            .icon(IconName::Code)
            .icon_only()
            .tooltip(source);
        group
            .item(Layout::Split, split)
            .icon(IconName::SplitView)
            .icon_only()
            .tooltip(split);
        group
            .item(Layout::Preview, preview)
            .icon(IconName::Eye)
            .icon_only()
            .tooltip(preview);
    });
}

/// 更多(…):打开、宫格、设置、翻译与导出(原版收在「更多」面板里)。
fn more_menu(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let more_hint = app.tr(Text::More);
    let trigger = ui
        .button("")
        .ghost()
        .icon(IconName::More)
        .icon_only()
        .tooltip(more_hint)
        .response();
    let (open_file, add_folder, library, settings) = (
        app.tr(Text::OpenFile),
        app.tr(Text::AddFolder),
        app.tr(Text::SettingsLibrary),
        app.tr(Text::Settings),
    );
    let document = app.main_view == MainView::Document && app.document_path.is_some();
    ui.popover(&trigger).children(|ui| {
        if ui.menu_item(open_file).icon(IconName::FolderOpen).clicked() {
            ui.show_file_dialog(
                "open-file",
                cpui::FileDialog::open_file().filter("Markdown", &["md", "markdown"]),
            );
            ui.close_popover();
        }
        if ui
            .menu_item(add_folder)
            .icon(IconName::FolderPlus)
            .clicked()
        {
            ui.show_file_dialog("open-folder", cpui::FileDialog::open_folder());
            ui.close_popover();
        }
        ui.menu_separator();
        if ui.menu_item(library).icon(IconName::Modules).clicked() {
            crate::gallery::show(app);
            ui.close_popover();
        }
        if ui.menu_item(settings).icon(IconName::Settings).clicked() {
            app.main_view = if app.main_view == MainView::Settings {
                MainView::Document
            } else {
                MainView::Settings
            };
            ui.close_popover();
        }
        if document {
            ui.menu_separator();
            crate::translate_group::menu_items(app, ui);
        }
    });
    // 系统文件对话框结果(菜单里触发,收割在主区)。
    collect_dialogs(app, ui);
}

/// 对话框结果收割:打开文件 / 打开文件夹。
fn collect_dialogs(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if let Some(paths) = ui.file_dialog_result("open-file")
        && let Some(path) = paths.first()
    {
        app.open_document(path.clone());
    }
    if let Some(paths) = ui.file_dialog_result("open-folder")
        && let Some(path) = paths.first()
    {
        crate::sidebar::add_workspace(app, path.clone());
    }
}

/// 窗口控制:最小化 / 最大化还原 / 关闭。44×48 满高按钮(原版),悬停铺满,
/// 关闭悬停用危险色;关闭仍走 close_requested 拦截。
pub(crate) fn window_controls(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let maximized = ui.window_maximized();
    ui.row().items_center().gap(0.).children(|ui| {
        if control_button(ui, "win-min", IconName::Minus, false) {
            ui.minimize_window();
        }
        let icon = if maximized {
            IconName::Shrink
        } else {
            IconName::WindowMaximize
        };
        if control_button(ui, "win-max", icon, false) {
            ui.set_window_maximized(!maximized);
        }
        if control_button(ui, "win-close", IconName::Close, true) {
            crate::save::handle_close_request(app);
            // 拦下时挂起三选确认;放行时真正关窗。
            if !app.dirty && app.unsaved.is_none() {
                ui.request_close();
            }
        }
    });
}

/// 一个窗口控制按钮:44 宽、48 高(占满顶栏)、图标 14 居中;悬停背景铺满。
fn control_button(ui: &mut cpui::Ui<'_>, key: &'static str, icon: IconName, danger: bool) -> bool {
    const BUTTON_W: f32 = 44.;
    const ICON: f32 = 14.;
    let theme = ui.theme();
    let hovered = ui.local_mut(("win-control", key), || false, |hovered| *hovered);
    let background = if hovered {
        if danger {
            theme.danger
        } else {
            theme.secondary
        }
    } else {
        theme.surface
    };
    let color = if hovered && danger {
        theme.danger_foreground
    } else {
        theme.foreground
    };
    let response = ui
        .row()
        .w(BUTTON_W)
        .h(BAR_HEIGHT)
        .items_center()
        .justify_center()
        .bg(background)
        .children_with_response(|ui| {
            ui.icon(icon).size(ICON).text_color(color);
        })
        .1;
    ui.local_mut(
        ("win-control", key),
        || false,
        |state| *state = response.hovered(),
    );
    response.clicked()
}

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
use crate::workspace::document_trail::document_trail;

/// 顶栏高度(原版 title_bar 口径)。
pub(crate) const BAR_HEIGHT: f32 = 48.;

/// 侧栏拖宽落盘防抖(350ms 无变化即写配置;原版 rail 口径)。
const SIDEBAR_SAVE_DEBOUNCE: f64 = 0.35;

/// 根界面:侧栏 = 流内占位 + 左侧浮层面板 + 边界外侧拖拽把手;
/// 设置页整页替换主区(不画文档侧栏与顶栏)。
pub(crate) fn root(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let width = ui.window_size().0;
    let sidebar = app.main_view != MainView::Settings && app.sidebar_visible(width);
    // 统一开关动效:占位宽度与浮层位移共用同一条进度(关闭途中仍渲染到 0)。
    let panel_progress = crate::ui::motion::fold(ui, "sidebar", sidebar);
    let showing = sidebar || panel_progress > 0.001;
    ui.column().w_fill().h_fill().children(|ui| {
        // 主区(占位让位,宽度随开合动画伸缩)。
        ui.row().w_fill().h_fill().children(|ui| {
            if showing {
                ui.column()
                    .w(app.sidebar_width * panel_progress)
                    .h_fill()
                    .children(|_| {});
            }
            ui.column()
                .w_fill()
                .h_fill()
                .children(|ui| main_column(app, ui));
        });
        // 转场位图合成:root 层的 absolute(与侧栏浮层同基准),盖住主区。
        crate::gallery::transition::render_over(app, ui);
        if showing {
            // 浮层面板:底色 + 右缘 1px 线;收起时整体滑出到窗口左缘之外。
            let panel_width = app.sidebar_width;
            let offset = -panel_width * (1. - panel_progress);
            let panel_background = ui.theme().muted;
            let border = ui.theme().border;
            ui.row()
                .absolute()
                .left(offset)
                .top(0.)
                .bottom(0.)
                .w(panel_width)
                .children(|ui| {
                    ui.column()
                        .w_fill()
                        .h_fill()
                        .bg(panel_background)
                        .children(|ui| crate::workspace::sidebar::render(app, ui));
                    ui.column().w(1.).h_fill().bg(border).children(|_| {});
                });
            // 与 cpui 分栏把手同一套(ui/resizable.rs):5px 热区 = 1px 发丝线 + 两侧各 2px;
            // 悬停或拖动时线渐变到 accent,指针离开即退出,拖动全程保持。
            let grab = ui
                .column()
                .absolute()
                .left(offset + panel_width - 3.)
                .top(0.)
                .bottom(0.)
                .w(SPLIT_GRAB)
                .children_with_response(|_| {})
                .1;
            let active = grab.hovered() || grab.pressed();
            let glow = crate::ui::motion::hover(ui, "sidebar-grab", active);
            let theme = ui.theme();
            ui.column()
                .absolute()
                .left(offset + panel_width - 1.)
                .top(0.)
                .bottom(0.)
                .w(1.)
                .bg(theme.border.mix(theme.accent, glow))
                .children(|_| {});
            if active {
                ui.set_cursor(cpui::CursorIcon::ResizeHorizontal);
            }
            sidebar_drag(app, ui, &grab);
        }
        // 左上固定动作:覆盖在侧栏 / 主区之上,位置不随开合移动(放在最后保证最上层)。
        left_actions(app, ui);
    });
    crate::workspace::document::render_unsaved(app, ui);
    crate::shell::prompts::render(app, ui);
    crate::workspace::document::render_translate_prompts(app, ui);
    crate::shell::notice::render(app, ui);
}

/// 主区:顶栏 + 当前视图内容;设置页整页替换(自带顶栏,不画文档顶栏)。
fn main_column(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.main_view == MainView::Settings {
        crate::settings::render(app, ui);
        return;
    }
    ui.column().w_fill().h_fill().children(|ui| {
        bar(app, ui);
        // 转场动画激活:主区内容跳过真实视图,由 root 尾部的 render_over 画位图
        // 合成(§7.1;absolute 层放在 root 直接子处——深嵌套的同款声明不渲染)。
        if crate::gallery::transition::render_active(app) {
            return;
        }
        match app.main_view {
            MainView::Document => crate::workspace::panes::render_body(app, ui),
            MainView::Gallery => crate::gallery::render(app, ui),
            MainView::Settings => {}
        }
    });
}

/// 侧栏分隔抓取区:与 cpui 分栏把手同宽(1px 线 + 两侧各 2px)。
const SPLIT_GRAB: f32 = 5.;

/// 侧栏拖宽:按下抓取区后以指针 x 定宽,释放后 350ms 落盘。
fn sidebar_drag(app: &mut App, ui: &mut cpui::Ui<'_>, response: &cpui::Response) {
    let input = ui.input();
    // `pressed()` 跟随按压起点(active),指针移出把手后拖动仍继续。
    if response.pressed() {
        app.sidebar_dragging = true;
    }
    if !input.down {
        app.sidebar_dragging = false;
    }
    if app.sidebar_dragging
        && let Some((x, _)) = ui.pointer()
    {
        // 把手左缘在 `width - 1`,指针落在 x 上对应宽 x + 1。
        let width = crate::workspace::sidebar::clamp_width(x + 1.);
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
        let width = crate::workspace::sidebar::clamp_width(app.sidebar_width);
        if (app.config.sidebar_width as f32) != width {
            app.config.sidebar_width = width as u32;
            crate::settings::config_store::save_config(app);
        }
    }
}

/// 窗口左上固定动作(覆盖侧栏,不随开合移动):侧栏开关 + 当前页动作。
///
/// 文档 / 宫格 / 空白:添加文件夹;设置:返回文档。宫格收起侧栏时隐藏添加(留给宫格页的 +)。
fn shows_add(app: &App, sidebar: bool) -> bool {
    app.main_view != MainView::Gallery || sidebar
}

fn left_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let window_width = ui.window_size().0;
    // 文档侧栏与设置导航共用同一个 sidebar_open / 宽度可见性判定。
    let sidebar = app.sidebar_visible(window_width);
    let top = (BAR_HEIGHT - 32.) / 2.;
    ui.row()
        .absolute()
        .left(12.)
        .top(top)
        .gap(4.)
        .children(|ui| {
            let hint = app.tr(Text::ToggleSidebar);
            if crate::ui::components::sidebar_toggle_button(ui, !sidebar, hint).clicked() {
                app.sidebar_open = !sidebar;
            }
            if app.main_view == MainView::Settings {
                // 设置页的返回入口在左下角(与侧栏底部「设置」同位置),左上只留侧栏开关。
            } else if shows_add(app, sidebar) {
                let add_label = app.tr(Text::AddFolder);
                if crate::ui::components::toolbar_button(ui, IconName::FolderPlus, add_label)
                    .clicked()
                {
                    ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
                }
            }
        });
    if let Some(paths) = ui.file_dialog_result("add-folder")
        && let Some(root) = paths.first()
    {
        crate::workspace::sidebar::add_workspace(app, root.clone());
    }
}

/// 主区顶栏:面包屑 + 拖拽区 + 动作组 + 窗口控制(左上按钮在 root 层,Q-103)。
fn bar(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let window_width = ui.window_size().0;
    let sidebar = app.sidebar_visible(window_width);
    // 动作按可用宽度预算逐级让位(原版 render_title_actions 口径):
    // 先舍布局分段,再舍翻译组;窗控与面包屑优先。
    // 侧栏收起时左上按钮组覆盖在主区顶栏上,留出内边距;宫格收起时添加按钮隐藏,
    // 只留侧栏开关(52);其余页面留两个按钮(80)。
    let pad = if sidebar {
        10.
    } else if shows_add(app, sidebar) {
        80.
    } else {
        52.
    };
    let available = window_width - if sidebar { app.sidebar_width } else { 0. };
    // 空态(尚未打开文档):布局 / 翻译 / 更多都无对象,整组隐藏,只留窗控。
    let has_document = app.main_view == MainView::Document && app.document_path.is_some();
    let budget = available - pad - 40. - 132. - 200.;
    let show_translate = has_document && budget >= 64.;
    let show_pane = has_document && budget >= 64. + 13. + 100.;
    // 面包屑最多占用「可用宽 - 右侧全部动作(含窗口控制)」;留 160 保底。这样任何路径
    // 长度都不会把右上角的图标或 Windows 三个窗口按钮挤出窗口。
    let right_actions = 40. + 132. + 24. + 17. + 100. + 13. + 17. + 64. + 17.;
    let breadcrumb_max = (available - pad - right_actions).max(160.);
    ui.row()
        .w_fill()
        .h(BAR_HEIGHT)
        .items_center()
        .gap(4.)
        .pl(pad)
        .pr(0.)
        .bg_surface()
        .children(|ui| {
            // 侧栏收起时:动作组与面包屑之间加一根发丝竖线(侧栏展开时右缘线已起分界作用)。
            if !sidebar {
                divider(ui);
            }
            breadcrumb(app, ui, breadcrumb_max);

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
                    crate::translate::translate_group::progress(app, ui);
                    crate::translate::translate_group::retry_button(app, ui);
                    crate::translate::translate_group::toggle_button(app, ui);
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
    if crate::ui::components::toolbar_button(ui, IconName::Plus, new_hint).clicked() {
        app.create_document(dir.clone());
    }
    let more_hint = app.tr(Text::More);
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let dir_count = app.dir_count();
    let target = crate::shell::menu::MenuTarget::Folder(dir);
    let state = crate::shell::menu::MenuState { dir_count };
    let mut actions: Vec<crate::shell::menu::MenuAction> = Vec::new();
    ui.dropdown_menu(&trigger).align(align).children(|ui| {
        for item in crate::shell::menu::menu_items(&target, &state) {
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
fn breadcrumb(app: &mut App, ui: &mut cpui::Ui<'_>, max_width: f32) {
    let size = ui.theme().font_size_sm + 1.;
    match app.main_view {
        MainView::Settings => {
            ui.text(app.tr(Text::Settings)).text_size(size);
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
    let theme = ui.theme();
    let (ink, muted) = (theme.foreground, theme.muted_foreground);
    let chevron = theme.border_strong;
    let last = trail.len().saturating_sub(1);
    let mut open_dir: Option<PathBuf> = None;
    ui.row()
        .max_w(max_width)
        .gap(6.)
        .items_center()
        .text_size(size)
        .children(|ui| {
            for (index, (label, dir)) in trail.iter().enumerate() {
                if index > 0 {
                    ui.icon(IconName::ChevronRight)
                        .size(crate::ui::tokens::ICON_SM)
                        .text_color(chevron);
                }
                if index == last {
                    // 当前文件名:加深但不高亮、不加粗。
                    ui.text(label.clone()).text_color(ink).truncate();
                } else if let Some(dir) = dir {
                    // 中间目录段:可点进宫格;默认浅灰,悬停加深,无背景。
                    let key = ("crumb", dir.clone());
                    let hovered = ui.local_mut(&key, || false, |state| *state);
                    let color = if hovered { ink } else { muted };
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
                    ui.text(label.clone()).text_color(muted).truncate();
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

/// 更多(…):页面设置(页宽三档)/ 译文·对照 / 打开文件 / 保存·另存为 / 导出。
///
/// 结构取自原版 `more_menu.rs`:两条发丝线把「视图」「文档动作」分开;
/// 低频入口(添加文件夹、设置)留在侧栏,不重复进这里。
fn more_menu(app: &mut App, ui: &mut cpui::Ui<'_>) {
    use aimio_config::BodyWidth;
    let more_hint = app.tr(Text::More);
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let (page_width, translation, side_by_side, open_file) = (
        app.tr(Text::MenuPageWidth),
        app.tr(Text::TranslationView),
        app.tr(Text::TranslationSideBySideShort),
        app.tr(Text::OpenFile),
    );
    let width_labels = (
        app.tr(Text::BodyWidthStandard),
        app.tr(Text::BodyWidthWide),
        app.tr(Text::BodyWidthFull),
    );
    let (save_label, save_as_label) = (app.tr(Text::Save), app.tr(Text::SaveAs));
    let (export_label, export_to_label) = (app.tr(Text::ExportTranslation), app.tr(Text::ExportTo));
    let side = app.translation_side_by_side;
    let translation_on = app.translation_on;
    let frozen = app.layout == Layout::Source;
    let dirty = app.dirty;
    let can_save_as = app.document_path.is_some();
    let can_export = can_save_as && app.units_ready;
    // 页宽三档:与设置 › 文档 › 正文宽度同一份配置。
    let mut width = app.config.body_width;

    ui.dropdown_menu(&trigger).align(align).children(|ui| {
        // 文档页宽:标题行 + 分段选择,嵌在一级菜单里(不再有二级面板)。
        // 内边距/间距与菜单项一致(px 8、gap 8),图标才和下面的「译文」图标同一竖线。
        let (row_height, icon_size) = {
            let theme = ui.theme();
            (theme.row_height, theme.font_size + 2.)
        };
        ui.row()
            .w_fill()
            .min_h(row_height - 2.)
            .my(1.)
            .gap(8.)
            .px(8.)
            .items_center()
            .children(|ui| {
                let muted = ui.theme().muted_foreground;
                ui.icon(IconName::AngleBrackets)
                    .size(icon_size)
                    .text_color(muted);
                ui.text(page_width).muted();
            });
        // 分段底色左右各留 8:左缘贴图标左缘,右缘留同样的边距;三段等分。
        ui.column().w_fill().px(8.).children(|ui| {
            ui.segmented(&mut width).w_fill().children(|group| {
                group.item(BodyWidth::Standard, width_labels.0);
                group.item(BodyWidth::Wide, width_labels.1);
                group.item(BodyWidth::Full, width_labels.2);
            });
        });
        ui.menu_separator();
        if ui
            .menu_item(translation)
            .icon(IconName::Globe)
            .checked(translation_on && !side)
            .disabled(frozen)
            .clicked()
        {
            app.set_translation_view(false, ui);
            ui.close_popover();
        }
        if ui
            .menu_item(side_by_side)
            .icon(IconName::Compare)
            .checked(translation_on && side)
            .disabled(frozen)
            .clicked()
        {
            app.set_translation_view(true, ui);
            ui.close_popover();
        }
        ui.menu_separator();
        if ui.menu_item(open_file).icon(IconName::FolderOpen).clicked() {
            app.prompt_open_file(ui);
            ui.close_popover();
        }
        if ui
            .menu_item(save_label)
            .icon(IconName::Save)
            .disabled(!dirty)
            .clicked()
        {
            app.save();
            ui.close_popover();
        }
        if ui
            .menu_item(save_as_label)
            .icon(IconName::FilePlus)
            .disabled(!can_save_as)
            .clicked()
        {
            app.prompt_save_as(ui);
            ui.close_popover();
        }
        if ui
            .menu_item(export_label)
            .icon(IconName::Download)
            .disabled(!can_export)
            .clicked()
        {
            app.export();
            ui.close_popover();
        }
        if ui
            .menu_item(export_to_label)
            .icon(IconName::DownloadLine)
            .disabled(!can_export)
            .clicked()
        {
            app.prompt_export_to(ui);
            ui.close_popover();
        }
    });
    if width != app.config.body_width {
        app.config.body_width = width;
        crate::settings::config_store::save_config(app);
    }
    // 系统文件对话框结果(菜单里触发,收割在主区)。
    crate::shell::prompts::collect_results(app, ui);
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
            crate::files::save::handle_close_request(app);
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

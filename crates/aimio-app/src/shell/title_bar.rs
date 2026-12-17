//! 窗口壳与顶栏:侧栏全高(含自己的头部),顶栏只覆盖主区。
//!
//! 原 Aimio 隐藏系统标题栏自绘;cpui 用 `decorations(false)` 达成同一形态
//! (`integrated_title_bar` 仅 macOS 生效):拖拽区标 `.drag_window()`,
//! 窗口按钮调 `minimize_window` / `set_window_maximized` / `request_close`。
//!
//! 顶栏动作对齐原版:文档页 = 面包屑 + 布局分段 + 主题 + 更多(…)+ 窗口控制;
//! 打开文件/文件夹、宫格、设置、翻译与导出收进「更多」,不再铺满顶栏。

use aimio_i18n::t;
use cpui::IconName;
use std::path::PathBuf;

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document_trail::document_trail;

/// 顶栏高度(原版 title_bar 口径)。
pub(crate) const BAR_HEIGHT: f32 = 48.;

/// 侧栏拖宽落盘防抖(350ms 无变化即写配置;原版 rail 口径)。
const SIDEBAR_SAVE_DEBOUNCE: f64 = 0.35;

/// 根界面:侧栏 = 流内占位 + 左侧浮层面板 + 边界外侧拖拽把手;
/// 设置页整页替换主区(不画文档侧栏与顶栏)。
pub(crate) fn root(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (width, height) = ui.window_size();
    let sidebar = app.main_view != MainView::Settings && app.sidebar_visible(width);
    // 统一开关动效:出现/消失状态机给进度(关闭途中仍渲染到 0;reduce_motion 直接到终态)。
    let presence = crate::ui::motion::presence(ui, "sidebar", sidebar, app.config.reduce_motion);
    let panel_progress = presence.share;
    let showing = sidebar || panel_progress > 0.001;
    ui.column().w_fill().h_fill().children(|ui| {
        // 主区(占位让位,宽度随开合动画伸缩)。
        // 占位容器始终声明(隐藏时宽 0):收起动画结束若移除它,主区容器隐式 id 会前移,
        // 阅读滚动等局部状态整棵子树重置(页面跳回顶部)。
        ui.row().w_fill().h_fill().children(|ui| {
            let placeholder = if showing {
                app.sidebar_width * panel_progress
            } else {
                0.0
            };
            ui.column().w(placeholder).h_fill().children(|_| {});
            ui.column()
                .w_fill()
                .h_fill()
                .children(|ui| main_column(app, ui));
        });
        // 转场位图合成:root 层的 absolute(与侧栏浮层同基准),盖住主区(设置整页替换除外)。
        // 固定容器始终声明,避免转场帧新增的层改变后续侧栏容器的隐式 id 计数
        // (local 状态如树折叠动画会被重置)。
        ui.column()
            .absolute()
            .left(0.)
            .top(0.)
            .w(width)
            .h(height)
            .children(|ui| {
                if app.active_surface() != ActiveSurface::Settings {
                    crate::gallery::transition::render_over(app, ui);
                }
            });
        // 浮层面板包在始终声明的绝对容器里，避免收起后条件子节点消失导致后续
        // 兄弟容器（左上动作等）隐式 id 前移、局部状态重置。
        ui.column()
            .absolute()
            .left(0.)
            .top(0.)
            .bottom(0.)
            .w(width)
            .children(|ui| {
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
            });
        // 左上固定动作:覆盖在侧栏 / 主区之上,位置不随开合移动(放在最后保证最上层)。
        left_actions(app, ui);
    });
    // 系统文件对话框结果每帧在根层收割：不再依赖「更多」菜单是否渲染（空态/窄窗也生效）。
    crate::shell::prompts::collect_results(app, ui);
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
        // Live 无旧画面(如文档→文档):实时新页内容按曲线淡入。
        let opacity = crate::gallery::transition::live_content_opacity(app, ui.elapsed());
        ui.column()
            .w_fill()
            .h_fill()
            .opacity(opacity)
            .children(|ui| match app.active_surface() {
                ActiveSurface::Home => crate::workspace::home::render(app, ui),
                ActiveSurface::LibraryOverview => crate::workspace::library_overview::render(ui),
                ActiveSurface::LibraryContent => match app.main_view {
                    MainView::Document => crate::workspace::panes::render_body(app, ui),
                    MainView::Gallery => crate::gallery::render(app, ui),
                    MainView::Settings => {}
                },
                ActiveSurface::Settings => {}
            });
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

/// 窗口左上固定动作(覆盖侧栏,不随开合移动):侧栏开关 + 当前分组动作。
///
/// 资料库内容显示「添加文件夹」;资料库概览改用分组行尾的 + 号;主页/设置隐藏;
/// 宫格收起侧栏时隐藏添加(留给宫格页的 +)。
fn shows_add(app: &App, sidebar: bool) -> bool {
    match app.active_surface() {
        ActiveSurface::LibraryContent => app.main_view != MainView::Gallery || sidebar,
        ActiveSurface::LibraryOverview | ActiveSurface::Home | ActiveSurface::Settings => false,
    }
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
            let hint = crate::shell::shortcuts::tooltip(
                &app.config,
                "toggle_sidebar",
                t!("workspace-toggle-sidebar"),
            );
            if crate::ui::components::sidebar_toggle_button(ui, !sidebar, hint).clicked() {
                app.sidebar_open = !sidebar;
            }
            if app.main_view == MainView::Settings {
                // 设置页的返回入口在左下角(与侧栏底部「设置」同位置),左上只留侧栏开关。
            } else if shows_add(app, sidebar) {
                let add_hint = crate::shell::shortcuts::tooltip(
                    &app.config,
                    "add_folder",
                    t!("workspace-add-folder"),
                );
                if crate::ui::components::toolbar_button(ui, IconName::FolderPlus, add_hint)
                    .clicked()
                {
                    ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
                }
            }
        });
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
    let surface = app.active_surface();
    // 空态/概览/主页:布局 / 翻译 / 更多都无对象,整组隐藏,只留窗控。
    let has_document = surface == ActiveSurface::LibraryContent
        && app.main_view == MainView::Document
        && app.document_path.is_some();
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

            if surface == ActiveSurface::LibraryContent {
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
                        crate::shell::more_menu::render(app, ui);
                        divider(ui);
                    }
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
    let new_hint =
        crate::shell::shortcuts::tooltip(&app.config, "new_document", t!("workspace-new-document"));
    if crate::ui::components::toolbar_button(ui, IconName::Plus, new_hint).clicked() {
        app.create_document(dir.clone());
    }
    let more_hint = t!("menu-more");
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let dir_count = app.dir_count();
    let target = crate::shell::menu::MenuTarget::Folder(dir);
    let state = crate::shell::menu::MenuState { dir_count };
    let mut actions: Vec<crate::shell::menu::MenuAction> = Vec::new();
    let config = &app.config;
    ui.dropdown_menu(&trigger).align(align).children(|ui| {
        for entry in crate::shell::menu::menu_items(&target, &state) {
            let element = ui.menu_item(aimio_i18n::tr(entry.label)).icon(entry.icon);
            let element = match entry
                .shortcut
                .and_then(|id| crate::shell::shortcuts::hint(config, id))
            {
                Some(hint) => element.shortcut(hint),
                None => element,
            };
            let element = if entry.danger {
                element.danger()
            } else {
                element
            };
            let element = element.disabled(!entry.enabled);
            if element.clicked() {
                actions.push(entry.action.clone());
            }
            if entry.divider_after {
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
    let surface = app.active_surface();
    if matches!(
        surface,
        ActiveSurface::Home | ActiveSurface::LibraryOverview | ActiveSurface::Settings
    ) {
        let label = match surface {
            ActiveSurface::Home => crate::workspace::section::SectionId::Home.title(),
            ActiveSurface::LibraryOverview => crate::workspace::section::SectionId::Library.title(),
            _ => t!("workspace-settings"),
        };
        let size = ui.theme().font_size;
        ui.text(label).text_size(size);
        return;
    }
    let size = ui.theme().font_size_sm + 1.;
    if surface == ActiveSurface::LibraryContent && app.main_view == MainView::Gallery {
        crate::gallery::breadcrumb(app, ui);
        return;
    }
    let Some(path) = app.document_path.clone() else {
        ui.text(t!("common-no-document-name"))
            .muted()
            .text_size(size);
        return;
    };
    // 每帧渲染不重算(审计 16·7):键 = (文档路径, 工作区列表),两者都极低频变化。
    let trail = if app
        .trail_cache
        .as_ref()
        .is_some_and(|(doc, workspaces, _)| doc == &path && workspaces == &app.workspaces)
    {
        app.trail_cache
            .as_ref()
            .map(|(_, _, trail)| trail.clone())
            .expect("just matched")
    } else {
        let trail = document_trail(&path, &app.workspaces);
        app.trail_cache = Some((path.clone(), app.workspaces.clone(), trail.clone()));
        trail
    };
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
                    // 面包屑回退:按住登记 Exit 意图(旧文档不可快照→新宫格单向下场)。
                    if response.pressed() {
                        crate::gallery::snapshot::press_nav(
                            app,
                            ui,
                            crate::gallery::transition::Dir::Exit,
                            true,
                        );
                    }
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
        t!("menu-layout-source"),
        t!("menu-layout-split"),
        t!("menu-pane-preview"),
    );
    let (source, split, preview) = (
        crate::shell::shortcuts::tooltip(&app.config, "layout_source", source),
        crate::shell::shortcuts::tooltip(&app.config, "layout_split", split),
        crate::shell::shortcuts::tooltip(&app.config, "layout_preview", preview),
    );
    ui.segmented(&mut app.layout).children(|group| {
        group
            .item(Layout::Source, source.as_str())
            .icon(IconName::Code)
            .icon_only()
            .tooltip(source.as_str());
        group
            .item(Layout::Split, split.as_str())
            .icon(IconName::SplitView)
            .icon_only()
            .tooltip(split.as_str());
        group
            .item(Layout::Preview, preview.as_str())
            .icon(IconName::Eye)
            .icon_only()
            .tooltip(preview.as_str());
    });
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

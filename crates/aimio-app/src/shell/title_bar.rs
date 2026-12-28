//! 窗口壳与顶栏:侧栏全高(含自己的头部),顶栏只覆盖主区。
//!
//! 原 Aimio 隐藏系统标题栏自绘;cpui 用 `decorations(false)` 达成同一形态
//! (`integrated_title_bar` 仅 macOS 生效):拖拽区标 `.drag_window()`,
//! 窗口按钮调 `minimize_window` / `set_window_maximized` / `request_close`。
//!
//! 顶栏动作（Phase-10 W2 起）：文档页 = 面包屑 + 锁按钮（阅读/编辑两态）+ 翻译组 +
//! 更多(…，含源码/分栏/阅读编辑页布局入口)+ 窗口控制；打开文件/文件夹、宫格、设置收进侧栏/更多。

use aimio_i18n::t;
use cpui::{IconName, Key, Sizing, accesskit::Role};
use std::path::PathBuf;

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document_trail;

/// 顶栏高度(原版 title_bar 口径)。
pub(crate) const BAR_HEIGHT: f32 = 48.;

/// 侧栏拖宽落盘防抖(350ms 无变化即写配置;原版 rail 口径)。
const SIDEBAR_SAVE_DEBOUNCE: f64 = 0.35;

/// 根界面:侧栏 = 流内占位 + 左侧浮层面板 + 边界外侧拖拽把手;
/// 设置页满窗覆盖(Q-189):脱离侧栏占位,进入/返回由页面转场呈现。
pub(crate) fn root(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (width, height) = ui.window_size();
    // 主侧栏折叠进度只随用户开关/窄窗收放,不再随 Settings 翻 false(Q-189:
    // 返回后侧栏在原位,不播旧占位滑入;Settings 期间不渲染占位/面板但保持状态)。
    let sidebar = app.sidebar_visible(width);
    // 统一开关动效:官方 `animate_with` 折叠进度(关闭途中仍渲染到 0;theme.motion=0 直接到终态)。
    let panel_progress = crate::ui::motion::fold(ui, "sidebar", sidebar);
    let showing = sidebar || panel_progress > 0.001;
    let settings_open = app.main_view == MainView::Settings;
    let settings_opacity = if settings_open {
        crate::gallery::transition::live_content_opacity(app, ui.elapsed())
    } else {
        1.
    };
    ui.column().w_fill().h_fill().children(|ui| {
        // 主区(占位让位,宽度随开合动画伸缩)。
        // 占位容器始终声明(隐藏时宽 0):收起动画结束若移除它,主区容器隐式 id 会前移,
        // 阅读滚动等局部状态整棵子树重置(页面跳回顶部)。
        ui.row().w_fill().h_fill().children(|ui| {
            let placeholder = if showing && !settings_open {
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
        // 设置页满窗覆盖层(Q-189):位置独立于侧栏占位;进入转场旧画面位图由 render_over 叠在上方。
        ui.column()
            .absolute()
            .left(0.)
            .top(0.)
            .w(width)
            .h(height)
            .children(|ui| {
                if settings_open {
                    // 铺底色不随 live 淡入透明:暗色主题下避免首帧露出窗口清屏白。
                    let background = ui.theme().background;
                    ui.column().w_fill().h_fill().bg(background).children(|ui| {
                        ui.column()
                            .w_fill()
                            .h_fill()
                            .opacity(settings_opacity)
                            .children(|ui| crate::settings::render(app, ui));
                    });
                }
            });
        // 转场位图合成:root 层的 absolute(与侧栏浮层同基准),盖住主区;Settings 也参与(Q-189)。
        // 固定容器始终声明,避免转场帧新增的层改变后续侧栏容器的隐式 id 计数
        // (local 状态如树折叠动画会被重置)。
        ui.column()
            .absolute()
            .left(0.)
            .top(0.)
            .w(width)
            .h(height)
            .children(|ui| crate::gallery::transition::render_over(app, ui));
        // 浮层面板包在始终声明的绝对容器里，避免收起后条件子节点消失导致后续
        // 兄弟容器（左上动作等）隐式 id 前移、局部状态重置。
        ui.column()
            .absolute()
            .left(0.)
            .top(0.)
            .bottom(0.)
            .w(width)
            .children(|ui| {
                if showing && !settings_open {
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
                    let active_now = grab.hovered() || grab.pressed();
                    let glow = crate::ui::motion::hover(ui, "sidebar-grab", active_now);
                    let theme = ui.theme();
                    ui.column()
                        .absolute()
                        .left(offset + panel_width - 1.)
                        .top(0.)
                        .bottom(0.)
                        .w(1.)
                        .bg(theme.border.mix(theme.accent, glow))
                        .children(|_| {});
                    if active_now {
                        ui.set_cursor(cpui::CursorIcon::ResizeHorizontal);
                    }
                    sidebar_drag(app, ui, &grab);
                }
            });
        // 左上固定动作:覆盖在侧栏 / 主区之上,位置不随开合移动(放在最后保证最上层)。
        left_actions(app, ui);
    });
    // 快速打开弹层（Phase-17）：根层最上层遮罩+浮层，盖过侧栏/设置页/转场位图。
    crate::shell::quick_open::render(app, ui);
    // 系统文件对话框结果每帧在根层收割：不再依赖「更多」菜单是否渲染（空态/窄窗也生效）。
    crate::shell::prompts::collect_results(app);
    crate::workspace::unsaved_dialog::render_unsaved(app, ui);
    crate::shell::prompts::render(app, ui);
    crate::workspace::document::render_translate_prompts(app, ui);
    crate::settings::settings_storage::render_dialog(app, ui);
    crate::shell::notice::render(app, ui);
}

/// 主区:顶栏 + 当前视图内容;设置页满窗覆盖层由 root 渲染(Q-189)。
fn main_column(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.main_view == MainView::Settings {
        return;
    }
    ui.column().w_fill().h_fill().children(|ui| {
        bar(app, ui);
        // 源码 / 分栏页:顶栏与页面之间加一根发丝分隔线(为后续顶栏工具按钮预留分界)。
        if app.main_view == MainView::Document
            && app.active_surface() == ActiveSurface::LibraryContent
            && app.document_path.is_some()
            && app.layout != Layout::Preview
        {
            let border = ui.theme().border;
            ui.column().w_fill().h(1.).bg(border).children(|_| {});
        }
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
                ActiveSurface::LibraryRoots => crate::gallery::render(app, ui),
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

/// 窗口左上固定动作(覆盖侧栏,不随开合移动):只留侧栏开关。
///
/// 「添加文件夹」入口只在侧栏「资料库」分组行尾 `+`(Q-157 起顶栏不再重复)。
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
                "toggle-sidebar",
                crate::shell::shortcuts::label("toggle-sidebar"),
            );
            if crate::ui::components::sidebar_toggle_button(ui, !sidebar, hint).clicked() {
                app.sidebar_open = !sidebar;
            }
        });
}

/// 主区顶栏:面包屑 + 拖拽区 + 动作组 + 窗口控制(左上按钮在 root 层,Q-103)。
fn bar(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let window_width = ui.window_size().0;
    let sidebar = app.sidebar_visible(window_width);
    // 动作按可用宽度预算逐级让位(原版 render_title_actions 口径):
    // 先舍布局分段,再舍翻译组;窗控与面包屑优先。
    // 侧栏收起时左上只有侧栏开关(覆盖在主区顶栏上),留出内边距 52。
    let pad = if sidebar { 10. } else { 52. };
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

            // 资料库根视图(Q-187):只留视图切换(宫格/列表),无新建与当前目录菜单。
            if surface == ActiveSurface::LibraryRoots {
                crate::gallery::display_menu::button(app, ui);
                divider(ui);
            }
            if surface == ActiveSurface::LibraryContent {
                if app.main_view == MainView::Gallery {
                    gallery_actions(app, ui);
                    divider(ui);
                } else if app.main_view == MainView::Document {
                    if app.is_read_only_viewer() {
                        // 只读查看器：无锁/翻译/布局；只留「更多」（打开文件入口）。
                        crate::shell::more_menu::render(app, ui);
                        divider(ui);
                    } else {
                        if show_pane {
                            lock_button(app, ui);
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
            }
            window_controls(app, ui);
        });
}

/// 宫格顶栏动作:新建文档(+)与当前目录菜单(⋯);宫格没有布局/翻译动作。
fn gallery_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(dir) = app.gallery_stack.last().cloned() else {
        return;
    };
    let new_hint = crate::shell::shortcuts::tooltip(
        &app.config,
        "new-document",
        crate::shell::shortcuts::label("new-document"),
    );
    if crate::ui::components::toolbar_button(ui, IconName::Plus, new_hint, true).clicked() {
        app.create_document(dir.clone());
    }
    crate::gallery::display_menu::button(app, ui);
    let more_hint = t!("menu-more");
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint, true);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let dir_count = app.dir_count();
    let target = crate::shell::menu::MenuTarget::Folder(dir);
    let state = crate::shell::menu::MenuState { dir_count };
    let items =
        crate::shell::menu::menu_items(&target, &state, crate::shell::menu::MenuOrigin::TitleBar);
    let config = &app.config;
    let chosen = crate::ui::menu_system::dropdown(ui, &mut app.menu, &trigger, align, |m| {
        crate::shell::menu::fill_entries(m, &items, config);
    });
    if let Some(action) = chosen {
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
        ActiveSurface::Home | ActiveSurface::LibraryRoots | ActiveSurface::Settings
    ) {
        let label = match surface {
            ActiveSurface::Home => {
                crate::workspace::section::title(crate::workspace::section::SectionId::Home)
            }
            ActiveSurface::LibraryRoots => {
                crate::workspace::section::title(crate::workspace::section::SectionId::Library)
            }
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
                    crate::ui::icons::icon(
                        ui,
                        IconName::ChevronRight,
                        crate::ui::tokens::ICON_SM,
                        chevron,
                    );
                }
                if index == last {
                    // 当前文件名:加深但不高亮、不加粗。
                    ui.text(label.clone()).text_color(ink).truncate();
                } else if let Some(dir) = dir {
                    // 中间目录段:可点进宫格;默认浅灰,悬停加深,无背景。
                    let key = ("crumb", dir.clone());
                    let hovered = crate::ui::components::hover_shown(ui, &key);
                    let color = if hovered { ink } else { muted };
                    let label_text = label.clone();
                    // 透明覆盖层：文本视觉不变，整段可点击/聚焦/读屏。
                    let (hit, _) = ui.row().children_with_response(|ui| {
                        ui.text(label.clone()).text_color(color).truncate();
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(Sizing::FILL, Sizing::FILL)
                                    .rounded(crate::ui::tokens::RADIUS_ROW)
                                    .focusable()
                                    .keys(&[Key::Enter, Key::Space])
                                    .aria_role(Role::Link)
                                    .aria_label(label_text)
                                    .paint(|_| {})
                            })
                            .0
                    });
                    crate::ui::components::hover_commit(ui, &key, hit.hovered());
                    // 面包屑回退:按住登记 Exit 意图(旧文档不可快照→新宫格单向下场)。
                    if hit.pressed() {
                        crate::gallery::snapshot::press_nav(
                            app,
                            ui,
                            crate::gallery::transition::Dir::Exit,
                            true,
                        );
                    }
                    if crate::ui::components::activated(ui, &hit) {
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

/// 锁按钮（Phase-10）：一把锁分两态——锁住阅读页（可翻译）/解锁编辑页（禁翻译）；
/// 源码与分栏下显示 Unlock，点击切回预览并锁住。
fn lock_button(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let locked_reading = app.layout == Layout::Preview && app.page_locked;
    let editing = app.layout == Layout::Preview && !app.page_locked;
    let label = if editing {
        t!("richtext-lock-editing")
    } else {
        t!("richtext-lock-locked")
    };
    if crate::ui::buttons::lock_button(ui, locked_reading, label).clicked() {
        app.toggle_lock();
    }
}

/// 窗口控制:最小化 / 最大化还原 / 关闭。44×48 满高按钮(原版),悬停铺满,
/// 关闭悬停用危险色;关闭仍走 close_requested 拦截。
pub(crate) fn window_controls(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let maximized = ui.window_maximized();
    ui.row().items_center().gap(0.).children(|ui| {
        if control_button(ui, IconName::Minus, t!("window-minimize"), false) {
            ui.minimize_window();
        }
        let (icon, label) = if maximized {
            (IconName::Shrink, t!("window-restore"))
        } else {
            (IconName::WindowMaximize, t!("window-maximize"))
        };
        if control_button(ui, icon, label, false) {
            ui.set_window_maximized(!maximized);
        }
        if control_button(ui, IconName::Close, t!("window-close"), true) {
            crate::files::save::handle_close_request(app);
            // 拦下时挂起三选确认;放行时真正关窗。
            if !app.dirty && app.unsaved.is_none() {
                ui.request_close();
            }
        }
    });
}

/// 一个窗口控制按钮:44 宽、48 高(占满顶栏)、图标 14 居中;悬停背景铺满。
/// 悬停/按压读画布官方响应 `p.response().hovered()`，不再自管悬停态；
/// 按官方 §5 补 `focusable/keys/aria_role/aria_label` 与 Enter/Space 激活。
fn control_button(ui: &mut cpui::Ui<'_>, icon: IconName, label: &str, danger: bool) -> bool {
    const BUTTON_W: f32 = 44.;
    const ICON: f32 = 14.;
    let theme = ui.theme();
    let response = ui
        .canvas(BUTTON_W, BAR_HEIGHT)
        .focusable()
        .keys(&[cpui::Key::Enter, cpui::Key::Space])
        .aria_role(cpui::accesskit::Role::Button)
        .aria_label(label)
        .paint(move |p| {
            let hovered = p.response().hovered();
            let background = if hovered {
                if danger {
                    theme.danger
                } else {
                    theme.secondary
                }
            } else {
                theme.surface
            };
            p.rect(cpui::Rect::new(0.0, 0.0, BUTTON_W, BAR_HEIGHT), background);
            let color = if hovered && danger {
                theme.danger_foreground
            } else {
                theme.foreground
            };
            p.icon(
                icon,
                cpui::Rect::new(
                    (BUTTON_W - ICON) / 2.0,
                    (BAR_HEIGHT - ICON) / 2.0,
                    ICON,
                    ICON,
                ),
                color,
            );
        });
    crate::ui::components::activated(ui, &response)
}

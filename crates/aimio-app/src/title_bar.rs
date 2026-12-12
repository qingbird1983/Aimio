//! 顶栏(48px):面包屑、布局分段、主题切换、打开按钮、窗口控制与拖拽区。
//!
//! 原 Aimio 隐藏系统标题栏自绘;cpui 用 `decorations(false)` 达成同一形态
//! (`integrated_title_bar` 仅 macOS 生效):
//! 拖拽区标 `.drag_window()`(系统接管拖拽/双击最大化),窗口按钮调
//! [`cpui::Ui::minimize_window`] / [`cpui::Ui::set_window_maximized`] / [`cpui::Ui::request_close`]
//! ——关闭仍走 `close_requested` 拦截,未保存确认不被绕过(原版口径)。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::document_trail::document_trail;

/// 顶栏高度(原版 title_bar 口径)。
const BAR_HEIGHT: f32 = 48.;

/// 侧栏拖宽落盘防抖(350ms 无变化即写配置;原版 rail 口径)。
const SIDEBAR_SAVE_DEBOUNCE: f64 = 0.35;

/// 根界面组装:顶栏 + 正文(按主视图分发)+ 模态层(未保存确认 / 文件操作)。
pub(crate) fn root(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        bar(app, ui);
        match app.main_view {
            crate::app::MainView::Settings => crate::settings::render(app, ui),
            crate::app::MainView::Gallery => crate::gallery::render(app, ui),
            crate::app::MainView::Document => {
                ui.row().w_fill().h_fill().children(|ui| {
                    if app.sidebar_open {
                        render_resizable_body(app, ui);
                    } else {
                        crate::panes::render_body(app, ui);
                    }
                });
            }
        }
    });
    crate::document::render_unsaved(app, ui);
    crate::prompts::render(app, ui);
    crate::document::render_translate_prompts(app, ui);
    crate::notice::render(app, ui);
}

/// 正文双栏:侧栏(可拖宽,240..=800;350ms 无变化落盘,原版 rail 口径)+ 内容区。
fn render_resizable_body(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let mut width = app.sidebar_width;
    ui.resizable(&mut width)
        .min(crate::sidebar::SIDEBAR_WIDTH_MIN)
        .max(crate::sidebar::SIDEBAR_WIDTH_MAX)
        .first(|ui| crate::sidebar::render(app, ui))
        .second(|ui| crate::panes::render_body(app, ui));
    if width != app.sidebar_width {
        app.sidebar_width = width;
        app.sidebar_width_changed_at = Some(ui.elapsed().as_secs_f64());
        return;
    }
    if let Some(changed_at) = app.sidebar_width_changed_at
        && ui.elapsed().as_secs_f64() - changed_at > SIDEBAR_SAVE_DEBOUNCE
    {
        app.sidebar_width_changed_at = None;
        let width = crate::sidebar::clamp_width(width);
        if (app.config.sidebar_width as f32) != width {
            app.config.sidebar_width = width as u32;
            crate::config_store::save_config(app);
        }
    }
}

/// 顶栏一行:面包屑 + 拖拽区 + 文档动作组(布局分段 / 翻译)+ 图标组 + 窗口控制。
///
/// 分组节奏(原版):左侧面包屑(父级 muted、当前 500);动作组之间 1px 竖线,
/// 图标组内部间距 2;窗口控制贴右边缘。设置 / 宫格不显示文档动作组。
fn bar(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let document = app.main_view == crate::app::MainView::Document;
    // 有文档才显示分段 / 翻译组(空态没有可操作对象;原版空态顶栏也只有图标组)。
    let actions = document && app.document_path.is_some();
    // 原版口径:侧栏展开时左缩进 28,收起后 12,切页时展开图标不横跳。
    let left = if document && app.sidebar_open {
        28.
    } else {
        12.
    };
    ui.row()
        .w_fill()
        .h(BAR_HEIGHT)
        .items_center()
        .gap(4.)
        .pl(left)
        .bg_surface()
        .children(|ui| {
            // 侧栏收起时给唯一的展开入口(文档视图)。
            if document
                && !app.sidebar_open
                && ui.button("").ghost().icon(IconName::Sidebar).clicked()
            {
                app.sidebar_open = true;
            }

            breadcrumb(app, ui);

            // 空白区交给系统拖拽(双击最大化由系统处理;原版 WindowControlArea::Drag 口径)。
            ui.column().h_fill().w_fill().drag_window();

            if actions {
                layout_segment(app, ui);
                divider(ui);
                crate::translate_group::render(app, ui);
                divider(ui);
            }
            icon_group(app, ui);
            divider(ui);
            window_controls(app, ui);
        });
}

/// 组间竖线(1px × 20,左右 6;原版顶栏分组节奏)。
fn divider(ui: &mut cpui::Ui<'_>) {
    let color = ui.theme().border;
    ui.column().w(1.).h(20.).mx(6.).bg(color);
}

/// 面包屑:工作区根 → 各级目录 → 文件名;父级 muted,当前项 500。
/// 设置 / 宫格显示当前视图名(原版顶栏不放文档动作)。
fn breadcrumb(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let size = ui.theme().font_size_sm + 1.;
    match app.main_view {
        crate::app::MainView::Settings => {
            ui.text(app.tr(Text::Settings))
                .font_medium()
                .text_size(size);
            return;
        }
        crate::app::MainView::Gallery => {
            ui.text(app.tr(Text::SettingsLibrary))
                .font_medium()
                .text_size(size);
            return;
        }
        crate::app::MainView::Document => {}
    }
    let Some(path) = app.document_path.clone() else {
        ui.text(app.tr(Text::NoDocumentName))
            .muted()
            .text_size(size);
        return;
    };
    let trail = document_trail(&path, &app.workspaces);
    let chevron = ui.theme().border_strong;
    ui.row()
        .gap(2.)
        .items_center()
        .text_size(size)
        .children(|ui| {
            let last = trail.len().saturating_sub(1);
            for (index, (label, _dir)) in trail.iter().enumerate() {
                if index > 0 {
                    ui.icon(IconName::ChevronRight)
                        .size(10.)
                        .text_color(chevron);
                }
                let text = ui.text(label.clone()).truncate();
                if index == last {
                    text.font_medium();
                } else {
                    text.muted();
                }
            }
        });
}

/// 布局分段:源码 / 分栏 / 预览(图标 + tooltip;原版 icon-only 形态)。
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

/// 右侧图标组:主题 / 打开 / 宫格 / 设置(组内间距 2)。
fn icon_group(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.row().items_center().gap(2.).children(|ui| {
        theme_toggle(app, ui);
        open_buttons(app, ui);
    });
}

/// 明暗主题切换(即时生效,写回配置)。
fn theme_toggle(app: &mut App, ui: &mut cpui::Ui<'_>) {
    use aimio_config::Theme as ConfigTheme;
    let to_dark = app.config.theme == ConfigTheme::Light;
    let icon = if to_dark {
        IconName::Moon
    } else {
        IconName::Sun
    };
    if ui.button("").ghost().icon(icon).clicked() {
        app.config.theme = if to_dark {
            ConfigTheme::Dark
        } else {
            ConfigTheme::Light
        };
        ui.set_theme(crate::tokens::app_theme(to_dark));
        crate::config_store::save_config(app);
    }
}

/// 打开文档 / 打开文件夹(系统对话框)。
fn open_buttons(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if ui.button("").ghost().icon(IconName::FolderOpen).clicked() {
        ui.show_file_dialog(
            "open-file",
            cpui::FileDialog::open_file().filter("Markdown", &["md", "markdown"]),
        );
    }
    if let Some(paths) = ui.file_dialog_result("open-file")
        && let Some(path) = paths.first()
    {
        app.open_document(path.clone());
    }
    if ui.button("").ghost().icon(IconName::FolderPlus).clicked() {
        ui.show_file_dialog("open-folder", cpui::FileDialog::open_folder());
    }
    // 宫格 ↔ 文档切换(原版顶栏宫格图标口径)。
    if ui
        .button("")
        .ghost()
        .icon(if app.main_view == crate::app::MainView::Gallery {
            IconName::FileText
        } else {
            IconName::Modules
        })
        .clicked()
    {
        app.main_view = if app.main_view == crate::app::MainView::Gallery {
            crate::app::MainView::Document
        } else if app.gallery_stack.is_empty()
            && let Some(root) = app.workspaces.first()
        {
            crate::gallery::open(app, root.clone());
            crate::app::MainView::Gallery
        } else {
            crate::app::MainView::Gallery
        };
    }
    // 设置页入口(齿轮);再次点击回文档。
    if ui.button("").ghost().icon(IconName::Settings).clicked() {
        app.main_view = if app.main_view == crate::app::MainView::Settings {
            crate::app::MainView::Document
        } else {
            crate::app::MainView::Settings
        };
    }
    if let Some(paths) = ui.file_dialog_result("open-folder")
        && let Some(path) = paths.first()
    {
        crate::sidebar::add_workspace(app, path.clone());
    }
}

/// 窗口控制:最小化 / 最大化还原 / 关闭(贴右边缘,按钮间无间隔;关闭走 close_requested 拦截)。
fn window_controls(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.row().items_center().gap(0.).children(|ui| {
        if ui.button("").ghost().icon(IconName::Minus).clicked() {
            ui.minimize_window();
        }
        let maximized = ui.window_maximized();
        let restore_icon = if maximized {
            IconName::Shrink
        } else {
            IconName::WindowMaximize
        };
        if ui.button("").ghost().icon(restore_icon).clicked() {
            ui.set_window_maximized(!maximized);
        }
        if ui.button("").ghost().icon(IconName::Close).clicked() {
            crate::save::handle_close_request(app);
            // 拦下时挂起三选确认;放行时真正关窗。
            if !app.dirty && app.unsaved.is_none() {
                ui.request_close();
            }
        }
    });
}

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

/// 顶栏一行。
fn bar(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.row()
        .w_fill()
        .h(BAR_HEIGHT)
        .items_center()
        .px(8)
        .gap(6)
        .bg_surface()
        .children(|ui| {
            // 侧栏收起时给一个展开按钮;开着时侧栏自带收起按钮。
            if !app.sidebar_open && ui.button("").ghost().icon(IconName::Sidebar).clicked() {
                app.sidebar_open = true;
            }

            breadcrumb(app, ui);

            // 空白区交给系统拖拽(双击最大化由系统处理;原版 WindowControlArea::Drag 口径)。
            ui.column().h_fill().w_fill().drag_window();

            layout_segment(app, ui);
            crate::translate_group::render(app, ui);
            theme_toggle(app, ui);
            open_buttons(app, ui);
            window_controls(app, ui);
        });
}

/// 面包屑:工作区根 → 各级目录(可点,M6 进宫格;M1 暂只展示)→ 文件名。
fn breadcrumb(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(path) = app.document_path.clone() else {
        ui.text(app.tr(Text::NoDocumentName)).muted();
        return;
    };
    let trail = document_trail(&path, &app.workspaces);
    ui.row().gap(4).items_center().children(|ui| {
        let last = trail.len().saturating_sub(1);
        for (index, (label, _dir)) in trail.iter().enumerate() {
            if index > 0 {
                ui.icon(IconName::ChevronRight);
            }
            ui.text(label.clone())
                .truncate()
                .when(index != last, |text| text.muted());
        }
    });
}

/// 布局分段:源码 / 分栏 / 预览(M1 切值;分栏与预览的内容随 M2/M4 填充)。
fn layout_segment(app: &mut App, ui: &mut cpui::Ui<'_>) {
    // 文案先取出(segmented 借走 layout 后闭包不能再读 app)。
    let (source, split, preview) = (
        app.tr(Text::LayoutSource),
        app.tr(Text::LayoutSplit),
        app.tr(Text::PanePreview),
    );
    ui.segmented(&mut app.layout).small().children(|group| {
        group.item(Layout::Source, source);
        group.item(Layout::Split, split);
        group.item(Layout::Preview, preview);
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
        ui.set_theme(if to_dark {
            cpui::Theme::dark()
        } else {
            cpui::Theme::light()
        });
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

/// 窗口控制:最小化 / 最大化还原 / 关闭(关闭走 close_requested 拦截)。
fn window_controls(app: &mut App, ui: &mut cpui::Ui<'_>) {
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
}

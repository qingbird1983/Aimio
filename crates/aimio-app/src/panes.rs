//! 正文区:空态 / 错误态 / 编辑器。布局三态的内容分配随 M2(分栏)与 M4(预览)填满;
//! M1 三态先共用编辑器列,只把切换状态存住。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::document::Document;

/// 正文状态快照:先从 app 拷出,渲染期间不再读 app 的文档状态(借用分离)。
enum BodyState {
    None,
    Failed(String),
    Loaded,
}

/// 正文渲染:按文档状态给空态 / 错误态 / 三布局内容。
pub(crate) fn render_body(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let state = match &app.document {
        Document::None => BodyState::None,
        Document::Failed { error, .. } => BodyState::Failed(error.clone()),
        Document::Loaded { .. } => BodyState::Loaded,
    };
    match state {
        BodyState::None => render_empty(app, ui),
        BodyState::Failed(error) => render_failed(app, ui, &error),
        BodyState::Loaded => match app.layout {
            Layout::Source => render_editor_pane(app, ui),
            // 分栏:编辑器 | 右栏(预览或译文),中缝可拖宽(320..1000,原版口径)。
            Layout::Split => render_split(app, ui),
            Layout::Preview => render_page(app, ui),
        },
    }
}

/// 分栏:左右两栏,右栏宽度可拖(320..1000)。
fn render_split(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let mut pane = app.split_pane;
    ui.resizable(&mut pane)
        .size_second()
        .min(320.)
        .max(1000.)
        .first(|ui| render_editor_pane(app, ui))
        .second(|ui| render_right_pane(app, ui));
    if pane != app.split_pane {
        app.split_pane = pane;
    }
}

/// 单栏页:预览 / 译文视图,按配置的正文列宽居中(body_width 三档)。
fn render_page(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let window_w = ui.window_size().0;
    ui.column().w_fill().h_fill().items_center().children(|ui| {
        let width = body_width(app);
        ui.column()
            .w(width.min(window_w - 48.))
            .h_fill()
            .children(|ui| {
                render_right_pane(app, ui);
            });
    });
}

/// 右栏内容:译文视图(开启时)或原文预览。
fn render_right_pane(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let is_dark = ui.theme().is_dark();
    let colors = crate::document_theme::colors(is_dark);
    ui.scroll().w_fill().h_fill().children(|ui| {
        if app.translation_on {
            let base = app.image_base.clone();
            crate::translate_view::render(app, ui, &base, &colors);
        } else if let Some(doc) = app.source_doc.as_ref() {
            let base = app.image_base.clone();
            crate::md_view::render_document(ui, &base, doc, &colors);
        }
    });
}

/// 单栏视图的正文列宽(三档;body_width.rs 是唯一真源,Full = 铺满)。
fn body_width(app: &App) -> f32 {
    crate::body_width::column_width(app.config.body_width).unwrap_or(f32::MAX)
}

/// 空态:引导打开文档 / 文件夹(原版 empty-state 口径)。
fn render_empty(app: &mut App, ui: &mut cpui::Ui<'_>) {
    // 文案先取出(空态组件构建期间闭包不再读 app)。
    let (title, hint, open, add_folder) = (
        app.tr(Text::NoDocumentName),
        app.tr(Text::EmptyHintOpen),
        app.tr(Text::OpenFile),
        app.tr(Text::AddFolder),
    );
    ui.column().w_fill().h_fill().center().children(|ui| {
        ui.empty(title)
            .icon(IconName::FileText)
            .description(hint)
            .children(|ui| {
                ui.row().gap(8).children(|ui| {
                    if ui.button(open).primary().clicked() {
                        ui.show_file_dialog(
                            "open-file",
                            cpui::FileDialog::open_file().filter("Markdown", &["md", "markdown"]),
                        );
                    }
                    if ui.button(add_folder).clicked() {
                        ui.show_file_dialog("open-folder", cpui::FileDialog::open_folder());
                    }
                });
            });
    });
    // 与顶栏同 key 的对话框结果统一在这里收割(空态时顶栏入口不可见)。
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

/// 错误态:读取失败给原因(不 panic,原版口径)。
fn render_failed(app: &mut App, ui: &mut cpui::Ui<'_>, error: &str) {
    let title = app.tr(Text::TitleReadFailed);
    ui.column().w_fill().h_fill().center().children(|ui| {
        ui.empty(title)
            .icon(IconName::Alert)
            .description(error.to_owned());
    });
}

/// 编辑器列:查找条(开时)+ mono 文本域,占满;翻译进行中冻结(原版 readonly 口径)。
///
/// 改动即时比对置 dirty(原版内容比对口径);response 存进 App 供选区命令与
/// 查找替换在当帧后续步骤(快捷键处理)使用。
fn render_editor_pane(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        let element = ui
            .textarea(&mut app.editor)
            .mono()
            .h_fill()
            .w_fill()
            .when(app.running, |textarea| textarea.read_only());
        let element = crate::find_replace::highlight_current(&app.find, element);
        let response = element.response();
        if response.changed() {
            app.dirty = app.editor != app.saved_text;
        }
        app.editor_response = Some(response);
        crate::find_replace::render_bar(app, ui, &response);
    });
}

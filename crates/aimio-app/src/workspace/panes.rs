//! 正文区:空态 / 错误态 / 编辑器。布局三态的内容分配随 M2(分栏)与 M4(预览)填满;
//! M1 三态先共用编辑器列,只把切换状态存住。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::workspace::document::Document;

/// 正文状态快照:先从 app 拷出,渲染期间不再读 app 的文档状态(借用分离)。
enum BodyState {
    None,
    Failed(String),
    Loaded,
}

/// 正文渲染:按文档状态给空态 / 错误态 / 三布局内容;目录层挂在文档区之上。
pub(crate) fn render_body(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let state = match &app.document {
        Document::None => BodyState::None,
        Document::Failed { error, .. } => BodyState::Failed(error.clone()),
        Document::Loaded { .. } => BodyState::Loaded,
    };
    let layout = app.layout;
    let loaded = matches!(state, BodyState::Loaded);
    ui.column().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().h_fill().children(|ui| {
            match state {
                BodyState::None => render_empty(app, ui),
                BodyState::Failed(error) => render_failed(app, ui, &error),
                BodyState::Loaded => match layout {
                    Layout::Source => render_editor_pane(app, ui),
                    // 分栏:编辑器 | 右栏(预览或译文),中缝可拖宽(320..1000,原版口径)。
                    Layout::Split => render_split(app, ui),
                    Layout::Preview => render_page(app, ui),
                },
            }
        });
        // 阅读区底部状态栏常驻(内边与正文同色);字数/行数内容按设置显示。
        if loaded {
            crate::workspace::status_bar::render(app, ui);
        }
        // 目录层:预览挂整栏,分栏挂右栏(相对文档区左移);源码布局没有阅读栏,不挂。
        if loaded && layout != Layout::Source {
            let window = ui.window_size().0;
            let rail = if app.sidebar_visible(window) {
                app.sidebar_width
            } else {
                0.
            };
            let available = window - rail;
            let (capped, offset) = match layout {
                Layout::Preview => (true, 0.),
                Layout::Split => (false, (available - app.split_pane).max(0.)),
                Layout::Source => (false, 0.),
            };
            crate::workspace::outline::layer(app, ui, capped, offset);
            crate::workspace::outline::trigger(app, ui, offset);
        }
    });
}

/// 分栏:左右两栏,右栏宽度可拖(320..1000)。
fn render_split(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let mut pane = app.split_pane;
    ui.resizable(&mut pane)
        .size_second()
        .min(320.)
        .max(1000.)
        .first(|ui| render_editor_pane(app, ui))
        .second(|ui| reading(app, ui, false));
    if pane != app.split_pane {
        app.split_pane = pane;
    }
}

/// 单栏页:阅读栏(正文列宽上限居中)+ 目录层。
/// 单栏页:阅读栏(正文列宽上限居中)。
fn render_page(app: &mut App, ui: &mut cpui::Ui<'_>) {
    reading(app, ui, true);
}

/// 阅读栏:正文(scroll)。左右页边距取排版规格表;单栏再套列宽上限(全宽 = 可用宽)。
fn reading(app: &mut App, ui: &mut cpui::Ui<'_>, capped: bool) {
    // 用父容器的可用宽:单栏是文档区宽,分栏是右栏宽——两边都得到同一组页边距。
    let available = ui.available_width();
    let width = if capped { body_width(app) } else { f32::MAX };
    let margin = crate::preview::document_theme::TYPOGRAPHY.page.margin_x;
    ui.column().w_fill().h_fill().items_center().children(|ui| {
        ui.column()
            .w(width.min((available - margin * 2.).max(0.)))
            .h_fill()
            .children(|ui| reading_body(app, ui));
    });
}
/// 阅读正文:译文视图(开启时)或原文预览;页首/页尾留白取排版规格表。
fn reading_body(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let is_dark = ui.theme().is_dark();
    let colors = crate::preview::document_theme::colors(is_dark);
    let page = crate::preview::document_theme::TYPOGRAPHY.page;
    let base = app.image_base.clone();
    if app.translation_on {
        // 译文视图自带 `ui.list` 滚动:不能再套一层 scroll,否则列表视口高度为 0(白板)。
        ui.column()
            .w_fill()
            .h_fill()
            .pt(page.top)
            .pb(page.bottom)
            .children(|ui| {
                crate::translate::translate_view::render(app, ui, &base, &colors);
            });
        // 译文视图没有块映射:清掉待跳转目标,避免切回原文时突然滚动。
        app.outline_target = None;
        return;
    }
    let target = app
        .outline_target
        .and_then(|index| app.outline_blocks.get(index).copied());
    if let Some(row) = target {
        // 目录点击:先按高度表跳到估计位置,块落地后再校正(窗口化下目标块可能没渲染)。
        app.jump_row = Some(row);
        app.jump_frames = 24;
        app.jump_last = None;
        app.outline_target = None;
    }
    let jump_row = app.jump_row;
    let offset = app.preview_scroll;
    let mut window = std::mem::take(&mut app.block_window);
    let mut code_session = std::mem::take(&mut app.code_session);
    let mut math_cache = std::mem::take(&mut app.math_cache);
    let mut mermaid_cache = std::mem::take(&mut app.mermaid_cache);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut code = crate::preview::code::CodeCtx::new(
        &mut code_session,
        &mut math_cache,
        &mut mermaid_cache,
        &mut remote_images,
        &mut lightbox,
        app.locale,
    );
    // 整篇预览的脚注索引:解析落地时构建好的共享副本(审计 13·21)。
    code.footnotes = std::rc::Rc::clone(&app.footnote_index);
    let mut jump = None;
    let mut jump_rendered = false;
    let mut link_jump = None;
    let mut tops = Vec::new();
    let scroll = ui
        .scroll()
        .w_fill()
        .h_fill()
        .children_with_response(|ui| {
            ui.column()
                .w_fill()
                .pt(page.top)
                .pb(page.bottom)
                .children(|ui| {
                    if let Some(doc) = app.source_doc.as_ref() {
                        let map = crate::preview::md_view::render_document(
                            ui,
                            &base,
                            doc,
                            &colors,
                            jump_row,
                            &mut window,
                            offset,
                            &mut code,
                        );
                        jump = map.jump;
                        jump_rendered = map.jump_rendered;
                        link_jump = map.link_jump;
                        tops = map.tops;
                    }
                });
        })
        .1;
    app.block_window = window;
    app.code_session = code_session;
    app.math_cache = math_cache;
    app.mermaid_cache = mermaid_cache;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    if !tops.is_empty() {
        app.outline_tops = tops;
    }
    let mut requested = None;
    if let (Some(target), true) = (jump, app.jump_frames > 0) {
        // 目录跳转:目标块尚未进入窗口时按高度表估计位置跳过去;到达后按实际渲染位置
        // 对齐到正文顶(响应矩形滞后一帧,所以每次移动后先等一帧让窗口/测量稳定)。
        let just_moved = app
            .jump_last
            .is_some_and(|last| (last - offset).abs() < 0.5);
        if jump_rendered {
            let delta = target - page.top;
            if delta.abs() < 0.5 {
                app.jump_row = None;
                app.jump_frames = 0;
                app.jump_last = None;
            } else {
                let next = (offset + delta).max(0.0);
                ui.set_scroll_offset(&scroll, next);
                requested = Some(next);
                app.jump_frames = app.jump_frames.saturating_sub(1);
                app.jump_last = Some(next);
            }
        } else if just_moved {
            app.jump_frames = app.jump_frames.saturating_sub(1);
        } else {
            let next = target.max(0.0);
            ui.set_scroll_offset(&scroll, next);
            requested = Some(next);
            app.jump_frames = app.jump_frames.saturating_sub(1);
            app.jump_last = Some(next);
        }
        if app.jump_frames == 0 {
            app.jump_row = None;
        }
    }
    // 脚注引用/回链点击：下一帧进入目录跳转同款「估计跳 → 实测对齐」循环。
    if let Some(block) = link_jump {
        app.jump_row = Some(block);
        app.jump_frames = 24;
        app.jump_last = None;
    }
    let offset = requested.unwrap_or_else(|| ui.scroll_offset(&scroll));
    app.preview_scroll = offset;
    crate::workspace::outline::sync_active(app, offset);
}

/// 单栏视图的正文列宽(三档;body_width.rs 是唯一真源,Full = 铺满)。
fn body_width(app: &App) -> f32 {
    crate::preview::body_width::column_width(app.config.body_width).unwrap_or(f32::MAX)
}

/// 空态:与原版一致——居中标题 + 两行说明,不放图标和按钮(打开入口在「更多」菜单)。
fn render_empty(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (title, hint, samples) = (
        app.tr(Text::EmptyTitle),
        app.tr(Text::EmptyHintOpen),
        app.tr(Text::EmptyHintSamples),
    );
    let heading = ui.theme().font_size_heading;
    let body = ui.theme().font_size;
    ui.column().w_fill().h_fill().center().children(|ui| {
        let ink = ui.theme().foreground;
        ui.column().items_center().gap(6.).children(|ui| {
            ui.text(title).text_size(heading).text_color(ink);
            ui.text(hint).muted().text_size(body);
            ui.text(samples).muted().text_size(body);
        });
    });
}

/// 错误态:读取失败给原因与编码提示(不 panic,原版口径)。
fn render_failed(app: &mut App, ui: &mut cpui::Ui<'_>, error: &str) {
    let title = app.tr(Text::TitleReadFailed);
    let hint = app.tr(Text::ErrorHintEncoding);
    let muted = ui.theme().muted_foreground;
    let size = ui.theme().font_size;
    ui.column().w_fill().h_fill().center().children(|ui| {
        ui.column().items_center().gap(6.).children(|ui| {
            ui.empty(title).icon(IconName::Alert);
            ui.text(error.to_owned()).text_color(muted).text_size(size);
            ui.text(hint).text_color(muted).text_size(size);
        });
    });
}

/// 编辑器列:查找条(开时)+ mono 文本域,占满;翻译进行中冻结(原版 readonly 口径)。
///
/// 改动即时比对置 dirty(原版内容比对口径);response 存进 App 供选区命令与
/// 查找替换在当帧后续步骤(快捷键处理)使用。
fn render_editor_pane(app: &mut App, ui: &mut cpui::Ui<'_>) {
    // 源码区与阅读区同一套页边:左右 24、上下与预览页对齐(上 5 / 下 12);
    // 编辑器本身无边框/圆角/焦点环。
    ui.column()
        .w_fill()
        .h_fill()
        .px(24.)
        .pt(5.)
        .pb(12.)
        .children(|ui| {
            let element = ui
                .textarea(&mut app.editor)
                .mono()
                .h_fill()
                .w_fill()
                .unframed()
                .when(app.running, |textarea| textarea.read_only());
            let element = crate::editor::find_replace::highlight_current(&app.find, element);
            let response = element.response();
            if response.changed() {
                app.dirty = app.editor != app.saved_text;
            }
            app.editor_response = Some(response);
            // 选区命令的右键入口(原版编辑器右键菜单:加粗 / 代码 / 链接)。
            let (bold, code, link) = (
                app.tr(Text::EditorSelectionBold),
                app.tr(Text::EditorSelectionCode),
                app.tr(Text::EditorSelectionLink),
            );
            ui.context_menu(&response).children(|ui| {
                if crate::shell::menu::shortcut(
                    ui.menu_item(bold).icon(IconName::Bold),
                    &app.config,
                    "bold",
                )
                .clicked()
                {
                    app.toggle_selection_wrap(ui, "**");
                    ui.close_popover();
                }
                if crate::shell::menu::shortcut(
                    ui.menu_item(code).icon(IconName::Code),
                    &app.config,
                    "inline_code",
                )
                .clicked()
                {
                    app.toggle_selection_wrap(ui, "`");
                    ui.close_popover();
                }
                if crate::shell::menu::shortcut(
                    ui.menu_item(link).icon(IconName::ExternalLink),
                    &app.config,
                    "link",
                )
                .clicked()
                {
                    app.insert_selection_link(ui);
                    ui.close_popover();
                }
                ui.menu_separator();
                if crate::shell::menu::shortcut(
                    ui.menu_item(app.tr(Text::TranslateSelection))
                        .icon(IconName::Globe),
                    &app.config,
                    "translate_selection",
                )
                .clicked()
                {
                    app.translate_selection(ui);
                    ui.close_popover();
                }
            });
            crate::editor::find_replace::render_bar(app, ui, &response);
        });
}

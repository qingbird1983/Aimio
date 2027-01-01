//! 正文区:空态 / 错误态 / 编辑器。布局三态的内容分配随 M2(分栏)与 M4(预览)填满;
//! M1 三态先共用编辑器列,只把切换状态存住。

use aimio_i18n::t;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::workspace::document::Document;

/// 正文状态快照:先从 app 拷出,渲染期间不再读 app 的文档状态(借用分离)。
enum BodyState {
    None,
    Failed(String),
    Loading,
    Loaded,
    /// 非 Markdown 只读查看器（文本/图片；Phase-28）。
    Viewer,
}

/// 正文渲染:按文档状态给空态 / 错误态 / 三布局内容;目录层挂在文档区之上。
pub(crate) fn render_body(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let state = match &app.document {
        Document::None => BodyState::None,
        Document::Failed { error, .. } => BodyState::Failed(error.clone()),
        Document::Loading { .. } => BodyState::Loading,
        Document::Loaded { .. } => BodyState::Loaded,
        Document::Viewer { .. } => BodyState::Viewer,
    };
    let layout = app.layout;
    if layout != Layout::Split {
        app.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::default();
    }
    let loaded = matches!(state, BodyState::Loaded);
    ui.column().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().h_fill().children(|ui| {
            match state {
                BodyState::None => render_empty(ui),
                BodyState::Failed(error) => render_failed(ui, &error),
                // 后台读盘中的页面骨架（规范 12：先出骨架，数据后台回填）。
                BodyState::Loading => render_document_skeleton(ui),
                BodyState::Viewer => crate::workspace::viewer::render(app, ui),
                BodyState::Loaded => match layout {
                    Layout::Source => render_editor_pane(app, ui),
                    // 分栏:编辑器 | 右栏(预览或译文),中缝可拖宽(320..1000,原版口径)。
                    Layout::Split => render_split(app, ui),
                    // 预览页 = 阅读/编辑两态（Phase-10）：默认锁住阅读；解锁进入所见即所得编辑页。
                    Layout::Preview if app.page_locked => render_page(app, ui),
                    Layout::Preview => crate::richtext::render(app, ui),
                },
            }
        });
        // 阅读区底部状态栏常驻(内边与正文同色);字数/行数内容按设置显示。
        // 只读查看器的状态栏由查看器页自己画（文本：只读·行数；图片：只读·尺寸·缩放）。
        if loaded {
            crate::workspace::status_bar::render(app, ui);
        }
        // 目录层:预览（锁住阅读/解锁编辑）挂整栏,分栏挂右栏(相对文档区左移);源码布局不挂。
        // 解锁编辑页目录同样按模型标题顺序定位与滚动跟踪（W4）。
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
    crate::workspace::scroll_sync::tick(app, ui);
}

/// 单栏页:阅读栏(正文列宽上限居中)+ 目录层。
/// 单栏页:阅读栏(正文列宽上限居中)。
fn render_page(app: &mut App, ui: &mut cpui::Ui<'_>) {
    reading(app, ui, true);
}

/// 阅读栏:正文滚动容器铺满 pane,正文列在内容内部限宽居中。
///
/// 滚动条由 scroll 容器绘制,必须贴 pane 边;两侧空白区因此也在滚动命中区内。
fn reading(app: &mut App, ui: &mut cpui::Ui<'_>, capped: bool) {
    let typo = app.typography();
    let geo = crate::workspace::reading_geometry::geometry(
        ui.available_width(),
        app.config.body_width,
        capped,
        &typo,
    );
    ui.column().w_fill().h_fill().children(|ui| {
        reading_body(app, ui, geo);
    });
}
/// 阅读正文:译文视图(开启时)或原文预览;页首/页尾留白取排版规格表。
fn reading_body(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    geo: crate::workspace::reading_geometry::ReadingGeometry,
) {
    let is_dark = ui.theme().is_dark();
    let style = app.reading_style(is_dark);
    let page = style.typo.page;
    // 阅读偏好变化（字号/行距）后旧排版失效：重置基座交互态与缓存。
    let style_key = app.reading_style_key();
    if app.reading_style_key != Some(style_key) {
        if app.reading_style_key.is_some() {
            app.base_reading.reset_doc();
        }
        app.reading_style_key = Some(style_key);
    }
    let mut colors = style;
    colors.content_width = geo.column;
    let base = app.image_base.clone();
    if app.translation_on {
        // 译文视图与原文共用阅读滚动外壳(列宽/页边距在 translate_view 内部)。
        crate::translate::translate_view::render(app, ui, &base, &colors, geo);
        return;
    }
    if let Some(index) = app.outline_target.take() {
        // 目录点击:换目标块并放弃旧动画;本帧拿到高度表后启动新的平滑跳转。
        if let Some(block) = app.outline_blocks.get(index).copied() {
            app.jump_row = Some(block);
            app.scroll_jump = None;
        }
    }
    let jump_row = app
        .scroll_jump
        .as_ref()
        .map(|jump| jump.block)
        .or(app.jump_row);
    let offset = app.viewport.offset();
    let reading_scroll = app.reading_scroll_response;
    let scroll_view = reading_scroll
        .and_then(|response| {
            let rect = response.rect();
            ui.scroll_metrics(&response).map(|metrics| (rect, metrics))
        })
        .map_or((0.0, ui.window_size().1), |(rect, metrics)| {
            (rect.y, metrics.viewport.max(1.0))
        });
    let mut gifs = std::mem::take(&mut app.gifs);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    let mut menu = std::mem::take(&mut app.menu);
    let mut display = app.display.clone();
    let transient = aimio_markdown::typeset::MarkerTransient::EMPTY;
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut jump_y = None;
    let mut jump_offset = None;
    let mut jump_rendered = false;
    let mut link_jump = None;
    let mut link_action = None;
    let mut preview_action = None;
    let mut tops = Vec::new();
    // 阅读页（含分栏右栏）读写会话唯一选区（源字节），不再传规划器内部选区副本。
    let selection_before = app.text.selection();
    let mut selection = selection_before;
    // 分栏左栏源码编辑器持焦点时键盘全选/复制归左栏，右栏覆盖层不重复处理（审计 47·1）。
    let accept_keys = app.layout != Layout::Split || !app.source_editor.focused;
    let scroll = crate::workspace::reading_base::reading_scroll_shell(
        ui,
        geo.column,
        page.top,
        page.bottom,
        |ui| {
            if let Some(editor) = app.rich_editor.editor.as_ref() {
                let map = crate::workspace::reading_base::render_document(
                    ui,
                    &editor.doc,
                    &mut app.base_reading,
                    &colors,
                    &base,
                    jump_row,
                    offset,
                    scroll_view.1.max(1.0),
                    page.top,
                    scroll_view,
                    &app.footnote_index,
                    &mut remote_images,
                    &mut lightbox,
                    &mut gifs,
                    geo.side_space(),
                    &mut menu,
                    &mut selection,
                    &mut display,
                    &transient,
                    &app.wiki_links.status,
                    accept_keys,
                );
                jump_y = map.jump;
                jump_offset = map.jump_offset;
                jump_rendered = map.jump_rendered;
                link_jump = map.link_jump;
                link_action = map.link_action;
                preview_action = map.preview_action;
                tops = map.tops;
            } else {
                // 后台解析尚未回填首屏：先画正文骨架，不让正文区空白等待。
                render_reading_skeleton(ui, geo.column);
            }
        },
    );
    if selection != selection_before {
        app.text.set_selection(selection);
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.selection = selection.snapped(&editor.doc.source);
        }
        // 分栏右栏读写选区：焦点归左栏源码视图，并把光标行滚入视口（reveal_caret）。
        if app.layout == Layout::Split {
            app.source_editor.follow = true;
            app.source_editor.preferred_x = None;
            app.source_editor.refocus = true;
        }
    }
    app.display = display;
    app.gifs = gifs;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    app.menu = menu;
    if !tops.is_empty() {
        app.outline_tops = tops;
    }
    // 本帧高度表给出目标块的内容坐标后启动动画；目标块可能在窗口外，只用估计值。
    // 目标钳到可滚动范围（审计 33·7，与下方恢复偏移同口径）：文档末尾块的内容
    // 坐标超出 max_offset，不钳的话动画尾段写入值被 cpui 钳制后与 last_written
    // 偏差超容差，会被误判为用户滚动而中途丢弃（outline 跟随同场景已钳）。
    let jump_offset = jump_offset
        .and_then(|target| crate::workspace::reading_base::clamp_jump_target(ui, &scroll, target));
    crate::workspace::reading_base::maybe_start_jump(app, jump_row, jump_offset, offset);
    let mut restored = None;
    match app
        .viewport
        .take_restore(app.base_reading.last_layout(), page.top)
    {
        crate::workspace::doc_viewport::ViewportRestore::None => {}
        crate::workspace::doc_viewport::ViewportRestore::Top => {
            // 新文档带锚点跳转（`outline_target` 已落成 jump_row）时优先跳转，不让回顶清掉目标。
            if jump_row.is_none() {
                app.scroll_jump = None;
                app.jump_row = None;
                ui.set_scroll_offset(&scroll, 0.0);
                restored = Some(0.0);
            }
        }
        crate::workspace::doc_viewport::ViewportRestore::Offset(target) => {
            let target = ui
                .scroll_metrics(&scroll)
                .map_or(target, |metrics| target.min(metrics.max_offset()))
                .max(0.0);
            ui.set_scroll_offset(&scroll, target);
            restored = Some(target);
        }
    }
    let requested = crate::workspace::reading_base::advance_jump(
        app,
        ui,
        &scroll,
        offset,
        page.top,
        jump_y.filter(|_| jump_rendered),
    )
    .or(restored);
    // 任务勾选 / 文内锚点 / 相对文档链接：渲染借用归还后交 App 统一处理。
    if let Some(click) = link_action {
        app.handle_link_click(click);
    }
    if let Some(action) = preview_action {
        app.run_preview_action(ui, action);
    }
    // 脚注引用/回链点击:下一帧从新目标启动同一套平滑跳转。
    if let Some(block) = link_jump {
        app.jump_row = Some(block);
        app.scroll_jump = None;
    }
    let offset = requested.unwrap_or_else(|| ui.scroll_offset(&scroll));
    app.reading_scroll_response = Some(scroll);
    if let Some(laid) = app.base_reading.last_layout() {
        app.viewport.record(laid, offset, page.top);
    }
    crate::workspace::outline::sync_active(app, offset);
}

/// 空态:与原版一致——居中标题 + 两行说明,不放图标和按钮(打开入口在「更多」菜单)。
fn render_empty(ui: &mut cpui::Ui<'_>) {
    let (title, hint, samples) = (
        t!("workspace-empty-title"),
        t!("workspace-empty-hint-open"),
        t!("workspace-empty-hint-samples"),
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

/// 文档读盘中/解析前的固定骨架：标题条 + 正文条，与真实阅读列同宽居中。
pub(crate) fn render_document_skeleton(ui: &mut cpui::Ui<'_>) {
    use cpui::{Painter, Rect, Sizing};
    let muted = ui.theme().muted_foreground;
    let border = ui.theme().border;
    ui.column().w_fill().h_fill().items_center().children(|ui| {
        ui.column().w(720.).pt(48.).children(|ui| {
            ui.canvas(Sizing::FILL, 360.).pointer_events_none().paint(
                move |p: &mut Painter<'_>| {
                    let (w, _) = p.size();
                    let widths = [0.42, 0.92, 0.86, 0.78, 0.90, 0.64, 0.82];
                    let mut y = 0.;
                    for (index, ratio) in widths.iter().enumerate() {
                        let h = if index == 0 { 22. } else { 12. };
                        let color = if index == 0 {
                            muted.alpha(0.28)
                        } else {
                            border.alpha(0.85)
                        };
                        p.rounded(Rect::new(0., y, w * ratio, h), h * 0.5, color);
                        y += h + if index == 0 { 26. } else { 14. };
                    }
                },
            );
        });
    });
}

/// 阅读正文解析中的骨架（活文档尚未就绪时显示，不让正文区空白）。
pub(crate) fn render_reading_skeleton(ui: &mut cpui::Ui<'_>, width: f32) {
    use cpui::{Painter, Rect, Sizing};
    let muted = ui.theme().muted_foreground;
    let border = ui.theme().border;
    ui.column().w_fill().items_center().children(|ui| {
        ui.canvas(Sizing::FILL, 260.)
            .pointer_events_none()
            .paint(move |p: &mut Painter<'_>| {
                let w = width.max(160.);
                let mut y = 0.;
                let widths = [0.38, 0.94, 0.88, 0.72];
                for (index, ratio) in widths.iter().enumerate() {
                    let h = if index == 0 { 22. } else { 12. };
                    let color = if index == 0 {
                        muted.alpha(0.28)
                    } else {
                        border.alpha(0.85)
                    };
                    p.rounded(Rect::new(0., y, w * ratio, h), h * 0.5, color);
                    y += h + if index == 0 { 26. } else { 14. };
                }
            });
    });
}

/// 错误态:读取失败给原因与编码提示(不 panic,原版口径)。
fn render_failed(ui: &mut cpui::Ui<'_>, error: &str) {
    let title = t!("common-title-read-failed");
    let hint = t!("workspace-error-hint-encoding");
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

/// 编辑器列：自研源码编辑器（Phase-9，见 `editor/view`），查找条在底部。
fn render_editor_pane(app: &mut App, ui: &mut cpui::Ui<'_>) {
    crate::editor::view::render_editor_pane(app, ui);
}

#[cfg(test)]
#[path = "panes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "split_source_sync_tests.rs"]
mod split_source_sync_tests;

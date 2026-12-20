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
    if layout != Layout::Split {
        app.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::default();
    }
    let loaded = matches!(state, BodyState::Loaded);
    ui.column().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().h_fill().children(|ui| {
            match state {
                BodyState::None => render_empty(ui),
                BodyState::Failed(error) => render_failed(ui, &error),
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
    // 阅读偏好变化（字号/行距）后旧高度表失效；原文与译文两套窗口一起清空。
    let style_key = app.reading_style_key();
    if app.reading_style_key != Some(style_key) {
        if app.reading_style_key.is_some() {
            app.block_window.clear();
            app.translation_window.clear();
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
    let offset = app.preview_scroll;
    let reading_scroll = app.reading_scroll_response;
    let table_viewport = reading_scroll
        .and_then(|response| {
            let rect = response.rect();
            ui.scroll_metrics(&response).map(|metrics| (rect, metrics))
        })
        .map_or(
            crate::preview::table::TableViewport {
                top: 0.,
                height: ui.window_size().1,
                offset,
            },
            |(rect, metrics)| crate::preview::table::TableViewport {
                top: rect.y,
                height: metrics.viewport.max(1.),
                offset: metrics.offset,
            },
        );
    let mut window = std::mem::take(&mut app.block_window);
    let mut code_session = std::mem::take(&mut app.code_session);
    code_session.tables.set_viewport(table_viewport);
    let mut math_cache = std::mem::take(&mut app.math_cache);
    let mut mermaid_cache = std::mem::take(&mut app.mermaid_cache);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    let mut image_cache = std::mem::take(&mut app.image_cache);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut jump_y = None;
    let mut jump_offset = None;
    let mut jump_rendered = false;
    let mut link_jump = None;
    let mut link_action = None;
    let mut tops = Vec::new();
    let scroll = ui
        .scroll()
        .w_fill()
        .h_fill()
        .children_with_response(|ui| {
            ui.column().w_fill().items_center().children(|ui| {
                ui.column()
                    .w(geo.column)
                    .pt(page.top)
                    .pb(page.bottom)
                    .children(|ui| {
                        if let Some(rich) = app
                            .source_rich
                            .as_ref()
                            .filter(|_| app.base_reading.enabled)
                        {
                            let map = crate::workspace::reading_base::render_document(
                                ui,
                                rich,
                                &mut app.base_reading,
                                &colors,
                                &base,
                                jump_row,
                                offset,
                                table_viewport.height.max(1.0),
                                page.top,
                                (table_viewport.top, table_viewport.height),
                                &app.footnote_index,
                                &mut remote_images,
                                &mut lightbox,
                                &mut code_session.gifs,
                            );
                            jump_y = map.jump;
                            jump_offset = map.jump_offset;
                            jump_rendered = map.jump_rendered;
                            link_jump = map.link_jump;
                            link_action = map.link_action;
                            tops = map.tops;
                        } else if let Some(doc) = app.source_doc.as_ref() {
                            let mut code = crate::preview::code::CodeCtx::new(
                                &mut code_session,
                                &mut math_cache,
                                &mut mermaid_cache,
                                &mut remote_images,
                                &mut lightbox,
                                &mut image_cache,
                            );
                            // 整篇预览的脚注索引:解析落地时构建好的共享副本(审计 13·21)。
                            code.footnotes = std::rc::Rc::clone(&app.footnote_index);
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
                            jump_y = map.jump;
                            jump_offset = map.jump_offset;
                            jump_rendered = map.jump_rendered;
                            link_jump = map.link_jump;
                            link_action = map.link_action;
                            tops = map.tops;
                        }
                    });
            });
        })
        .1;
    app.block_window = window;
    app.code_session = code_session;
    app.math_cache = math_cache;
    app.image_cache = image_cache;
    app.mermaid_cache = mermaid_cache;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    if !tops.is_empty() {
        app.outline_tops = tops;
    }
    // 本帧高度表给出目标块的内容坐标后启动动画；目标块可能在窗口外，只用估计值。
    if app.scroll_jump.is_none()
        && let Some(block) = jump_row
        && let Some(target) = jump_offset
    {
        app.scroll_jump = Some(crate::workspace::scroll_motion::ScrollJump::new(
            block,
            offset,
            target.max(0.),
        ));
    }
    let mut requested = None;
    let mut anim = app.scroll_jump.take();
    if std::mem::take(&mut app.preview_scroll_reset) {
        // 换文档：滚动容器隐式 id 不变会沿用旧偏移，显式复位到顶部。
        anim = None;
        app.jump_row = None;
        ui.set_scroll_offset(&scroll, 0.);
        requested = Some(0.);
    }
    if let Some(state) = anim.as_mut() {
        let reduce = app.config.reduce_motion || ui.theme().motion <= 0.;
        if reduce {
            ui.set_scroll_offset(&scroll, state.target);
            requested = Some(state.target);
            anim = None;
            app.jump_row = None;
        } else if crate::workspace::scroll_motion::interrupted(
            ui.scroll_offset(&scroll),
            state.last_written,
        ) {
            // 用户滚轮/拖动/滚动条:立即让位。
            anim = None;
            app.jump_row = None;
        } else {
            let elapsed = state.elapsed();
            let next =
                crate::workspace::scroll_motion::jump_offset(state.from, state.target, elapsed);
            ui.set_scroll_offset(&scroll, next);
            state.last_written = Some(next);
            requested = Some(next);
            let mut finish = false;
            if elapsed >= crate::workspace::scroll_motion::JUMP_DURATION {
                // 到达后按实测位置校正；目标块未渲染则接受估计值（进入窗口后再校准）。
                if jump_rendered && let Some(rect_y) = jump_y {
                    let delta = rect_y - scroll.rect().y - page.top;
                    let corrected = (offset + delta).max(0.);
                    if (corrected - state.target).abs() > 0.5
                        && state.corrections < crate::workspace::scroll_motion::MAX_CORRECTIONS
                    {
                        state.from = next;
                        state.target = corrected;
                        state.started = std::time::Instant::now();
                        state.last_written = None;
                        state.corrections += 1;
                    } else {
                        finish = true;
                    }
                } else {
                    finish = true;
                }
            }
            if finish {
                anim = None;
                app.jump_row = None;
            } else {
                ui.request_repaint();
            }
        }
    }
    app.scroll_jump = anim;
    // 任务勾选 / 文内锚点 / 相对文档链接：渲染借用归还后交 App 统一处理。
    if let Some(click) = link_action {
        app.handle_link_click(click);
    }
    // 脚注引用/回链点击:下一帧从新目标启动同一套平滑跳转。
    if let Some(block) = link_jump {
        app.jump_row = Some(block);
        app.scroll_jump = None;
    }
    let offset = requested.unwrap_or_else(|| ui.scroll_offset(&scroll));
    app.reading_scroll_response = Some(scroll);
    app.preview_scroll = offset;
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

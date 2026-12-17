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
    let colors = style;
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

/// 编辑器列:查找条(开时)+ mono 文本域,占满;翻译进行中冻结(原版 readonly 口径)。
///
/// 改动即时比对置 dirty(原版内容比对口径);response 存进 App 供选区命令与
/// 查找替换在当帧后续步骤(快捷键处理)使用。
fn render_editor_pane(app: &mut App, ui: &mut cpui::Ui<'_>) {
    // 源码区与阅读区同一套页边:左右 24、上下与预览页对齐(上 5 / 下 12);
    // 编辑器本身无边框/圆角/焦点环。
    // cpui TextInput 没有内部 padding 接口;去掉父级 padding 会让文字贴边,
    // 滚动条贴页边因此暂不可得,降级登记在 roadmap backlog。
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
                t!("settings-editor-selection-bold"),
                t!("settings-editor-selection-code"),
                t!("settings-editor-selection-link"),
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
                    ui.menu_item(t!("settings-translate-selection"))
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

#[cfg(test)]
mod tests {
    use cpui_test::{Harness, Role, Setup};
    use std::time::Duration;

    /// 连续滚轮滚动时 offset 单调前进，不因窗口化/高度回填回退或大幅跳变。
    #[test]
    fn wheel_scroll_offsets_move_forward_smoothly() {
        let root = std::env::temp_dir().join(format!("aimio-scroll-feel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut text = String::new();
        for index in 0..120 {
            text.push_str(&format!("段落 {index}。\n\n"));
        }
        let path = root.join("long.md");
        std::fs::write(&path, text).unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(true),
            crate::boot::offscreen("preview", Some(path), None, false),
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while harness.find(Role::Label, "段落 0。").is_none() {
            assert!(std::time::Instant::now() < deadline, "文档未落地");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut offsets = Vec::new();
        for _ in 0..20 {
            harness.ctx.input.scroll_notches = true;
            harness.scroll_at((700., 400.), 0., 80.);
            harness.advance(Duration::from_millis(16));
            offsets.push(harness.app.preview_scroll);
        }
        for pair in offsets.windows(2) {
            assert!(
                pair[1] + 0.5 >= pair[0],
                "content moved backwards while scrolling down: {offsets:?}"
            );
            assert!(
                pair[1] - pair[0] < 200.,
                "one frame jumped while scrolling: {offsets:?}"
            );
        }
        assert!(offsets.last().copied().unwrap_or(0.) > offsets[0] + 100.);
        let _ = std::fs::remove_dir_all(&root);
    }
}

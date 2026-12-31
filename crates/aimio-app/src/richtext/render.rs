//! 解锁编辑页渲染入口与步骤（自 `mod.rs` 外移控体量）：
//! 基座排版/场景/媒体绘制 + 编辑覆盖层。

use aimio_markdown::document::{DocPos, PlacePath};
use aimio_markdown::query;
use cpui::Ui;

use crate::app::App;

use super::{
    block_handle, blocks, context_menu, find, hits, inline_edit, input, overlay, panels,
    selection_toolbar, slash_menu,
};

/// 解锁编辑页渲染入口：基座排版/场景/媒体绘制 + 编辑覆盖层。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if let Err(error) = app.ensure_rich_session() {
        app.page_locked = true;
        app.message = Some(aimio_i18n::t!("richtext-parse-failed", error = error).to_string());
        return;
    }
    if app.rich_editor.editor.is_none() {
        // 长文档后台导入编辑会话中：先画编辑页骨架，不阻塞 UI 线程（规范 12）。
        crate::workspace::panes::render_document_skeleton(ui);
        return;
    }
    let panel_fades = panels::prime(ui, app);
    find::sync_state(&mut app.rich_editor);
    let style = app.reading_style(ui.theme().is_dark());
    let geo = crate::workspace::reading_geometry::geometry(
        ui.available_width(),
        app.config.body_width,
        true,
        &style.typo,
    );
    app.rich_editor.col_x = geo.side_space();
    app.rich_editor.col_w = geo.column;
    let fonts = ui.font_system().clone();
    let page = style.typo.page;
    let page_top = page.top;
    let now = ui.elapsed();
    if let Some(wake) = blocks::expire_copied(&mut app.rich_editor, now) {
        ui.request_repaint_after(wake.saturating_sub(now));
    }
    if blocks::refresh_hover(&mut app.rich_editor, ui.pointer()) {
        ui.request_repaint();
    }
    blocks::retain_expanded_block(&app.rich_editor, &mut app.display);
    let code_folds = blocks::code_fold_progress(ui, &app.rich_editor);
    let ui_state = blocks::ui_state(&app.rich_editor, now, &code_folds, app.display.expanded);
    let view_h = if app.rich_editor.view_h > 1.0 {
        app.rich_editor.view_h
    } else {
        ui.window_size().1
    };
    let view_offset = app.viewport.offset();
    let viewport = (view_offset - page_top, view_offset - page_top + view_h);

    // IME 预编辑占位：组合文本作为临时文档交给基座排版，光标后的文字与折行随预编辑
    // 增长正确让位；不进入真实文档与历史。预编辑区间留给覆盖层画下划线。
    let PreeditState {
        composed,
        underline: preedit_underline,
        display_selection,
        source_underline,
        source_caret_pos,
    } = preedit_state(app, ui);

    // 标记显隐统一走源区间：光标接触元素的 reveal 只作当前视图瞬态输入。
    let transient = if app.config.show_markup
        && app.rich_editor.focused
        && app.rich_editor.source_focus.is_none()
    {
        let doc = composed.as_ref().map_or_else(
            || &app.rich_editor.editor.as_ref().expect("rich session").doc,
            |temp| &temp.doc,
        );
        aimio_markdown::typeset::MarkerTransient {
            reveal_ranges: query::marker_reveal_ranges(doc, &display_selection.caret),
        }
    } else {
        aimio_markdown::typeset::MarkerTransient::default()
    };

    let laid = layout_editing_document(
        app,
        ui,
        &style,
        &fonts,
        geo,
        viewport,
        composed.as_ref(),
        &transient,
        &ui_state,
    );

    let source_focus = app.rich_editor.source_focus;
    let source_selection = source_focus.map(|_| app.text.selection());
    let selection = if source_focus.is_some() {
        None
    } else if composed.is_some() {
        Some(display_selection)
    } else {
        app.rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.doc_selection().clone())
    };
    let focused = app.rich_editor.focused;
    let selection_color = ui.theme().selection;
    let ink = ui.theme().foreground;
    let elapsed = ui.elapsed().as_millis();
    let label = aimio_i18n::t!("richtext-editor-label");
    // 无障碍值走缓存（审计 27·13）：每帧只 clone Arc（原子计数），不再每帧
    // 分配 + memcpy 最多 256KB 文本；缓存随 synced_text 变化重建。
    let aria_value = std::sync::Arc::clone(&app.rich_editor.aria_value);
    let total_h = if laid.blocks.is_empty() {
        (style.typo.body.line_height * 3.0).max(100.0)
    } else {
        laid.total_height.max(1.0)
    };
    let scene = crate::md_base::scene(&laid, viewport, &ui_state);
    // 表外操作图标超出内容列右缘：画布向右扩宽到页边留白内，否则图标被列宽裁剪不可见。
    let canvas_w = geo.column + laid.chrome_overhang(geo.column).min(geo.side_space());
    let engine = crate::md_base::CpuiText(&fonts);
    let find_highlights = find::highlight_rects(&laid, &engine, &app.rich_editor.find, viewport);
    let mut gifs = std::mem::take(&mut app.gifs);
    let source_caret = source_focus.and_then(|block| {
        let offset = source_caret_pos.unwrap_or(app.text.selection().caret);
        query::source_card_caret_rect(&laid, &engine, block, offset)
    });
    let caret_base = source_caret.or_else(|| {
        selection.as_ref().and_then(|selection| {
            overlay::caret_anchor(
                &laid,
                &engine,
                selection,
                style.typo.body.line_height,
                style.typo.body.size,
            )
        })
    });
    // 光标位移/重新聚焦时重置闪烁相位：游走期间保持可见（避免时有时无）。
    let target_key = caret_base.map(|anchor| {
        (
            anchor.x.to_bits(),
            anchor.y.to_bits(),
            anchor.width.to_bits(),
            anchor.height.to_bits(),
        )
    });
    let blink_start: u128 = ui.local_mut(
        "richtext-caret-blink",
        || (target_key, elapsed),
        |slot: &mut (Option<(u32, u32, u32, u32)>, u128)| {
            if !focused || slot.0 != target_key {
                *slot = (target_key, elapsed);
            }
            slot.1
        },
    );
    let caret_visible = elapsed.saturating_sub(blink_start) % 1000 < 500;

    let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
        ui.column().w_fill().items_center().children(|ui| {
            ui.column()
                .w(geo.column)
                .pt(page_top)
                .pb(page.bottom)
                .children(|ui| {
                    // 媒体元素先绘制、画布后绘制：画布上的焦点环 / 按钮 / 选区显示在图片之上。
                    crate::md_base::paint_media(
                        ui,
                        &fonts,
                        &scene,
                        crate::md_base::PaintConfig {
                            width: canvas_w,
                            height: total_h,
                            offset: (0.0, page_top),
                            still: style.still,
                            passive: false,
                            gifs: Some(&mut gifs),
                            media_chrome: None,
                        },
                    );
                    // 光标平滑（Q-204-I）：键在闭包外推进，画布内只消费平滑后的位置；
                    // 失焦每帧对齐到当前锚点，重新聚焦时不会从旧位置飞入。
                    let caret = caret_base.map(|anchor| {
                        let (x, y, h) = if focused {
                            let spring = crate::ui::motion::caret_spring();
                            (
                                ui.spring_with("richtext-caret-x", anchor.x, spring),
                                ui.spring_with("richtext-caret-y", anchor.y, spring),
                                ui.spring_with("richtext-caret-h", anchor.height, spring),
                            )
                        } else {
                            (
                                ui.snap_spring("richtext-caret-x", anchor.x),
                                ui.snap_spring("richtext-caret-y", anchor.y),
                                ui.snap_spring("richtext-caret-h", anchor.height),
                            )
                        };
                        (anchor, (x, y, h))
                    });
                    ui.canvas(canvas_w, total_h)
                        .ime()
                        .track_pointer()
                        .aria_role(cpui::accesskit::Role::MultilineTextInput)
                        .aria_label(label)
                        .aria_value(&*aria_value)
                        .paint(|p| {
                            for (rect, color) in &find_highlights {
                                p.rect(*rect, *color);
                            }
                            if let (Some(block), Some(source_selection)) =
                                (source_focus, source_selection)
                            {
                                if let Some(underline) = source_underline.clone() {
                                    let preedit_selection =
                                        aimio_markdown::document::SourceSelection::new(
                                            underline.start,
                                            underline.end,
                                        );
                                    for rect in query::source_card_selection_rects(
                                        &laid,
                                        &engine,
                                        block,
                                        preedit_selection,
                                    ) {
                                        let y = rect.y + rect.height - 1.5;
                                        p.line(
                                            (rect.x, y),
                                            (rect.x + rect.width, y),
                                            1.0,
                                            style.colors.caption,
                                        );
                                    }
                                } else {
                                    for rect in query::source_card_selection_rects(
                                        &laid,
                                        &engine,
                                        block,
                                        source_selection,
                                    ) {
                                        p.rect(
                                            cpui::Rect::new(
                                                rect.x,
                                                rect.y,
                                                rect.width,
                                                rect.height,
                                            ),
                                            selection_color,
                                        );
                                    }
                                }
                            } else if let Some(selection) = selection.as_ref() {
                                overlay::paint_selection(
                                    p,
                                    &laid,
                                    &engine,
                                    selection,
                                    selection_color,
                                );
                            }
                            crate::md_base::paint_ops(p, &fonts, &scene);
                            crate::preview::media_chrome::paint_media_chrome(
                                p, &laid, &ui_state, &style,
                            );
                            if focused && let Some((anchor, shown)) = caret {
                                overlay::paint_caret(
                                    p,
                                    &laid,
                                    &engine,
                                    preedit_underline.as_ref(),
                                    &style,
                                    caret_visible,
                                    ink,
                                    anchor,
                                    shown,
                                );
                            }
                        })
                })
        })
    });
    app.gifs = gifs;
    finish_editing_canvas(app, ui, &laid, &scroll_resp, &canvas, &scene, page_top);
    render_editing_overlays(
        app,
        ui,
        &laid,
        &scene,
        &canvas,
        &scroll_resp,
        &fonts,
        &engine,
        geo.column,
        panel_fades,
        blink_start,
        page_top,
    );
}

struct PreeditState {
    composed: Option<aimio_markdown::document::RichEditor>,
    underline: Option<aimio_markdown::document::DocSelection>,
    display_selection: aimio_markdown::document::DocSelection,
    /// 源码卡预编辑在整篇源文本中的字节区间（临时文档坐标）。
    source_underline: Option<std::ops::Range<usize>>,
    /// 源码卡预编辑光标（预编辑文本末尾，临时文档坐标）。
    source_caret_pos: Option<usize>,
}

fn preedit_state(app: &App, ui: &Ui<'_>) -> PreeditState {
    let mut composed: Option<aimio_markdown::document::RichEditor> = None;
    let mut preedit_underline: Option<aimio_markdown::document::DocSelection> = None;
    let mut source_underline: Option<std::ops::Range<usize>> = None;
    let mut source_caret_pos: Option<usize> = None;
    if app.rich_editor.focused && !ui.input().preedit.is_empty() {
        let preedit = ui.input().preedit.replace("\r\n", "\n").replace('\r', "\n");
        if !preedit.is_empty() {
            let editor = app.rich_editor.editor.as_ref().expect("rich session");
            if app.rich_editor.source_focus.is_some() {
                // 源码卡：组合文本插入临时源文本并重解析派生文档（块 id 保持，展开态不变）。
                let range = app.text.selection().range();
                let mut temp_text = app.text.text().to_owned();
                temp_text.replace_range(range.clone(), &preedit);
                if let Ok(doc) =
                    aimio_markdown::document::reparse_preserving_ids(&temp_text, &editor.doc)
                {
                    source_underline = Some(range.start..range.start + preedit.len());
                    source_caret_pos = Some(range.start + preedit.len());
                    composed = Some(aimio_markdown::document::RichEditor::new(doc));
                }
            } else {
                let mut temp = aimio_markdown::document::RichEditor::new(editor.doc.clone());
                temp.set_selection(editor.doc_selection().clone());
                temp.pending_marks = editor.pending_marks.clone();
                if temp
                    .insert_text(&preedit, aimio_markdown::document::EditKind::Ime)
                    .is_ok()
                {
                    let start = editor.doc.ordered_selection(&editor.doc_selection()).0;
                    preedit_underline = Some(aimio_markdown::document::DocSelection::new(
                        start,
                        temp.doc_selection().caret,
                    ));
                    composed = Some(temp);
                }
            }
        }
    }
    let display_selection = match composed.as_ref() {
        Some(temp) => temp.doc_selection(),
        None => app
            .rich_editor
            .editor
            .as_ref()
            .expect("rich session")
            .doc_selection(),
    };
    PreeditState {
        composed,
        underline: preedit_underline,
        display_selection,
        source_underline,
        source_caret_pos,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_editing_document(
    app: &mut App,
    ui: &mut Ui<'_>,
    style: &crate::preview::document_theme::ReadingStyle,
    fonts: &cpui::FontSystem,
    geo: aimio_markdown::render::reading::ReadingGeometry,
    viewport: (f32, f32),
    composed: Option<&aimio_markdown::document::RichEditor>,
    transient: &aimio_markdown::typeset::MarkerTransient,
    ui_state: &aimio_markdown::typeset::UiState,
) -> aimio_markdown::typeset::LaidDoc {
    let base = app.image_base.clone();
    let (laid, wanted) = {
        let display_doc = match composed {
            Some(temp) => &temp.doc,
            None => &app.rich_editor.editor.as_ref().expect("rich session").doc,
        };
        let cache = &mut app.base_reading.cache;
        cache.set_base_path(Some(base));
        cache.set_scale_factor(ui.scale_factor());
        let laid = cache.layout_windowed_with_ui(
            display_doc,
            style,
            fonts,
            geo.column,
            crate::md_base::DisplayOptions {
                editing: true,
                mark_visibility: if app.config.show_markup {
                    crate::md_base::types::MarkVisibility::Smart
                } else {
                    crate::md_base::types::MarkVisibility::Hidden
                },
                ..Default::default()
            },
            &app.display,
            transient,
            viewport,
            ui_state,
        );
        let wanted = cache.remote_wanted();
        (laid, wanted)
    };
    // 用显示文档（含预编辑）算大纲行位；预编辑不改变块结构。
    let outline_tops = match composed {
        Some(temp) => query::outline_tops(&laid, &temp.doc),
        None => match app.rich_editor.editor.as_ref() {
            Some(editor) => query::outline_tops(&laid, &editor.doc),
            None => Vec::new(),
        },
    };
    crate::md_base::remote::observe(&mut app.rich_editor.remote_watch, wanted);
    let watch = app.rich_editor.remote_watch.clone();
    let mut remote = std::mem::take(&mut app.remote_images);
    remote.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    for (url, px) in watch {
        match crate::md_base::remote::poll(ui, &url, px, style.still, &mut remote) {
            crate::md_base::remote::RemoteState::Ready(content) => {
                if app
                    .base_reading
                    .cache
                    .set_remote_image(url.clone(), std::rc::Rc::new(content))
                {
                    ui.request_repaint();
                }
                crate::md_base::remote::forget(&mut app.rich_editor.remote_watch, &url);
            }
            crate::md_base::remote::RemoteState::Failed => {
                crate::md_base::remote::forget(&mut app.rich_editor.remote_watch, &url);
            }
            crate::md_base::remote::RemoteState::Pending => {}
        }
    }
    app.remote_images = remote;

    // 初始/失效光标规范化到首个可编辑位置（不破坏已有选区）。
    // 预编辑期间排版文档是派生副本，不能拿它改写真实光标。
    if composed.is_none()
        && let Some(editor) = app.rich_editor.editor.as_mut()
        && editor.doc_selection().is_empty()
    {
        let normalized =
            query::caret::normalize_caret(&laid, &editor.doc, &editor.doc_selection().caret);
        if normalized != editor.doc_selection().caret {
            editor.select_caret(normalized);
        }
    }

    // 无条件写(审计 27·17):空大纲也要覆盖,避免上一篇文档的行位表残留。
    // 落点先消费局部表再整体 move 进 app(免每帧克隆,审计 27·20);
    // 后续大纲高亮改读 app.outline_tops。
    if let Some(index) = app.outline_target.take()
        && let Some(&(source_index, _)) = outline_tops.get(index)
        && let Some(block) = app
            .rich_editor
            .editor
            .as_ref()
            .and_then(|editor| editor.doc.blocks.get(source_index))
    {
        let pos = DocPos {
            block: block.id,
            path: PlacePath::Text,
            offset: 0,
        };
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.select_caret(pos);
        }
        app.rich_editor.follow = true;
        app.outline_active = Some(index);
        app.outline_reveal = true;
        ui.request_repaint();
    }
    app.outline_tops = outline_tops;
    laid
}

#[allow(clippy::too_many_arguments)]
fn finish_editing_canvas(
    app: &mut App,
    ui: &mut Ui<'_>,
    laid: &crate::md_base::LaidDoc,
    scroll_resp: &cpui::Response,
    canvas: &cpui::Response,
    scene: &aimio_markdown::scene::Scene,
    page_top: f32,
) {
    let offset = match app.viewport.take_restore(Some(laid), page_top) {
        crate::workspace::doc_viewport::ViewportRestore::None => ui.scroll_offset(scroll_resp),
        crate::workspace::doc_viewport::ViewportRestore::Top => {
            app.scroll_jump = None;
            app.jump_row = None;
            ui.set_scroll_offset(scroll_resp, 0.0);
            0.0
        }
        crate::workspace::doc_viewport::ViewportRestore::Offset(target) => {
            let target = ui
                .scroll_metrics(scroll_resp)
                .map_or(target, |metrics| target.min(metrics.max_offset()))
                .max(0.0);
            ui.set_scroll_offset(scroll_resp, target);
            target
        }
    };
    app.viewport.record(laid, offset, page_top);
    let view_h = ui
        .scroll_metrics(scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_h = view_h.max(1.0);
    app.rich_editor.last_origin = Some((canvas.rect().x, canvas.rect().y));
    app.rich_editor.laid = Some(laid.clone());
    #[cfg(test)]
    {
        app.rich_editor.scene_hits = scene.hits.clone();
    }
    #[cfg(not(test))]
    let _ = scene;
}

#[allow(clippy::too_many_arguments)]
fn render_editing_overlays(
    app: &mut App,
    ui: &mut Ui<'_>,
    laid: &crate::md_base::LaidDoc,
    scene: &aimio_markdown::scene::Scene,
    canvas: &cpui::Response,
    scroll_resp: &cpui::Response,
    fonts: &cpui::FontSystem,
    engine: &crate::md_base::CpuiText<'_>,
    column: f32,
    panel_fades: panels::PanelFades,
    blink_start: u128,
    page_top: f32,
) {
    slash_menu::validate(&mut app.rich_editor);
    selection_toolbar::sync(&mut app.rich_editor);
    inline_edit::render_math_panel(app, ui, scene, canvas);
    input::handle_input(app, ui, canvas, scroll_resp, laid, fonts, scene);
    if app.rich_editor.refocus {
        // 程序回焦画布会让 cpui 把整块画布滚入视口（视作超大目标对齐顶部）；
        // 下一帧按同一视口锚点恢复，避免菜单/工具栏命令把文档拉回文首。
        app.viewport.pending_anchor = app.viewport.anchor;
        ui.focus(canvas);
        app.rich_editor.focused = true;
        app.rich_editor.refocus = false;
    }
    let scroll_rect = scroll_resp.rect();
    #[cfg(test)]
    {
        app.rich_editor.view_rect = Some(scroll_rect);
    }
    hits::render_link_hint(app, ui, scene, canvas);
    hits::render_hits(app, ui, canvas, scene, scroll_rect);
    let drag_poll = block_handle::render(app, ui, canvas, laid, scroll_rect, scroll_resp);
    if !drag_poll.inhibit_context {
        context_menu::render(app, ui, canvas, laid, scene);
    }
    selection_toolbar::render(app, ui, canvas, laid, engine, scroll_rect);
    slash_menu::render(app, ui, canvas, laid, engine, scroll_rect);
    let find_progress = panel_fades.find;
    panels::render(app, ui, laid, scene, canvas, fonts, column, panel_fades);
    find::render_overlay(app, ui, scroll_rect, find_progress);

    if app.outline_open && !app.outline_tops.is_empty() {
        let current_source = app.rich_editor.editor.as_ref().and_then(|editor| {
            let block = editor.doc_selection().caret.block;
            editor.doc.blocks.iter().position(|b| b.id == block)
        });
        let active = current_source.and_then(|source| {
            app.outline_tops
                .iter()
                .rposition(|&(source_index, _)| source_index <= source)
        });
        if active != app.outline_active {
            app.outline_active = active;
            app.outline_reveal = true;
        }
    }
    input::scroll_caret_into_view(app, ui, scroll_resp, laid, fonts, page_top);
    find::scroll_to_match(app, ui, scroll_resp, laid, fonts, page_top);
    if app.rich_editor.focused {
        let since = ui.elapsed().as_millis().saturating_sub(blink_start);
        ui.request_repaint_after(std::time::Duration::from_millis((500 - since % 500) as u64));
    }
}

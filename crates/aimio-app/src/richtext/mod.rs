//! 所见即所得编辑页（解锁态，Phase-12 M4d）：
//! 显示层统一走基座 `typeset`/`scene`/`query` + `md_base::paint`（与阅读页一比一渲染，
//! 图片/网络图片/徽标/代码块/表格/callout/列表/公式/图表全部同一套外观）；
//! 本组只保留编辑能力覆盖层（基础文本类输入/选区/光标/IME/剪贴板/撤销/格式命令）。
//!
//! 第一轮编辑范围：段落/标题/列表项/引用正文（基础文本）与公式/图表源码框（保留现有
//! 「源码 + 渲染同显」态）；代码块/表格/callout/图片/HTML/frontmatter 等属性块只读显示，
//! 其编辑方式后期重新设计。

mod bar;
mod block_drag;
mod block_handle;
mod blocks;
mod bridge;
mod callout_bar;
mod clipboard;
mod command;
mod command_choices;
mod context_menu;
mod find;
mod hits;
mod inline_edit;
mod input;
mod input_source;
mod lang_bar;
mod links;
mod overlay;
mod panels;
mod popup_list;
mod selection_toolbar;
mod slash_menu;
#[cfg(test)]
mod tests;

use aimio_markdown::document::{DocPos, PlacePath};
use aimio_markdown::query;
use cpui::Ui;

use crate::app::App;

pub(crate) use bridge::{poll_offscreen_unlock, poll_session};
mod state;
pub(crate) use state::{RichEditorState, source_card_editable};

impl RichEditorState {
    /// 重建无障碍值缓存（超限截断口径与原每帧计算一致；审计 27·13）。
    pub(crate) fn rebuild_aria_value(&mut self) {
        let text = self.synced_text.as_str();
        self.aria_value = if text.len() <= 256 * 1024 {
            text.into()
        } else {
            let mut end = 64 * 1024;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            text[..end].into()
        };
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// 离开文档正文页：释放编辑会话工作集与覆盖层状态，但保留唯一活文档 `RichDoc`
    /// （预览页直接消费它，返回时按当前视口懒重排回填；Q-211 设计「保留解析后的文档模型」）。
    /// 在途编辑会话导入随之作废；返回解锁编辑页按 `synced_text` 失配重导入。
    pub(crate) fn release_document_page(&mut self) {
        let editor = self.editor.take();
        let live_prefix = self.live_prefix;
        *self = Self::default();
        if let Some(mut editor) = editor {
            editor.release_editing_session();
            self.editor = Some(editor);
            self.live_prefix = live_prefix;
        }
    }

    /// 重新导入/切换文档后清掉输入态（光标闪烁/拖选/预编辑/滚动跟随）。
    pub(crate) fn focus_reset(&mut self) {
        self.focused = false;
        self.dragging = None;
        self.drag_origin = None;
        self.preferred_x = None;
        self.follow = false;
        self.last_preedit.clear();
        self.refocus = false;
        self.remote_watch.clear();
        self.find = Default::default();
        self.link_edit = None;
        self.math_edit = None;
        self.lang_edit = None;
        self.callout_edit = None;
        self.toolbar = Default::default();
        self.slash = None;
        self.menu_clipboard = None;
        self.menu_expand = None;
        self.menu_code = None;
        self.menu_object = None;
        self.menu_table = None;
        self.menu_callout = None;
        self.block_handle = Default::default();
        self.laid = None;
        self.last_origin = None;
        self.unwrapped.clear();
        self.frontmatter_open.clear();
        self.copied.clear();
        self.hover = None;
        self.hover_media = None;
        self.action_hover = None;
        self.source_open = None;
        self.source_fading = None;
        self.source_media.clear();
        self.scroll_x.clear();
        if let Some(editor) = self.editor.as_mut() {
            editor.clear_pending();
        }
    }

    /// 失焦/离开编辑页/切布局时清 pending marks（文档与历史不动）。
    pub(crate) fn clear_pending(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.clear_pending();
        }
    }

    /// 块手柄按住/拖拽手势进行中（候选按住或拖动中）：阻断选区/全局动作/右键菜单。
    pub(crate) fn block_drag_engaged(&self) -> bool {
        self.block_handle.drag.is_some()
    }

    /// 离开编辑页可见态：清焦点与 pending marks；重新进入恢复默认折叠。
    pub(crate) fn blur(&mut self) {
        self.focused = false;
        self.clear_pending();
        self.dragging = None;
        self.drag_origin = None;
        self.source_open = None;
        self.source_fading = None;
        self.source_media.clear();
        self.hover = None;
        self.hover_media = None;
        // 离开编辑页/失焦后不再观察远程图片：旧在途任务由 `RemoteImages::end_frame` 释放名额（审计 36 Should 16）。
        self.remote_watch.clear();
    }
}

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
    let base = app.image_base.clone();
    let page = style.typo.page;
    let page_top = page.top;
    let now = ui.elapsed();
    if let Some(wake) = blocks::expire_copied(&mut app.rich_editor, now) {
        ui.request_repaint_after(wake.saturating_sub(now));
    }
    if blocks::refresh_hover(&mut app.rich_editor, ui.pointer()) {
        ui.request_repaint();
    }
    // 媒体源码卡展开进度：每帧对可折叠源码的媒体块登记 fold key（首次展开从 0 起动画）。
    let reveals = blocks::media_reveals(ui, &mut app.rich_editor);
    let mut ui_state = blocks::ui_state(&app.rich_editor, now, &reveals);
    let view_h = if app.rich_editor.view_h > 1.0 {
        app.rich_editor.view_h
    } else {
        ui.window_size().1
    };
    let view_offset = app.viewport.offset();
    let viewport = (view_offset - page_top, view_offset - page_top + view_h);

    // IME 预编辑占位：组合文本作为临时文档交给基座排版，光标后的文字与折行随预编辑
    // 增长正确让位；不进入真实文档与历史。预编辑区间留给覆盖层画下划线。
    let mut composed: Option<aimio_markdown::document::RichEditor> = None;
    let mut preedit_underline: Option<aimio_markdown::document::DocSelection> = None;
    if app.rich_editor.focused && !ui.input().preedit.is_empty() {
        let preedit = ui.input().preedit.replace("\r\n", "\n").replace('\r', "\n");
        if !preedit.is_empty() {
            let editor = app.rich_editor.editor.as_ref().expect("rich session");
            let mut temp = aimio_markdown::document::RichEditor::new(editor.doc.clone());
            temp.set_selection(editor.selection.clone());
            temp.pending_marks = editor.pending_marks.clone();
            if temp
                .insert_text(&preedit, aimio_markdown::document::EditKind::Ime)
                .is_ok()
            {
                let start = editor.doc.ordered_selection(&editor.selection).0;
                preedit_underline = Some(aimio_markdown::document::DocSelection::new(
                    start,
                    temp.selection.caret.clone(),
                ));
                composed = Some(temp);
            }
        }
    }
    let display_selection = match composed.as_ref() {
        Some(temp) => temp.selection.clone(),
        None => app
            .rich_editor
            .editor
            .as_ref()
            .expect("rich session")
            .selection
            .clone(),
    };
    // 智能标记只在聚焦编辑时跟随光标显现；未聚焦时保留的默认/旧选区不提前显示标记。
    if app.config.show_markup && app.rich_editor.focused {
        let caret = display_selection.caret.clone();
        let block = caret.block;
        ui_state.block_mut(block).caret = Some(caret);
    }

    let (laid, wanted) = {
        let display_doc = match composed.as_ref() {
            Some(temp) => &temp.doc,
            None => &app.rich_editor.editor.as_ref().expect("rich session").doc,
        };
        let cache = &mut app.base_reading.cache;
        cache.set_base_path(Some(base.clone()));
        cache.set_scale_factor(ui.scale_factor());
        let laid = cache.layout_windowed_with_ui(
            display_doc,
            &style,
            &fonts,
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
            viewport,
            &ui_state,
        );
        let wanted = cache.remote_wanted();
        (laid, wanted)
    };
    // 用显示文档（含预编辑）算大纲行位；预编辑不改变块结构。
    let outline_tops = match composed.as_ref() {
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
        && editor.selection.is_empty()
    {
        let normalized = query::caret::normalize_caret(&laid, &editor.doc, &editor.selection.caret);
        if normalized != editor.selection.caret {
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

    let selection = if composed.is_some() {
        Some(display_selection)
    } else {
        app.rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.selection.clone())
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
    let caret_base = selection.as_ref().and_then(|selection| {
        overlay::caret_anchor(
            &laid,
            &engine,
            selection,
            style.typo.body.line_height,
            style.typo.body.size,
        )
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
                            if let Some(selection) = selection.as_ref() {
                                overlay::paint_selection(
                                    p,
                                    &laid,
                                    &engine,
                                    selection,
                                    selection_color,
                                );
                            }
                            crate::md_base::paint_ops(p, &fonts, &scene);
                            overlay::paint_media_chrome(p, &laid, &ui_state, &style);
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
    let offset = match app.viewport.take_restore(Some(&laid), page_top) {
        crate::workspace::doc_viewport::ViewportRestore::None => ui.scroll_offset(&scroll_resp),
        crate::workspace::doc_viewport::ViewportRestore::Top => {
            app.scroll_jump = None;
            app.jump_row = None;
            ui.set_scroll_offset(&scroll_resp, 0.0);
            0.0
        }
        crate::workspace::doc_viewport::ViewportRestore::Offset(target) => {
            let target = ui
                .scroll_metrics(&scroll_resp)
                .map_or(target, |metrics| target.min(metrics.max_offset()))
                .max(0.0);
            ui.set_scroll_offset(&scroll_resp, target);
            target
        }
    };
    app.viewport.record(&laid, offset, page_top);
    let view_h = ui
        .scroll_metrics(&scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_h = view_h.max(1.0);
    app.rich_editor.last_origin = Some((canvas.rect().x, canvas.rect().y));
    app.rich_editor.laid = Some(laid.clone());
    #[cfg(test)]
    {
        app.rich_editor.scene_hits = scene.hits.clone();
    }

    slash_menu::validate(&mut app.rich_editor);
    selection_toolbar::sync(&mut app.rich_editor);
    inline_edit::render_math_panel(app, ui, &scene, &canvas);
    input::handle_input(app, ui, &canvas, &scroll_resp, &laid, &fonts, &scene);
    if app.rich_editor.refocus {
        // 程序回焦画布会让 cpui 把整块画布滚入视口（视作超大目标对齐顶部）；
        // 下一帧按同一视口锚点恢复，避免菜单/工具栏命令把文档拉回文首。
        app.viewport.pending_anchor = app.viewport.anchor;
        ui.focus(&canvas);
        app.rich_editor.focused = true;
        app.rich_editor.refocus = false;
    }
    let scroll_rect = scroll_resp.rect();
    #[cfg(test)]
    {
        app.rich_editor.view_rect = Some(scroll_rect);
    }
    hits::render_link_hint(app, ui, &scene, &canvas);
    hits::render_hits(app, ui, &canvas, &scene, scroll_rect);
    let drag_poll = block_handle::render(app, ui, &canvas, &laid, scroll_rect, &scroll_resp);
    if !drag_poll.inhibit_context {
        context_menu::render(app, ui, &canvas, &laid, &scene);
    }
    selection_toolbar::render(app, ui, &canvas, &laid, &engine, scroll_rect);
    slash_menu::render(app, ui, &canvas, &laid, &engine, scroll_rect);
    let find_progress = panel_fades.find;
    panels::render(
        app,
        ui,
        &laid,
        &scene,
        &canvas,
        &fonts,
        geo.column,
        panel_fades,
    );
    find::render_overlay(app, ui, scroll_rect, find_progress);

    if app.outline_open && !app.outline_tops.is_empty() {
        let current_source = app.rich_editor.editor.as_ref().and_then(|editor| {
            let block = editor.selection.caret.block;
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
    input::scroll_caret_into_view(app, ui, &scroll_resp, &laid, &fonts, page_top);
    find::scroll_to_match(app, ui, &scroll_resp, &laid, &fonts, page_top);
    if app.rich_editor.focused {
        let since = ui.elapsed().as_millis().saturating_sub(blink_start);
        ui.request_repaint_after(std::time::Duration::from_millis((500 - since % 500) as u64));
    }
}

impl App {
    /// 格式快捷键入口（快捷键层调用；门控在 command 内）。
    pub(crate) fn rich_toggle_format(&mut self, mark: aimio_markdown::document::FormatMark) {
        command::toggle_format_shortcut(self, mark);
    }

    /// 链接快捷键入口（编辑页顶部链接面板）。
    pub(crate) fn rich_open_link(&mut self) {
        command::open_link_shortcut(self);
    }

    /// 块转换快捷键入口（默认未绑定；录制后由快捷键层调用）。
    pub(crate) fn rich_convert_block(&mut self, target: aimio_markdown::document::BlockTarget) {
        command::convert_block_shortcut(self, target);
    }

    /// 块上下移动快捷键入口（默认 Alt+↑/↓；录制后由快捷键层或编辑页输入调用）。
    pub(crate) fn rich_move_block(&mut self, dir: aimio_markdown::document::BlockMove) {
        command::move_block_shortcut(self, dir);
    }

    /// 复制当前顶层块 Markdown 快捷键入口（Q-205-A；默认未绑定）。
    pub(crate) fn rich_copy_block_markdown(&mut self, ui: &mut Ui<'_>) {
        command::copy_block_markdown_shortcut(self, ui);
    }

    /// 删除当前顶层块快捷键入口（Q-205-A；默认未绑定）。
    pub(crate) fn rich_delete_block(&mut self) {
        command::delete_block_shortcut(self);
    }
}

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
mod inline_edit;
mod input;
mod input_source;
mod lang_bar;
mod links;
mod overlay;
mod popup_list;
mod selection_toolbar;
mod slash_menu;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use aimio_markdown::document::{BlockId, DocPos, PlacePath};
use aimio_markdown::query;
use cpui::{Sizing, Ui};

use crate::app::App;

pub(crate) use bridge::{poll_offscreen_unlock, poll_session};

/// 富编辑会话状态（平铺在 `App.rich_editor`）。
#[derive(Default)]
pub(crate) struct RichEditorState {
    pub(crate) editor: Option<aimio_markdown::document::RichEditor>,
    /// 最近一次与 `App.editor` 同步时的投影文本（不一致 = 外部修改，重新导入清历史）。
    pub(crate) synced_text: String,
    /// 长文档后台导入编辑会话：(发起时原文, 结果通道)；就绪前编辑页显示骨架不冻结 UI。
    pub(crate) pending: Option<(
        String,
        std::sync::mpsc::Receiver<Result<aimio_markdown::document::RichEditor, String>>,
    )>,
    /// 无障碍值缓存（审计 27·13）：随 `synced_text` 变化才重建，编辑页每帧只
    /// clone `Arc`（原子计数），不再每帧分配 + memcpy 最多 256KB 文本。
    pub(crate) aria_value: std::sync::Arc<str>,
    /// 基座排版/媒体缓存（与阅读页同一 `md_base::LayoutCache`）。
    pub(crate) cache: crate::md_base::LayoutCache,
    /// 最近一帧基座排版结果（生产用于悬停命中，测试用于几何断言）。
    pub(crate) laid: Option<crate::md_base::LaidDoc>,
    /// 最近一帧编辑画布原点（窗口坐标，悬停命中用）。
    pub(crate) last_origin: Option<(f32, f32)>,
    /// 最近一帧基座场景命中区（仅测试消费；编辑页点击对象据此定位）。
    #[cfg(test)]
    pub(crate) scene_hits: Vec<aimio_markdown::scene::HitRegion>,
    /// 交互态（M2a）：代码不折行 / frontmatter 展开 / 复制反馈时刻 / 悬停块 / 逐按钮悬停 /
    /// 横滚偏移 / 换文档归零标记。
    pub(crate) unwrapped: HashSet<BlockId>,
    pub(crate) frontmatter_open: HashSet<BlockId>,
    pub(crate) copied: HashMap<BlockId, Duration>,
    pub(crate) hover: Option<BlockId>,
    pub(crate) action_hover: Option<(BlockId, crate::md_base::ActionKind)>,
    pub(crate) scroll_x: HashMap<BlockId, i32>,
    pub(crate) col_x: f32,
    pub(crate) col_w: f32,
    pub(crate) view_h: f32,
    pub(crate) view_offset: f32,
    pub(crate) style_key: Option<(u8, u32, bool)>,
    pub(crate) focused: bool,
    pub(crate) dragging: Option<DocPos>,
    /// 按下时的指针位置：未实际移动（超过阈值）前不进入拖选，避免光标处标记显现导致
    /// 文本重排后把单击误判成拖选。
    pub(crate) drag_origin: Option<(f32, f32)>,
    pub(crate) preferred_x: Option<f32>,
    pub(crate) follow: bool,
    pub(crate) last_preedit: String,
    pub(crate) refocus: bool,
    /// 进入编辑页首帧要恢复的滚动偏移（回退值，排版视口先用它）；只消费一次。
    pub(crate) scroll_to: Option<f32>,
    /// 进入编辑页首帧要恢复的内容锚点（阅读页视口顶的块 + 块内偏移）；只消费一次。
    pub(crate) pending_anchor: Option<(BlockId, f32)>,
    /// 最近一帧视口顶锚点，锁回阅读页时沿用。
    pub(crate) anchor: Option<(BlockId, f32)>,
    pub(crate) remote_watch: HashMap<String, u32>,
    pub(crate) find: find::FindEdit,
    /// 链接面板（顶部条）；与 `Ctrl+K` 共用核心 `link_context`。
    pub(crate) link_edit: Option<links::LinkEdit>,
    /// 行内图片/引用图面板（顶部条）。
    pub(crate) image_edit: Option<inline_edit::ImageEdit>,
    /// 行内公式浮层。
    pub(crate) math_edit: Option<inline_edit::MathEdit>,
    /// 代码块语言顶部条（右键菜单入口）。
    pub(crate) lang_edit: Option<lang_bar::LangEdit>,
    /// callout 头部编辑顶部条（点击 callout 头/右键入口）。
    pub(crate) callout_edit: Option<callout_bar::CalloutEdit>,
    /// 选区浮动工具栏状态（Esc 收起/转换下拉）。
    pub(crate) toolbar: selection_toolbar::ToolbarState,
    /// 斜杠命令菜单状态。
    pub(crate) slash: Option<slash_menu::SlashMenu>,
    /// 右键菜单打开时缓存的剪贴板文本（仅菜单存活帧）。
    pub(crate) menu_clipboard: Option<String>,
    /// 右键菜单展开的转换/插入分组。
    pub(crate) menu_expand: Option<context_menu::MenuGroup>,
    /// 右键点中的只读/源码代码块（语言与复制项上下文）。
    pub(crate) menu_code: Option<BlockId>,
    /// 右键点中的行内对象锚点（编辑公式/图片项上下文）。
    pub(crate) menu_object: Option<DocPos>,
    /// 右键菜单打开时的表格单元格上下文（行列/对齐菜单项）。
    pub(crate) menu_table: Option<aimio_markdown::document::TableContext>,
    /// 右键菜单打开时的 callout 顶层块上下文。
    pub(crate) menu_callout: Option<BlockId>,
    /// 顶层块手柄与块菜单（Phase-20 M3）。
    pub(crate) block_handle: block_handle::BlockHandleState,
}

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
        // 编辑页与阅读页同口径：本地/data 图片后台解码回填。
        self.cache.set_deferred_local_images(true);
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
        self.image_edit = None;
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
        self.action_hover = None;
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

    /// 离开编辑页可见态：清焦点与 pending marks。
    pub(crate) fn blur(&mut self) {
        self.focused = false;
        self.clear_pending();
        self.dragging = None;
        self.drag_origin = None;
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
    find::sync_state(&mut app.rich_editor);
    links::render_bar(app, ui);
    lang_bar::render_bar(app, ui);
    callout_bar::render_bar(app, ui);
    inline_edit::render_image_bar(app, ui);
    let style = app.reading_style(ui.theme().is_dark());
    let geo = crate::workspace::reading_geometry::geometry(
        ui.available_width(),
        app.config.body_width,
        true,
        &style.typo,
    );
    let style_key = (
        app.config.reading_font_size,
        app.config.reading_line_height.to_bits(),
        ui.theme().is_dark(),
    );
    if app.rich_editor.style_key != Some(style_key) {
        app.rich_editor.cache = Default::default();
        app.rich_editor.style_key = Some(style_key);
    }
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
    let mut ui_state = blocks::ui_state(&app.rich_editor, now);
    let view_h = if app.rich_editor.view_h > 1.0 {
        app.rich_editor.view_h
    } else {
        ui.window_size().1
    };
    let view_offset = app
        .rich_editor
        .scroll_to
        .unwrap_or(app.rich_editor.view_offset);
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
        let cache = &mut app.rich_editor.cache;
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
    for (url, px) in wanted {
        app.rich_editor
            .remote_watch
            .entry(url)
            .and_modify(|current| *current = (*current).max(px))
            .or_insert(px);
    }
    let watch: Vec<(String, u32)> = app
        .rich_editor
        .remote_watch
        .iter()
        .map(|(url, px)| (url.clone(), *px))
        .collect();
    let mut remote = std::mem::take(&mut app.remote_images);
    remote.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    for (url, px) in watch {
        match crate::md_base::remote::poll(ui, &url, px, style.still, &mut remote) {
            crate::md_base::remote::RemoteState::Ready(content) => {
                if app
                    .rich_editor
                    .cache
                    .set_remote_image(url.clone(), std::rc::Rc::new(content))
                {
                    ui.request_repaint();
                }
                app.rich_editor.remote_watch.remove(&url);
            }
            crate::md_base::remote::RemoteState::Failed => {
                app.rich_editor.remote_watch.remove(&url);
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
    let caret_visible = elapsed % 1000 < 500;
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
    let engine = crate::md_base::CpuiText(&fonts);
    let find_highlights = find::highlight_rects(&laid, &engine, &app.rich_editor.find, viewport);
    let mut gifs = std::mem::take(&mut app.gifs);

    let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
        ui.column().w_fill().items_center().children(|ui| {
            ui.column()
                .w(geo.column)
                .pt(page_top)
                .pb(page.bottom)
                .children(|ui| {
                    let canvas = ui
                        .canvas(Sizing::FILL, total_h)
                        .ime()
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
                            if focused && let Some(selection) = selection.as_ref() {
                                overlay::paint_caret(
                                    p,
                                    &laid,
                                    &engine,
                                    selection,
                                    preedit_underline.as_ref(),
                                    &style,
                                    caret_visible,
                                    ink,
                                );
                            }
                        });
                    crate::md_base::paint_media(
                        ui,
                        &fonts,
                        &scene,
                        crate::md_base::PaintConfig {
                            width: geo.column,
                            height: total_h,
                            offset: (0.0, page_top),
                            still: style.still,
                            passive: false,
                            gifs: Some(&mut gifs),
                        },
                    );
                    canvas
                })
        })
    });
    app.gifs = gifs;
    let restore = app.rich_editor.scroll_to.take();
    let restore_anchor = app.rich_editor.pending_anchor.take();
    let offset = if restore.is_some() || restore_anchor.is_some() {
        let mut target = restore_anchor
            .and_then(|(block, within)| {
                query::scroll_offset_for(&laid, block, within).map(|y| y + page_top)
            })
            .unwrap_or(restore.unwrap_or(0.0))
            .max(0.0);
        if let Some(metrics) = ui.scroll_metrics(&scroll_resp) {
            target = target.min(metrics.max_offset());
        }
        ui.set_scroll_offset(&scroll_resp, target);
        target
    } else {
        ui.scroll_offset(&scroll_resp)
    };
    app.rich_editor.anchor = query::scroll_anchor(&laid, offset - page_top);
    let view_h = ui
        .scroll_metrics(&scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_offset = offset;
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
        // 程序回焦画布会让 cpui 把整块画布滚入视口（视作超大目标对齐顶部）；用 scroll_to
        // 在下一趟排版恢复当前滚动位置，避免菜单/工具栏命令把文档拉回文首。
        app.rich_editor.scroll_to = Some(offset);
        ui.focus(&canvas);
        app.rich_editor.focused = true;
        app.rich_editor.refocus = false;
    }
    let scroll_rect = scroll_resp.rect();
    blocks::render_hits(app, ui, &canvas, &scene, scroll_rect);
    let drag_poll = block_handle::render(app, ui, &canvas, &laid, scroll_rect, &scroll_resp);
    if !drag_poll.inhibit_context {
        context_menu::render(app, ui, &canvas, &laid, &scene);
    }
    find::render_row(app, ui);
    selection_toolbar::render(app, ui, &canvas, &laid, &engine, scroll_rect);
    slash_menu::render(app, ui, &canvas, &laid, &engine, scroll_rect);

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
        ui.request_repaint_after(std::time::Duration::from_millis(
            (500 - elapsed % 500) as u64,
        ));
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
}

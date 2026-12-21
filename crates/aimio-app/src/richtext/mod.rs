//! 所见即所得编辑页（解锁态，Phase-12 M4d）：
//! 显示层统一走基座 `typeset`/`scene`/`query` + `md_base::paint`（与阅读页一比一渲染，
//! 图片/网络图片/徽标/代码块/表格/callout/列表/公式/图表全部同一套外观）；
//! 本组只保留编辑能力覆盖层（基础文本类输入/选区/光标/IME/剪贴板/撤销/格式命令）。
//!
//! 第一轮编辑范围：段落/标题/列表项/引用正文（基础文本）与公式/图表源码框（保留现有
//! 「源码 + 渲染同显」态）；代码块/表格/callout/图片/HTML/frontmatter 等属性块只读显示，
//! 其编辑方式后期重新设计。

mod bridge;
mod clipboard;
mod command;
mod input;
mod input_source;
mod overlay;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use aimio_markdown::query;
use aimio_richtext::{DocPos, PlacePath};
use cpui::{Sizing, Ui};

use crate::app::App;

pub(crate) use bridge::poll_offscreen_unlock;

/// 富编辑会话状态（平铺在 `App.rich_editor`）。
#[derive(Default)]
pub(crate) struct RichEditorState {
    pub(crate) editor: Option<aimio_richtext::RichEditor>,
    /// 最近一次与 `App.editor` 同步时的投影文本（不一致 = 外部修改，重新导入清历史）。
    pub(crate) synced_text: String,
    /// 无障碍值缓存（审计 27·13）：随 `synced_text` 变化才重建，编辑页每帧只
    /// clone `Arc`（原子计数），不再每帧分配 + memcpy 最多 256KB 文本。
    pub(crate) aria_value: std::sync::Arc<str>,
    /// 基座排版/媒体缓存（与阅读页同一 `md_base::LayoutCache`）。
    pub(crate) cache: crate::md_base::LayoutCache,
    /// 最近一帧基座排版结果（仅测试消费；生产路径每帧用局部 `laid`）。
    #[cfg(test)]
    pub(crate) laid: Option<crate::md_base::LaidDoc>,
    pub(crate) col_x: f32,
    pub(crate) col_w: f32,
    pub(crate) view_h: f32,
    pub(crate) view_offset: f32,
    pub(crate) style_key: Option<(u8, u32, bool)>,
    pub(crate) focused: bool,
    pub(crate) dragging: Option<DocPos>,
    pub(crate) preferred_x: Option<f32>,
    pub(crate) follow: bool,
    pub(crate) last_preedit: String,
    pub(crate) refocus: bool,
    pub(crate) scroll_reset: bool,
    pub(crate) remote_watch: HashMap<String, u32>,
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
        self.scroll_reset = true;
    }

    /// 重新导入/切换文档后清掉输入态（光标闪烁/拖选/预编辑/滚动跟随）。
    pub(crate) fn focus_reset(&mut self) {
        self.focused = false;
        self.dragging = None;
        self.preferred_x = None;
        self.follow = false;
        self.last_preedit.clear();
        self.refocus = false;
        self.remote_watch.clear();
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

    /// 离开编辑页可见态：清焦点与 pending marks。
    pub(crate) fn blur(&mut self) {
        self.focused = false;
        self.clear_pending();
        self.dragging = None;
    }
}

/// 解锁编辑页渲染入口：基座排版/场景/媒体绘制 + 编辑覆盖层。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if let Err(error) = app.ensure_rich_session() {
        app.page_locked = true;
        app.message = Some(aimio_i18n::t!("richtext-parse-failed", error = error).to_string());
        return;
    }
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
    let view_h = if app.rich_editor.view_h > 1.0 {
        app.rich_editor.view_h
    } else {
        ui.window_size().1
    };
    let viewport = (
        app.rich_editor.view_offset - page_top,
        app.rich_editor.view_offset - page_top + view_h,
    );

    let (laid, wanted) = {
        let editor = app.rich_editor.editor.as_ref().expect("rich session");
        let cache = &mut app.rich_editor.cache;
        cache.set_base_path(Some(base.clone()));
        cache.set_scale_factor(ui.scale_factor());
        let laid = cache.layout_windowed_with_ui(
            &editor.doc,
            &style,
            &fonts,
            geo.column,
            crate::md_base::DisplayOptions {
                editing: true,
                ..Default::default()
            },
            viewport,
            &crate::md_base::UiState::default(),
        );
        let wanted = cache.remote_wanted();
        (laid, wanted)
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
        match crate::preview::md_image::remote::poll(ui, &url, px, style.still, &mut remote) {
            crate::preview::md_image::remote::RemoteState::Ready(content) => {
                if app
                    .rich_editor
                    .cache
                    .set_remote_image(url.clone(), std::rc::Rc::new(content))
                {
                    ui.request_repaint();
                }
                app.rich_editor.remote_watch.remove(&url);
            }
            crate::preview::md_image::remote::RemoteState::Failed => {
                app.rich_editor.remote_watch.remove(&url);
            }
            crate::preview::md_image::remote::RemoteState::Pending => {}
        }
    }
    app.remote_images = remote;

    // 初始/失效光标规范化到首个可编辑位置（不破坏已有选区）。
    if let Some(editor) = app.rich_editor.editor.as_mut()
        && editor.selection.is_empty()
    {
        let normalized = query::caret::normalize_caret(&laid, &editor.doc, &editor.selection.caret);
        if normalized != editor.selection.caret {
            editor.select_caret(normalized);
        }
    }

    let outline_tops = match app.rich_editor.editor.as_ref() {
        Some(editor) => query::outline_tops(&laid, &editor.doc),
        None => Vec::new(),
    };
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

    let selection = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| editor.selection.clone());
    let focused = app.rich_editor.focused;
    let selection_color = ui.theme().selection;
    let ink = ui.theme().foreground;
    let elapsed = ui.elapsed().as_millis();
    let caret_visible = elapsed % 1000 < 500;
    let label = aimio_i18n::t!("richtext-editor-label");
    // 无障碍值走缓存（审计 27·13）：每帧只 clone Arc（原子计数），不再每帧
    // 分配 + memcpy 最多 256KB 文本；缓存随 synced_text 变化重建。
    let aria_value = std::sync::Arc::clone(&app.rich_editor.aria_value);
    let shadow = crate::preview::document_theme::to_cpui(
        aimio_markdown::render::colors::colors(style.colors.is_dark).image_shadow,
    );
    let total_h = if laid.blocks.is_empty() {
        (style.typo.body.line_height * 3.0).max(100.0)
    } else {
        laid.total_height.max(1.0)
    };
    let scene = crate::md_base::scene(&laid, viewport, &crate::md_base::UiState::default());
    let engine = crate::md_base::CpuiText(&fonts);
    let mut gifs = std::mem::take(&mut app.gifs);
    let z = style.typo.body.size / 16.0;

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
                                    &fonts,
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
                            z,
                            shadow,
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
    if app.rich_editor.scroll_reset {
        app.rich_editor.scroll_reset = false;
        ui.set_scroll_offset(&scroll_resp, 0.0);
    }
    let offset = ui.scroll_offset(&scroll_resp);
    let view_h = ui
        .scroll_metrics(&scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_offset = offset;
    app.rich_editor.view_h = view_h.max(1.0);
    #[cfg(test)]
    {
        app.rich_editor.laid = Some(laid.clone());
    }

    input::handle_input(app, ui, &canvas, &scroll_resp, &laid, &fonts);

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
    if app.rich_editor.focused {
        ui.request_repaint_after(std::time::Duration::from_millis(
            (500 - elapsed % 500) as u64,
        ));
    }
}

impl App {
    /// 格式快捷键入口（快捷键层调用；门控在 command 内）。
    pub(crate) fn rich_toggle_format(&mut self, mark: aimio_richtext::FormatMark) {
        command::toggle_format_shortcut(self, mark);
    }

    /// 链接快捷键入口（属性块编辑后期重设计；当前提示暂不支持）。
    pub(crate) fn rich_open_link(&mut self) {
        command::open_link_shortcut(self);
    }

    /// 块转换快捷键入口（默认未绑定；录制后由快捷键层调用）。
    pub(crate) fn rich_convert_block(&mut self, target: aimio_richtext::BlockTarget) {
        command::convert_block_shortcut(self, target);
    }

    /// 编辑页查找/替换（第一轮基础文本编辑暂不包含，提示后期实现）。
    pub(crate) fn rich_toggle_find(&mut self) {
        command::unsupported_shortcut(self);
    }

    pub(crate) fn rich_toggle_replace(&mut self) {
        command::unsupported_shortcut(self);
    }
}

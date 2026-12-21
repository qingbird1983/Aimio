//! Phase-10 所见即所得编辑页（解锁态）：富文档模型 + 编辑显示态排版基座（Phase-12 M4b）。
//!
//! 锁住阅读页继续走阅读路径；本组只在 `Layout::Preview && !page_locked` 时渲染。
//! 模型/事务/撤销/投影补丁在 `aimio-richtext`；展示拓扑、叶布局/几何/绘制项与场景由核心
//! `aimio_markdown::edit` 产出；这里只保留交互覆盖层（输入/命中/选区/IME/剪贴板/菜单/面板）。

mod bridge;
mod callout_panel;
mod chrome;
mod chrome_ui;
mod clipboard;
mod command;
mod find;
mod geometry;
mod inline_panels;
mod input;
mod input_source;
mod link_panel;
mod media;
mod menu;
mod menu_groups;
mod navigate;
mod overlay;
mod popup;
mod preview;
mod slash;
mod table_scroll;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_align;
#[cfg(test)]
mod tests_baseline;
#[cfg(test)]
mod tests_m4c;
#[cfg(test)]
mod tests_phase11;
#[cfg(test)]
mod tests_phase11_find;
#[cfg(test)]
mod tests_phase11_ui;
#[cfg(test)]
mod tests_phase11_w3;
#[cfg(test)]
mod tests_phase11_w3_table;
#[cfg(test)]
mod tests_phase11_w4;
#[cfg(test)]
mod tests_phase11_w4_blocks;
#[cfg(test)]
mod tests_phase11_w5;
#[cfg(test)]
mod tests_regression;
#[cfg(test)]
mod tests_w3;
#[cfg(test)]
mod tests_w4;
#[cfg(test)]
mod tests_w5;
mod toolbar;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use aimio_markdown::edit::scene::{BlockOverlays, SearchMark};
use aimio_markdown::edit::{self, DisplayBlock, DisplayKind, MarkVisibility};
use cpui::{Sizing, Ui};

use crate::app::App;

/// 核心编辑模块薄别名（兼容既有 `super::display::…` / `super::layout::…` 等路径）。
#[allow(unused_imports)]
pub(crate) use aimio_markdown::edit::{
    boxes, display, estimate as layout_estimate, image, inline as layout_inline, layout,
};
pub(crate) use bridge::poll_offscreen_unlock;
pub(crate) use media::IMAGE_PAINT_TAG_PREFIX;

/// 富编辑会话状态（平铺在 `App.rich_editor`）。
/// 展示拓扑/布局缓存/表格与 callout 几何经 `Deref` 由核心 `EditLayout` 承载。
#[derive(Default)]
pub(crate) struct RichEditorState {
    pub(crate) editor: Option<aimio_richtext::RichEditor>,
    /// 最近一次与 `App.editor` 同步时的投影文本（不一致 = 外部修改，重新导入清历史）。
    pub(crate) synced_text: String,
    /// 核心编辑布局状态（blocks/cache/ys/tables/callouts/quote_bars/images）。
    pub(crate) layout: aimio_markdown::edit::EditLayout,
    pub(crate) col_x: f32,
    pub(crate) col_w: f32,
    pub(crate) view_h: f32,
    pub(crate) view_offset: f32,
    pub(crate) style_key: Option<(u8, u32, bool)>,
    /// 编辑页显示 Markdown 标记（每帧从 `App.config.show_markup` 同步；仅影响编辑视图）。
    pub(crate) show_markup: bool,
    pub(crate) focused: bool,
    pub(crate) dragging: Option<aimio_richtext::DocPos>,
    pub(crate) preferred_x: Option<f32>,
    pub(crate) follow: bool,
    pub(crate) last_preedit: String,
    pub(crate) link_edit: Option<command::LinkEdit>,
    /// 编辑页查找/替换状态（与源码编辑器 `App.find` 独立）。
    pub(crate) find: find::FindEdit,
    /// 每张宽表横向滚动偏移（按表格块自身 id；布局时 clamp）。
    pub(crate) table_hscroll: HashMap<u64, f32>,
    /// 正在拖动的表格滚动条所属表 id。
    pub(crate) table_drag: Option<u64>,
    /// 选区浮动工具栏状态（Esc 隐藏/下拉展开）。
    pub(crate) toolbar: toolbar::ToolbarState,
    /// 斜杠命令菜单状态（仅顶层 Paragraph/Heading 光标处触发）。
    pub(crate) slash: Option<slash::SlashMenu>,
    /// 右键菜单内展开的分组（关闭菜单/失焦/切文档清空）。
    pub(crate) menu_expand: Option<menu::MenuGroup>,
    pub(crate) refocus: bool,
    /// 右键菜单打开时缓存的剪贴板文本（只在菜单将打开那帧读取一次系统剪贴板）。
    pub(crate) menu_clipboard: Option<String>,
    /// 代码块刚复制：`(块自身 id, 提示失效时间 ms，基于 ui.elapsed)`。
    pub(crate) copied_code: Option<(u64, u64)>,
    /// 展开为源码框编辑的 frontmatter 块 id（仅 UI 态，rebuild 后保持）。
    pub(crate) expanded_frontmatter: HashSet<aimio_richtext::BlockId>,
    /// 复杂块预览缓存（公式/Mermaid；布局与绘制共用）。
    pub(crate) preview: std::cell::RefCell<preview::PreviewCaches>,
    /// 本帧位图叠加层绘制计划（`App::paint` 按下标取位图）。
    pub(crate) image_paints: Vec<Option<cpui::Bitmap>>,
    /// 代码块语言输入面板（右键菜单入口）。
    pub(crate) lang_edit: Option<command::LangEdit>,
    /// 行内图片 / 引用图编辑面板与行内公式浮层。
    pub(crate) image_edit: Option<inline_panels::ImageEdit>,
    pub(crate) math_edit: Option<inline_panels::MathEdit>,
    /// callout 头编辑条状态（点击卡片头/右键进入）。
    pub(crate) callout_edit: Option<callout_panel::CalloutEdit>,
}

impl std::ops::Deref for RichEditorState {
    type Target = aimio_markdown::edit::EditLayout;

    fn deref(&self) -> &Self::Target {
        &self.layout
    }
}

impl std::ops::DerefMut for RichEditorState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.layout
    }
}

impl RichEditorState {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// 重新导入/切换文档后清掉输入态（光标闪烁/拖选/预编辑/滚动跟随）。
    pub(crate) fn focus_reset(&mut self) {
        self.focused = false;
        self.dragging = None;
        self.preferred_x = None;
        self.follow = false;
        self.last_preedit.clear();
        self.link_edit = None;
        self.find = Default::default();
        self.table_hscroll.clear();
        self.table_drag = None;
        self.toolbar = Default::default();
        self.slash = None;
        self.menu_expand = None;
        self.refocus = false;
        self.menu_clipboard = None;
        self.lang_edit = None;
        self.image_edit = None;
        self.math_edit = None;
        self.callout_edit = None;
        self.copied_code = None;
        self.expanded_frontmatter.clear();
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
        self.slash = None;
        self.toolbar.dismissed = false;
        self.table_drag = None;
        self.image_edit = None;
        self.math_edit = None;
        self.callout_edit = None;
    }

    /// 文档模型变化后重建展示项，并只保留仍存在的布局缓存（未改块缓存命中）。
    pub(crate) fn rebuild(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            self.layout.replace_blocks(Vec::new());
            return;
        };
        let blocks = edit::collect_display(
            &editor.doc,
            &self.expanded_frontmatter,
            crate::md_base::localizer(),
        );
        self.layout.replace_blocks(blocks);
    }
}

/// 解锁编辑页渲染入口：确保模型会话 → 核心布局/媒体 → 场景绘制 + 交互覆盖层。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if let Err(error) = app.ensure_rich_session() {
        app.page_locked = true;
        app.message = Some(aimio_i18n::t!("richtext-parse-failed", error = error).to_string());
        return;
    }
    find::sync_state(&mut app.rich_editor);
    app.rich_editor.show_markup = app.config.show_markup;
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
        app.rich_editor.layout.clear_cache();
        app.rich_editor.style_key = Some(style_key);
    }
    app.rich_editor.col_x = geo.side_space();
    app.rich_editor.col_w = geo.column;
    let fonts = ui.font_system().clone();
    let base = app.image_base.clone();
    let max_px = (geo.column.max(1.0) * ui.scale_factor())
        .ceil()
        .clamp(1.0, f32::from(u16::MAX)) as u32;
    let viewport = (
        app.rich_editor.view_offset,
        app.rich_editor.view_h.max(ui.window_size().1),
    );
    let now_ms = ui.elapsed().as_millis() as u64;
    media::ensure_layout(
        &mut app.rich_editor,
        &fonts,
        &style,
        geo.column,
        &base,
        ui.scale_factor(),
        viewport,
        now_ms,
    );
    {
        let mut image_cache = std::mem::take(&mut app.image_cache);
        let images_changed = media::prepare_images(
            &mut app.rich_editor,
            &mut image_cache,
            &base,
            max_px,
            ui.waker(),
            viewport.0,
            viewport.1,
        );
        app.image_cache = image_cache;
        if images_changed {
            // 图片真实尺寸/加载态变化会改变块高与后续块位置：本帧按新视觉重跑布局。
            media::ensure_layout(
                &mut app.rich_editor,
                &fonts,
                &style,
                geo.column,
                &base,
                ui.scale_factor(),
                viewport,
                now_ms,
            );
        }
    }
    // 链接/代码语言/行内图片/callout 输入条（打开时占据正文上方一行）。
    command::render_link_panel(app, ui);
    command::render_lang_panel(app, ui);
    inline_panels::render_image_panel(app, ui);
    callout_panel::render_panel(app, ui);
    let headings: Vec<usize> = app
        .rich_editor
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block.kind, DisplayKind::Heading(_)))
        .map(|(index, _)| index)
        .collect();
    let jump_heading = if headings.is_empty() {
        None
    } else {
        app.outline_target.take()
    };
    if let Some(target) = jump_heading
        && let Some(&index) = headings.get(target)
        && let Some(block) = app.rich_editor.blocks.get(index)
    {
        let pos = aimio_richtext::DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: 0,
        };
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.select_caret(pos);
        }
        app.rich_editor.follow = true;
        app.outline_active = Some(target);
        app.outline_reveal = true;
        ui.request_repaint();
    }
    let content_h = app
        .rich_editor
        .content_h
        .max(app.rich_editor.view_h.max(100.0));
    let elapsed = ui.elapsed().as_millis();
    let caret_visible = elapsed % 1000 < 500;
    let selection = ui.theme().selection;
    let ink = ui.theme().foreground;
    let label = aimio_i18n::t!("richtext-editor-label");
    let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
        let state = &mut app.rich_editor;
        let value = if state.editor.is_some() {
            let text = state.synced_text.as_str();
            if text.len() <= 256 * 1024 {
                text
            } else {
                let mut end = 64 * 1024;
                while end > 0 && !text.is_char_boundary(end) {
                    end -= 1;
                }
                &text[..end]
            }
        } else {
            ""
        };
        let scene = {
            let render_style = crate::md_base::render_style(&style);
            let media = media::EditMedia {
                fonts: &fonts,
                style: &style,
                preview: &state.preview,
            };
            let engine = crate::md_base::CpuiText(&fonts);
            let env = edit::EditEnv {
                style: &render_style,
                engine: &engine,
                media: &media,
                localizer: crate::md_base::localizer(),
                col_x: state.col_x,
                width: state.col_w,
                scale_factor: ui.scale_factor(),
                base_path: Some(&base),
                mark_visibility: if state.show_markup {
                    MarkVisibility::Shown
                } else {
                    MarkVisibility::Hidden
                },
            };
            let highlight_current =
                crate::md_base::core_color(crate::editor::find_replace::HIGHLIGHT_CURRENT);
            let selection_color = crate::md_base::core_color(selection);
            let overlays = |index: usize, block: &DisplayBlock| -> BlockOverlays {
                let selection_range = state.editor.as_ref().and_then(|editor| {
                    edit::geometry::block_selection(
                        &state.layout.blocks,
                        &editor.doc,
                        &editor.selection,
                        index,
                    )
                });
                let marks = state
                    .find
                    .marks_for(block.id, &block.path)
                    .iter()
                    .map(|mark| SearchMark {
                        range: mark.range.clone(),
                        color: if mark.index == state.find.current {
                            highlight_current
                        } else {
                            highlight_current.alpha(0.22)
                        },
                    })
                    .collect();
                BlockOverlays {
                    selection: selection_range,
                    marks,
                }
            };
            edit::scene::build(
                &state.layout,
                &env,
                (state.view_offset, state.view_offset + state.view_h.max(1.0)),
                selection_color,
                &overlays,
            )
        };
        let canvas = ui
            .canvas(Sizing::FILL, content_h)
            .ime()
            .aria_role(cpui::accesskit::Role::MultilineTextInput)
            .aria_label(label)
            .aria_value(value)
            .paint(|p| {
                crate::md_base::paint_ops(p, &fonts, &scene);
                overlay::paint_caret(p, state, &style, &fonts, ink, caret_visible);
            });
        media::overlay(ui, state, &scene);
        canvas
    });
    let offset = ui.scroll_offset(&scroll_resp);
    let previous_view_offset = app.rich_editor.view_offset;
    let view_h = ui
        .scroll_metrics(&scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_offset = offset;
    app.rich_editor.view_h = view_h.max(1.0);
    slash::validate(&mut app.rich_editor);
    toolbar::sync(&mut app.rich_editor);
    if app.outline_open && !headings.is_empty() && jump_heading.is_none() {
        let caret_index = app.rich_editor.editor.as_ref().and_then(|editor| {
            geometry::find_display_block(&app.rich_editor, &editor.selection.caret)
        });
        let active = match caret_index {
            Some(caret) => headings.iter().rposition(|&index| index <= caret),
            None => headings.iter().rposition(|&index| {
                app.rich_editor.ys.get(index).copied().unwrap_or(f32::MAX) <= offset + 48.0
            }),
        };
        if active != app.outline_active {
            app.outline_active = active;
            app.outline_reveal = true;
        }
    }
    // 自绘 chrome 透明可访问按钮先于公式浮层遮罩渲染：遮罩仍盖住 chrome 按钮。
    chrome_ui::render(app, ui, &canvas);
    // 公式浮层在输入处理前渲染：当帧由 Enter/菜单打开的浮层下一帧出现，避免同帧 Enter 被输入框当作提交。
    inline_panels::render_math_panel(app, ui, &canvas);
    input::handle_input(
        app,
        ui,
        &canvas,
        &scroll_resp,
        &style,
        &fonts,
        previous_view_offset,
    );
    if app.rich_editor.refocus {
        ui.focus(&canvas);
        app.rich_editor.refocus = false;
        app.rich_editor.focused = true;
    }
    menu::context_menu(app, ui, &canvas);
    let now_ms = ui.elapsed().as_millis() as u64;
    if let Some((_, until)) = app.rich_editor.copied_code {
        if now_ms >= until {
            app.rich_editor.copied_code = None;
        } else {
            ui.request_repaint_after(Duration::from_millis((until - now_ms).max(16)));
        }
    }
    find::render_row(app, ui);
    toolbar::render(app, ui, &canvas);
    slash::render(app, ui, &canvas);
    if app.rich_editor.focused {
        ui.request_repaint_after(Duration::from_millis((500 - elapsed % 500) as u64));
    }
    input::scroll_caret_into_view(app, ui, &scroll_resp, &fonts);
    find::scroll_to_match(app, ui, &scroll_resp, &fonts);
}

impl App {
    /// 格式快捷键入口（快捷键层调用；门控在 command 内）。
    pub(crate) fn rich_toggle_format(&mut self, mark: aimio_richtext::FormatMark) {
        command::toggle_format_shortcut(self, mark);
    }

    /// 链接快捷键入口。
    pub(crate) fn rich_open_link(&mut self) {
        command::open_link_shortcut(self);
    }

    /// 块转换快捷键入口（默认未绑定；录制后由快捷键层调用）。
    pub(crate) fn rich_convert_block(&mut self, target: aimio_richtext::BlockTarget) {
        command::convert_block_shortcut(self, target);
    }
}

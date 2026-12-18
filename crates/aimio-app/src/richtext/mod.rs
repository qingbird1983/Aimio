//! Phase-10 所见即所得编辑页（解锁态）：富文档模型 + 自绘基础块编辑层。
//!
//! 锁住阅读页继续走现有预览（`workspace::panes::reading`）；本组只在
//! `Layout::Preview && !page_locked` 时渲染。模型/事务/撤销/投影补丁在
//! `aimio-richtext`；这里负责展示项、布局缓存、自绘、命中/选区/输入/IME/剪贴板。
//! 块范围（W2）：段落/标题/列表/引用/callout/代码/分隔线可编辑显示；其余复杂块
//! 以只读源码文本显示（源码框与预览见 W4）。W2 不实现任务框点击与结构快捷键（W3）。

mod bridge;
mod display;
mod geometry;
mod input;
mod layout;
mod navigate;
mod paint;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use cpui::{Sizing, Ui};

use crate::app::App;

/// 富编辑会话状态（平铺在 `App.rich_editor`）。
#[derive(Default)]
pub(crate) struct RichEditorState {
    pub(crate) editor: Option<aimio_richtext::RichEditor>,
    /// 最近一次与 `App.editor` 同步时的投影文本（不一致 = 外部修改，重新导入清历史）。
    pub(crate) synced_text: String,
    pub(crate) blocks: Vec<display::DisplayBlock>,
    pub(crate) cache: HashMap<u64, layout::CachedLayout>,
    pub(crate) ys: Vec<f32>,
    pub(crate) content_h: f32,
    pub(crate) col_x: f32,
    pub(crate) col_w: f32,
    pub(crate) view_h: f32,
    pub(crate) view_offset: f32,
    pub(crate) style_key: Option<(u8, u32, bool)>,
    pub(crate) focused: bool,
    pub(crate) dragging: Option<aimio_richtext::DocPos>,
    pub(crate) preferred_x: Option<f32>,
    pub(crate) follow: bool,
    pub(crate) last_preedit: String,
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
    }

    /// 文档模型变化后重建展示项，并只保留仍存在的布局缓存（未改块缓存命中）。
    pub(crate) fn rebuild(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            self.blocks.clear();
            self.cache.clear();
            self.ys.clear();
            self.content_h = 0.0;
            return;
        };
        self.blocks = display::collect_display(&editor.doc);
        let keys: HashSet<u64> = self.blocks.iter().map(|block| block.key).collect();
        self.cache.retain(|key, _| keys.contains(key));
    }
}

/// 解锁编辑页渲染入口：确保模型会话 → 布局缓存 → 滚动容器 + 自绘 canvas → 输入。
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
        app.rich_editor.cache.clear();
        app.rich_editor.style_key = Some(style_key);
    }
    app.rich_editor.col_x = geo.side_space();
    app.rich_editor.col_w = geo.column;
    let fonts = ui.font_system().clone();
    layout::ensure_layout(&mut app.rich_editor, &fonts, &style, geo.column);
    let content_h = app
        .rich_editor
        .content_h
        .max(app.rich_editor.view_h.max(100.0));
    let elapsed = ui.elapsed().as_millis();
    let caret_visible = elapsed % 1000 < 500;
    let selection = ui.theme().selection;
    let ink = ui.theme().foreground;
    let background = ui.theme().background;
    let label = aimio_i18n::t!("richtext-editor-label");
    let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
        let state = &app.rich_editor;
        let value = state
            .editor
            .as_ref()
            .map(aimio_richtext::RichEditor::export)
            .unwrap_or("");
        ui.canvas(Sizing::FILL, content_h)
            .ime()
            .aria_role(cpui::accesskit::Role::MultilineTextInput)
            .aria_label(label)
            .aria_value(value)
            .paint(|p| paint::paint(p, state, &style, selection, ink, background, caret_visible))
    });
    let offset = ui.scroll_offset(&scroll_resp);
    let view_h = ui
        .scroll_metrics(&scroll_resp)
        .map(|metrics| metrics.viewport)
        .unwrap_or_else(|| ui.window_size().1);
    app.rich_editor.view_offset = offset;
    app.rich_editor.view_h = view_h.max(1.0);
    input::handle_input(app, ui, &canvas, &style, &fonts);
    if app.rich_editor.focused {
        ui.request_repaint_after(Duration::from_millis((500 - elapsed % 500) as u64));
    }
    input::scroll_caret_into_view(app, ui, &scroll_resp, &fonts);
}

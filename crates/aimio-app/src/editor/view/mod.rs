//! 自研源码编辑器视图（Phase-9）：外层 `ui.scroll` 滚动容器 + 自绘 `canvas`（滚动条贴 pane 边，
//! 只绘可见视觉行）。输入处理在 [`input`]，绘制在 [`paint`]；页边与折行几何在 [`layout`]。
//!
//! canvas 坐标：原点 = 内容顶部（窗口 y = 滚动容器顶 − 滚动偏移）；`ViewMetrics` 为一帧
//! 排版/绘制/输入共用的只读几何。

mod input;
mod paint;

use std::time::Duration;

use aimio_i18n::t;
use cpui::{Font, IconName, Response, Sizing, Ui};

use crate::app::App;
use crate::editor::layout::{self, PAD_X};

/// 行号数字与文本列之间的间距（px）。
pub(crate) const GUTTER_GAP: f32 = 12.0;

/// 一帧视图几何与光标闪烁态（绘制与输入共用）。
#[derive(Clone, Copy)]
pub(crate) struct ViewMetrics {
    pub(crate) face: Font,
    pub(crate) cell: f32,
    pub(crate) line_h: f32,
    pub(crate) gutter_w: f32,
    pub(crate) text_left: f32,
    pub(crate) offset: f32,
    pub(crate) view_h: f32,
    pub(crate) caret_visible: bool,
}

fn decimal_digits(n: usize) -> usize {
    let mut digits = 1;
    let mut rest = n / 10;
    while rest > 0 {
        digits += 1;
        rest /= 10;
    }
    digits
}

/// 行号栏宽度 = 总行数位数 × 等宽单元 + 与文本列的间距（数值断言由单测锁定）。
pub(crate) fn gutter_width(digits: usize, cell: f32) -> f32 {
    digits as f32 * cell + GUTTER_GAP
}

/// 编辑器列：自研源码编辑器占满剩余高度，查找条（打开时）在底部保持原边距。
pub(crate) fn render_editor_pane(app: &mut App, ui: &mut Ui<'_>) {
    crate::editor::find_replace::sync_matches(&mut app.find, &app.editor);
    ui.column().w_fill().h_fill().children(|ui| {
        render_source_editor(app, ui);
        if app.find.open {
            ui.column().w_fill().px(24.).pb(12.).children(|ui| {
                crate::editor::find_replace::render_bar(app, ui);
            });
        }
    });
}

fn render_source_editor(app: &mut App, ui: &mut Ui<'_>) {
    let theme = ui.theme();
    let is_dark = theme.is_dark();
    let font_size = theme.font_size;
    let face = Font::mono(font_size);
    let metrics = ui.font_system().metrics(face);
    let cell = metrics.on_pixel_grid(ui.scale_factor()).cell.max(1.0);
    let glyph_line = (metrics.ascent + metrics.descent).ceil();
    let line_h = (font_size * 1.5).max(glyph_line).round();

    app.source_editor.readonly = app.running;
    let prev = app.editor_response;
    let scroll_offset = prev.map(|resp| ui.scroll_offset(&resp)).unwrap_or(0.0);
    // 滚动容器 response 的 rect 不可靠（scroll 节点不注册 rect）；视口高取滚动状态。
    let view_h = prev
        .and_then(|resp| ui.scroll_metrics(&resp))
        .map(|metrics| metrics.viewport)
        .unwrap_or(0.0);
    let view_w = ui.available_width();

    app.source_editor.sync(&app.editor);
    let line_count = app.source_editor.line_count(&app.editor);
    let gutter_w = gutter_width(decimal_digits(line_count), cell);
    let text_left = PAD_X + gutter_w;
    let wrap_width = (view_w - text_left - PAD_X).max(cell * 4.0);
    {
        let measure = |s: &str| ui.font_system().measure(face, s);
        layout::ensure_layout(
            &mut app.source_editor,
            &app.editor,
            cell,
            wrap_width,
            line_h,
            &measure,
        );
    }
    // canvas 至少铺满视口：点/右击下方空白也落在编辑器上（光标夹到最后一行）。
    let content_h = app
        .source_editor
        .layout
        .as_ref()
        .map(|layout| layout.content_height().max(view_h))
        .unwrap_or(line_h);
    let elapsed = ui.elapsed().as_millis();
    let view = ViewMetrics {
        face,
        cell,
        line_h,
        gutter_w,
        text_left,
        offset: scroll_offset,
        view_h,
        caret_visible: elapsed % 1000 < 500,
    };

    // 换文档后的第一帧把滚动位置归零（对上一帧的滚动容器 response 发请求）。
    if app.source_editor.scroll_top
        && let Some(resp) = prev
    {
        ui.set_scroll_offset(&resp, 0.0);
        app.source_editor.scroll_top = false;
    }
    let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
        let editor = &app.editor;
        let state = &app.source_editor;
        let find = &app.find;
        ui.canvas(Sizing::FILL, content_h)
            .ime()
            .aria_role(cpui::accesskit::Role::MultilineTextInput)
            .aria_label(t!("editor-source-label"))
            .aria_value(editor)
            .paint(|p| paint::paint_editor(p, editor, state, find, &view, is_dark))
    });
    app.editor_response = Some(scroll_resp);
    input::handle_input(app, ui, &canvas, &view);
    // 光标闪烁半周期重绘：handle_input 已把 focused 更新为本帧真实聚焦态。
    if app.source_editor.focused {
        ui.request_repaint_after(Duration::from_millis((500 - elapsed % 500) as u64));
    }
    input::scroll_caret_into_view(app, ui, &scroll_resp, &view);
    context_menu(app, ui, &canvas);
}

enum EditorMenuAction {
    Bold,
    Code,
    Link,
    Translate,
}

/// 编辑器右键菜单（加粗 / 行内代码 / 链接 / 选区翻译；P5 再补剪切/复制/粘贴/全选/撤销/重做）。
fn context_menu(app: &mut App, ui: &mut Ui<'_>, canvas: &Response) {
    let (bold, code, link, translate) = (
        t!("settings-editor-selection-bold"),
        t!("settings-editor-selection-code"),
        t!("settings-editor-selection-link"),
        t!("settings-translate-selection"),
    );
    let bold_hint = crate::shell::menu::shortcut_text(&app.config, "bold");
    let code_hint = crate::shell::menu::shortcut_text(&app.config, "inline_code");
    let link_hint = crate::shell::menu::shortcut_text(&app.config, "link");
    let translate_hint = crate::shell::menu::shortcut_text(&app.config, "translate_selection");
    let chosen = crate::ui::menu_system::context(ui, &mut app.menu, canvas, |m| {
        use crate::ui::menu_system::Item;
        m.item(
            Item::new(bold).icon(IconName::Bold).shortcut_if(bold_hint),
            EditorMenuAction::Bold,
        );
        m.item(
            Item::new(code).icon(IconName::Code).shortcut_if(code_hint),
            EditorMenuAction::Code,
        );
        m.item(
            Item::new(link)
                .icon(IconName::ExternalLink)
                .shortcut_if(link_hint),
            EditorMenuAction::Link,
        );
        m.separator();
        m.item(
            Item::new(translate)
                .icon(IconName::Globe)
                .shortcut_if(translate_hint),
            EditorMenuAction::Translate,
        );
    });
    let Some(action) = chosen else {
        return;
    };
    // P3 过渡：菜单行获得焦点后编辑器画布失焦；编辑命令仍按本帧可见编辑器执行。
    // P5 会改为共享编辑命令层，不再依赖 focused 标记。
    app.source_editor.focused = true;
    match action {
        EditorMenuAction::Bold => app.toggle_selection_wrap("**"),
        EditorMenuAction::Code => app.toggle_selection_wrap("`"),
        EditorMenuAction::Link => app.insert_selection_link(),
        EditorMenuAction::Translate => app.translate_selection(ui),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gutter_and_text_left_grow_with_line_count_digits() {
        assert_eq!(decimal_digits(1), 1);
        assert_eq!(decimal_digits(9), 1);
        assert_eq!(decimal_digits(10), 2);
        assert_eq!(decimal_digits(100_000), 6);
        let cell = 8.0;
        assert_eq!(gutter_width(2, cell), 16.0 + GUTTER_GAP);
        assert_eq!(PAD_X + gutter_width(2, cell), 24.0 + 12.0 + 16.0);
    }
}

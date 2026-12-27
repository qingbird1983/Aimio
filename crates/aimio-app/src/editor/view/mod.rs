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
use crate::editor::layout::{self, PAD_TOP, PAD_X};

/// 行号数字与文本列之间的间距（px）。
pub(crate) const GUTTER_GAP: f32 = 12.0;

/// 一帧视图几何与光标闪烁态（绘制与输入共用）。
#[derive(Clone, Copy)]
pub(crate) struct ViewMetrics {
    pub(crate) face: Font,
    pub(crate) cell: f32,
    pub(crate) line_h: f32,
    /// 行盒内文字顶部偏移（让字高在行高内垂直居中）。
    pub(crate) text_dy: f32,
    /// 行盒内光标顶部偏移。
    pub(crate) caret_dy: f32,
    pub(crate) caret_h: f32,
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

/// 编辑器列：自研源码编辑器占满剩余高度；查找条（打开时）是贴编辑区右上角的浮层（Q-201-B）。
pub(crate) fn render_editor_pane(app: &mut App, ui: &mut Ui<'_>) {
    crate::editor::find_replace::sync_matches(&mut app.find, &app.editor);
    let progress = crate::ui::anchor_overlay::prime(
        ui,
        crate::ui::anchor_overlay::AnchorOverlayKind::Find,
        app.find.open,
    );
    ui.column().w_fill().h_fill().children(|ui| {
        render_source_editor(app, ui);
    });
    if app.find.open {
        let pane = app
            .editor_response
            .map(|resp| resp.rect())
            .unwrap_or_else(|| {
                let (w, h) = ui.window_size();
                cpui::Rect::new(0.0, 0.0, w, h)
            });
        crate::editor::find_replace::render_overlay(app, ui, pane, progress);
    }
}

fn render_source_editor(app: &mut App, ui: &mut Ui<'_>) {
    let theme = ui.theme();
    let is_dark = theme.is_dark();
    let font_size = theme.font_size;
    let face = Font::mono(font_size);
    let metrics = ui.font_system().metrics(face);
    // 与 `p.text` 的真实字形步进同口径（取整到物理像素会逐字累计漂移，光标压字）。
    let cell = metrics.cell.max(1.0);
    let glyph = metrics.ascent + metrics.descent;
    let glyph_line = glyph.ceil();
    let line_h = (font_size * 1.5).max(glyph_line).round();
    let text_dy = (line_h - glyph) / 2.0;
    let caret_dy = (line_h - glyph_line) / 2.0;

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
    // 切入分栏的源码字节目标：按当前折行布局换算出目标滚动偏移。
    let scroll_target = app.source_scroll_byte.take().map(|byte| {
        let Some(layout) = app.source_editor.layout.as_ref() else {
            return 0.0;
        };
        if layout.lines.is_empty() {
            return 0.0;
        }
        let pos = byte.min(app.editor.len());
        PAD_TOP + layout.row_of(pos) as f32 * layout.line_h
    });
    let restore_scroll = app.source_editor.refocus_scroll.take();
    let scroll_offset = restore_scroll.or(scroll_target).unwrap_or(scroll_offset);
    app.source_scroll_offset = scroll_offset;
    // canvas 至少铺满视口：点/右击下方空白也落在编辑器上（光标夹到最后一行）。
    let content_h = app
        .source_editor
        .layout
        .as_ref()
        .map(|layout| layout.content_height().max(view_h))
        .unwrap_or(line_h);
    let elapsed = ui.elapsed().as_millis();
    let was_focused = app.editor_was_focused;
    let mut view = ViewMetrics {
        face,
        cell,
        line_h,
        text_dy,
        caret_dy,
        caret_h: glyph_line,
        gutter_w,
        text_left,
        offset: scroll_offset,
        view_h,
        caret_visible: true,
    };
    // 光标目标位移/重新聚焦时光标保持可见半周期再开始闪烁（避免游走时时有时无）。
    let caret_point = app.source_editor.layout.as_ref().map(|layout| {
        let measure = |s: &str| ui.font_system().measure(face, s);
        paint::caret_target(
            layout,
            &app.editor,
            app.source_editor.cursor.caret,
            &view,
            &measure,
        )
    });
    let target_key =
        caret_point.map(|(x, y)| (app.source_editor.cursor.caret, x.to_bits(), y.to_bits()));
    let blink_start: u128 = ui.local_mut(
        "source-caret-blink",
        || (target_key, elapsed),
        |slot: &mut (Option<(usize, u32, u32)>, u128)| {
            if !was_focused || slot.0 != target_key {
                *slot = (target_key, elapsed);
            }
            slot.1
        },
    );
    view.caret_visible = elapsed.saturating_sub(blink_start) % 1000 < 500;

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
        // 光标平滑（Q-204-I）：平滑值在 `Ui` 上推进，绘制闭包只消费结果；
        // 失焦时对齐到当前锚点，重新聚焦/换文档不会从旧位置飞入。
        let caret = state.layout.as_ref().map(|layout| {
            let measure = |s: &str| ui.font_system().measure(face, s);
            let (x, y) = paint::caret_target(layout, editor, state.cursor.caret, &view, &measure);
            if was_focused {
                let spring = crate::ui::motion::caret_spring();
                (
                    ui.spring_with("source-caret-x", x, spring),
                    ui.spring_with("source-caret-y", y, spring),
                )
            } else {
                (
                    ui.snap_spring("source-caret-x", x),
                    ui.snap_spring("source-caret-y", y),
                )
            }
        });
        ui.canvas(Sizing::FILL, content_h)
            .ime()
            .aria_role(cpui::accesskit::Role::MultilineTextInput)
            .aria_label(t!("editor-source-label"))
            .aria_value(editor)
            .paint(|p| paint::paint_editor(p, editor, state, find, &view, is_dark, caret))
    });
    if let Some(target) = restore_scroll.or(scroll_target) {
        ui.set_scroll_offset(&scroll_resp, target);
    }
    app.editor_response = Some(scroll_resp);
    input::handle_input(app, ui, &canvas, &view);
    if app.source_editor.refocus {
        // 程序回焦画布会让 cpui 把整块画布滚入视口（视作超大目标对齐顶部）；
        // 记下当前偏移，下一帧按同一偏移恢复，避免关闭查找条把源码拉回文首。
        app.source_editor.refocus_scroll = Some(ui.scroll_offset(&scroll_resp));
        ui.focus(&canvas);
        app.source_editor.focused = true;
        app.source_editor.refocus = false;
    }
    // 光标闪烁半周期重绘：handle_input 已把 focused 更新为本帧真实聚焦态。
    if app.source_editor.focused {
        let since = elapsed.saturating_sub(blink_start);
        ui.request_repaint_after(Duration::from_millis((500 - since % 500) as u64));
    }
    input::scroll_caret_into_view(app, ui, &scroll_resp, &view);
    context_menu(app, ui, &canvas);
}

/// 编辑器右键菜单：撤销/重做、剪切/复制/粘贴/全选、选区命令（加粗/行内代码/插入链接）、
/// 翻译选区。统一经共享命令层 `editor::commands` 执行与门控（与键盘路径同一实现）。
fn context_menu(app: &mut App, ui: &mut Ui<'_>, canvas: &Response) {
    if !crate::ui::menu_system::context_would_open(&app.menu, canvas) {
        return;
    }
    use crate::editor::commands::EditorCommand;
    use crate::ui::menu_system::Item;
    let (undo, redo) = (t!("menu-undo"), t!("menu-redo"));
    let (cut, copy, paste, select_all) = (
        t!("menu-cut"),
        t!("menu-copy"),
        t!("menu-paste"),
        t!("settings-select-all"),
    );
    let (bold, code, link, translate) = (
        crate::shell::shortcuts::label("bold"),
        crate::shell::shortcuts::label("inline-code"),
        crate::shell::shortcuts::label("link"),
        crate::shell::shortcuts::label("translate-selection"),
    );
    let undo_hint = Some(cpui::Shortcut::command('z').to_string());
    let redo_hint = Some(cpui::Shortcut::command('z').shift().to_string());
    let cut_hint = Some(cpui::Shortcut::command('x').to_string());
    let copy_hint = Some(cpui::Shortcut::command('c').to_string());
    let paste_hint = Some(cpui::Shortcut::command('v').to_string());
    let select_hint = Some(cpui::Shortcut::command('a').to_string());
    let bold_hint = crate::shell::menu::shortcut_text(&app.config, "bold");
    let code_hint = crate::shell::menu::shortcut_text(&app.config, "inline-code");
    let link_hint = crate::shell::menu::shortcut_text(&app.config, "link");
    let translate_hint = crate::shell::menu::shortcut_text(&app.config, "translate-selection");
    let (can_undo, can_redo) = (
        EditorCommand::Undo.available(app),
        EditorCommand::Redo.available(app),
    );
    let (can_cut, can_copy, can_paste) = (
        EditorCommand::Cut.available(app),
        EditorCommand::Copy.available(app),
        EditorCommand::Paste.available(app),
    );
    let can_edit = EditorCommand::Bold.available(app);
    let can_translate = EditorCommand::Translate.available(app);
    let chosen = crate::ui::menu_system::context(ui, &mut app.menu, canvas, |m| {
        m.item(
            Item::new(undo)
                .icon(IconName::Undo)
                .shortcut_if(undo_hint)
                .disabled(!can_undo),
            EditorCommand::Undo,
        );
        m.item(
            Item::new(redo)
                .icon(IconName::Redo)
                .shortcut_if(redo_hint)
                .disabled(!can_redo),
            EditorCommand::Redo,
        );
        m.separator();
        m.item(
            Item::new(cut)
                .icon(IconName::Scissors)
                .shortcut_if(cut_hint)
                .disabled(!can_cut),
            EditorCommand::Cut,
        );
        m.item(
            Item::new(copy)
                .icon(IconName::Copy)
                .shortcut_if(copy_hint)
                .disabled(!can_copy),
            EditorCommand::Copy,
        );
        m.item(
            Item::new(paste)
                .icon(IconName::Clipboard)
                .shortcut_if(paste_hint)
                .disabled(!can_paste),
            EditorCommand::Paste,
        );
        m.item(
            Item::new(select_all)
                .icon(IconName::SquareCheck)
                .shortcut_if(select_hint),
            EditorCommand::SelectAll,
        );
        m.separator();
        m.item(
            Item::new(bold)
                .icon(IconName::Bold)
                .shortcut_if(bold_hint)
                .disabled(!can_edit),
            EditorCommand::Bold,
        );
        m.item(
            Item::new(code)
                .icon(IconName::Code)
                .shortcut_if(code_hint)
                .disabled(!can_edit),
            EditorCommand::Code,
        );
        m.item(
            Item::new(link)
                .icon(IconName::ExternalLink)
                .shortcut_if(link_hint)
                .disabled(!can_edit),
            EditorCommand::Link,
        );
        m.separator();
        m.item(
            Item::new(translate)
                .icon(IconName::Globe)
                .shortcut_if(translate_hint)
                .disabled(!can_translate),
            EditorCommand::Translate,
        );
    });
    if let Some(command) = chosen {
        app.run_editor_command(ui, command, None);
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

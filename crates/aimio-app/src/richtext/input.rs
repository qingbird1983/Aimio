//! 编辑页基础文本输入（第一轮）：鼠标点击/拖选/选词选块、键盘移动与编辑、IME 预编辑/提交、
//! 块级输入规则、撤销/重做、剪贴板与滚动跟随；所有修改经 `aimio_markdown::document::RichEditor` 事务。
//! 只读属性块点击/导航自动跳过，编辑操作仅作用于基础文本与公式/图表源码框。

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditError, EditKind, PlacePath, RichDoc, RichEditor,
    RuleTrigger, apply_block_rule, detect_block_rule,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Point, Scene};
use cpui::{CursorIcon, FontSystem, Key, Response, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};

use super::command::with_editor;
use super::input_source::{
    caret_in_source, normalize_newlines, source_backspace, source_delete, source_insert,
};

#[derive(Clone, Copy)]
enum Move {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

fn can_edit_selection(app: &App) -> bool {
    app.rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| query::caret::editable_selection(&editor.doc, &editor.selection))
}

fn leaf_text(doc: &RichDoc, pos: &DocPos) -> Option<String> {
    doc.text_at(pos).map(|text| text.text.clone())
}

fn apply_rule(editor: &mut RichEditor, trigger: RuleTrigger) -> bool {
    let caret = editor.selection.caret.clone();
    let Some(rule) = detect_block_rule(&editor.doc, &caret) else {
        return false;
    };
    if rule.trigger != trigger {
        return false;
    }
    match apply_block_rule(&editor.doc, &editor.selection, &caret, &rule) {
        Ok(plan) => {
            editor.apply(plan);
            true
        }
        Err(_) => false,
    }
}

fn insert_text(app: &mut App, raw: &str, ime_commit: bool) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    let can_rule = text.ends_with(' ') || text.ends_with('\u{3000}');
    let assist = app.config.input_assist;
    let ok = with_editor(app, |editor| {
        let inserted = if ime_commit {
            editor.ime_commit(&text).is_ok()
        } else if assist {
            editor.type_text_assisted(&text).is_ok()
        } else {
            editor.type_text(&text).is_ok()
        };
        if inserted && can_rule {
            let _ = apply_rule(editor, RuleTrigger::Type);
        }
        inserted
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
        super::slash_menu::after_text_input(app, &text);
    }
    ok
}

fn apply_move(app: &mut App, laid: &LaidDoc, engine: &CpuiText<'_>, direction: Move, shift: bool) {
    let result = {
        let Some(editor) = app.rich_editor.editor.as_ref() else {
            return;
        };
        let caret = &editor.selection.caret;
        match direction {
            Move::Left => {
                query::caret::move_horizontal(laid, &editor.doc, caret, false).map(|p| (p, None))
            }
            Move::Right => {
                query::caret::move_horizontal(laid, &editor.doc, caret, true).map(|p| (p, None))
            }
            Move::Up => query::caret::move_vertical(
                laid,
                &editor.doc,
                engine,
                caret,
                false,
                app.rich_editor.preferred_x,
            )
            .map(|(p, x)| (p, Some(x))),
            Move::Down => query::caret::move_vertical(
                laid,
                &editor.doc,
                engine,
                caret,
                true,
                app.rich_editor.preferred_x,
            )
            .map(|(p, x)| (p, Some(x))),
            Move::Home => {
                query::caret::move_line_edge(laid, &editor.doc, caret, false).map(|p| (p, None))
            }
            Move::End => {
                query::caret::move_line_edge(laid, &editor.doc, caret, true).map(|p| (p, None))
            }
        }
    };
    let Some((target, preferred)) = result else {
        return;
    };
    super::blocks::open_media_source_if_folded(app, target.block);
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return;
    };
    let selection = if shift {
        DocSelection::new(editor.selection.anchor.clone(), target)
    } else {
        DocSelection::caret(target)
    };
    editor.set_selection(selection);
    app.rich_editor.preferred_x = preferred;
    app.rich_editor.follow = true;
}

fn apply_pointer_word(app: &mut App, pos: DocPos, whole_leaf: bool) {
    let range = {
        let Some(editor) = app.rich_editor.editor.as_ref() else {
            return;
        };
        let Some(text) = leaf_text(&editor.doc, &pos) else {
            return;
        };
        let offset = pos.offset.min(text.len());
        let range = if whole_leaf {
            0..text.len()
        } else {
            query::word_range(&text, offset)
        };
        let start = DocPos {
            offset: range.start,
            ..pos.clone()
        };
        let end = DocPos {
            offset: range.end,
            ..pos.clone()
        };
        (start, end)
    };
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.set_selection(DocSelection::new(range.0, range.1));
    }
    app.rich_editor.dragging = None;
    app.rich_editor.preferred_x = None;
}

pub(crate) fn handle_input(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    scroll: &Response,
    laid: &LaidDoc,
    fonts: &FontSystem,
    scene: &Scene,
) {
    // 手柄按住/拖拽块排序期间：不落光标、不拖选、不处理右键与键盘（由拖拽层接管）。
    if app.rich_editor.block_drag_engaged() {
        app.rich_editor.focused = false;
        return;
    }
    if app.rich_editor.link_edit.is_some()
        || app.rich_editor.image_edit.is_some()
        || app.rich_editor.math_edit.is_some()
        || app.rich_editor.image_link_edit.is_some()
        || app.rich_editor.lang_edit.is_some()
        || app.rich_editor.callout_edit.is_some()
    {
        app.rich_editor.focused = false;
        return;
    }
    let rect = canvas.rect();
    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let shift = ui.input().shift;
    let focused = canvas.focused();
    app.rich_editor.focused = focused;
    if !focused {
        app.rich_editor.clear_pending();
    }
    let engine = CpuiText(fonts);
    let empty_doc = app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| editor.doc.blocks.is_empty());
    let hit_at = |app: &App, x: f32, y: f32| -> Option<DocPos> {
        if empty_doc {
            return Some(DocPos::start());
        }
        let editor = app.rich_editor.editor.as_ref()?;
        query::caret::hit_editable_pos(laid, &editor.doc, &engine, Point::new(x, y))
    };
    // 智能标记下 HTML 块平时按渲染外观；点渲染态 HTML 块把光标落到块首，下一帧显现源码框。
    let html_head_at = |app: &App, x: f32, y: f32| -> Option<DocPos> {
        if !app.config.show_markup {
            return None;
        }
        let editor = app.rich_editor.editor.as_ref()?;
        let index = query::block_at(laid, Point::new(x, y))?;
        let id = laid.blocks.get(index)?.id;
        let block = editor.doc.find_block(id)?;
        if !matches!(block.kind, BlockKind::HtmlBlock { .. }) {
            return None;
        }
        let pos = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 0,
        };
        query::caret::editable_pos(&editor.doc, &pos).then_some(pos)
    };
    let mut changed = false;
    let mut redraw = false;

    // ---- 鼠标：点击落光标 / 拖选（边缘自动滚动）/ 双击选词 / 三击选块 ----
    if let Some(pt) = pointer {
        let inside =
            pt.0 >= rect.x && pt.0 <= rect.right() && pt.1 >= rect.y && pt.1 <= rect.bottom();
        let local_x = pt.0 - rect.x;
        let local_y = pt.1 - rect.y;
        let on_action = super::blocks::point_on_action(scene, Point::new(local_x, local_y));
        if pressed && canvas.pressed() && inside {
            if on_action {
                // 代码卡/表格操作按钮：不落光标、不开始拖选（按钮层自己处理点击）。
            } else if let Some(pos) = super::inline_edit::object_pos_at(scene, local_x, local_y) {
                super::inline_edit::open_at(app, pos);
                app.rich_editor.dragging = None;
            } else {
                ui.focus(canvas);
                app.rich_editor.focused = true;
                if let Some(pos) = hit_at(app, local_x, local_y) {
                    if let Some(editor) = app.rich_editor.editor.as_mut() {
                        editor.select_caret(pos.clone());
                    }
                    app.rich_editor.dragging = Some(pos);
                    app.rich_editor.drag_origin = Some((local_x, local_y));
                    app.rich_editor.preferred_x = None;
                    app.rich_editor.follow = true;
                } else if let Some(pos) = html_head_at(app, local_x, local_y) {
                    if let Some(editor) = app.rich_editor.editor.as_mut() {
                        editor.select_caret(pos);
                    }
                    app.rich_editor.dragging = None;
                    app.rich_editor.drag_origin = None;
                    app.rich_editor.preferred_x = None;
                    app.rich_editor.follow = true;
                } else {
                    app.rich_editor.dragging = None;
                    app.rich_editor.drag_origin = None;
                }
            }
            redraw = true;
        } else if let Some(anchor) = app.rich_editor.dragging.clone()
            && down
        {
            let viewport = scroll.rect();
            let edge = 28.0;
            let offset = ui.scroll_offset(scroll);
            let max_offset = ui
                .scroll_metrics(scroll)
                .map_or(f32::MAX, |metrics| metrics.max_offset());
            let vy = pt.1 - viewport.y;
            let target = if vy < edge {
                (offset - 24.0).max(0.0)
            } else if vy > viewport.h - edge {
                (offset + 24.0).min(max_offset)
            } else {
                offset
            };
            if (target - offset).abs() > 0.5 {
                ui.set_scroll_offset(scroll, target);
                ui.request_repaint();
            }
            let moved = app.rich_editor.drag_origin.is_some_and(|(ox, oy)| {
                let dx = local_x - ox;
                let dy = local_y - oy;
                dx * dx + dy * dy > 9.0
            });
            if moved
                && let Some(pos) = hit_at(app, local_x, local_y)
                && let Some(editor) = app.rich_editor.editor.as_mut()
            {
                editor.set_selection(DocSelection::new(anchor, pos));
            }
            redraw = true;
        }
        if !down {
            app.rich_editor.dragging = None;
            app.rich_editor.drag_origin = None;
        }
    }
    if canvas.hovered() {
        ui.set_cursor(CursorIcon::Text);
    }
    let clicked_on_action = pointer.is_some_and(|pt| {
        super::blocks::point_on_action(scene, Point::new(pt.0 - rect.x, pt.1 - rect.y))
    });
    if canvas.clicked() && !empty_doc && !clicked_on_action {
        if let Some(pt) = pointer
            && let Some(pos) = hit_at(app, pt.0 - rect.x, pt.1 - rect.y)
        {
            if canvas.clicks() >= 3 {
                apply_pointer_word(app, pos, true);
            } else if canvas.double_clicked() {
                apply_pointer_word(app, pos, false);
            }
        }
        redraw = true;
    }
    if canvas.secondary_clicked()
        && let Some(pt) = pointer
    {
        let local_x = pt.0 - rect.x;
        let local_y = pt.1 - rect.y;
        ui.focus(canvas);
        app.rich_editor.focused = true;
        if super::inline_edit::object_pos_at(scene, local_x, local_y).is_none()
            && let Some(pos) = hit_at(app, local_x, local_y)
        {
            let inside_selection = app.rich_editor.editor.as_ref().is_some_and(|editor| {
                !editor.selection.is_empty() && {
                    let (start, end) = editor.doc.ordered_selection(&editor.selection);
                    editor.doc.cmp_pos(&pos, &start) != std::cmp::Ordering::Less
                        && editor.doc.cmp_pos(&pos, &end) != std::cmp::Ordering::Greater
                }
            });
            if !inside_selection && let Some(editor) = app.rich_editor.editor.as_mut() {
                editor.select_caret(pos);
            }
        }
        redraw = true;
    }

    // ---- 键盘与 IME ----
    if focused {
        if let Some(ime) = ui.ime_on(canvas) {
            let raw = ime.text().to_owned();
            let pasted = ime.pasted();
            let preedit = ime.preedit().to_owned();
            let was_composing = !app.rich_editor.last_preedit.is_empty();
            app.rich_editor.last_preedit = preedit;
            if !raw.is_empty() {
                let ok = if caret_in_source(app) {
                    let kind = if pasted {
                        EditKind::Paste
                    } else if was_composing {
                        EditKind::Ime
                    } else {
                        EditKind::Typing
                    };
                    source_insert(app, &raw, kind)
                } else if !can_edit_selection(app) {
                    false
                } else if pasted {
                    super::clipboard::paste_clipboard(app, &raw, false)
                } else if was_composing {
                    insert_text(app, &raw, true)
                } else {
                    insert_text(app, &raw, false)
                };
                changed |= ok;
            }
        } else {
            app.rich_editor.last_preedit.clear();
        }
        // 被 cpui 视作编辑键的块移动快捷键（默认 Alt+↑/↓）由命令层按生效键位消费执行；
        // 斜杠菜单打开时方向键归菜单导航。
        if app.rich_editor.slash.is_none() && super::command::consume_move_shortcut(app, ui) {
            redraw = true;
        }
        let keys: Vec<Key> = ui.input().keys.clone();
        for key in keys {
            redraw = true;
            if super::slash_menu::intercept_key(app, key) {
                continue;
            }
            match key {
                Key::Backspace => {
                    let ok = if caret_in_source(app) {
                        source_backspace(app)
                    } else if can_edit_selection(app) {
                        with_editor(app, |editor| editor.backspace().is_ok())
                    } else {
                        false
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Delete => {
                    let ok = if caret_in_source(app) {
                        source_delete(app)
                    } else if can_edit_selection(app) {
                        with_editor(app, |editor| editor.delete_forward().is_ok())
                    } else {
                        false
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Enter => {
                    if !shift && let Some(pos) = super::inline_edit::selected_object_pos(app) {
                        super::inline_edit::open_at(app, pos);
                        continue;
                    }
                    let ok = if caret_in_source(app) {
                        source_insert(app, "\n", EditKind::Structure)
                    } else if can_edit_selection(app) {
                        with_editor(app, |editor| {
                            if !shift && apply_rule(editor, RuleTrigger::Enter) {
                                return true;
                            }
                            // 错误分类（审计 27·16）：`Unsupported` 是交互规则拒绝
                            // （表格 enter 由专项处理），静默回退拆分；其余错误类别
                            // 不再盲目重试拆分。段首拆分已支持上方插空段，段首回车
                            // 不再「按了没反应」。
                            match editor.enter(shift) {
                                Ok(()) => true,
                                Err(EditError::Unsupported(_)) => {
                                    // 表格 Enter：同列下一行/末行新增行（核心事务）；其余回退拆分。
                                    match editor.table_enter() {
                                        Ok(true) => true,
                                        _ => editor.split_at_caret().is_ok(),
                                    }
                                }
                                Err(_) => false,
                            }
                        })
                    } else {
                        false
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Tab => {
                    ui.take_key(Key::Tab);
                    let ok = if caret_in_source(app) {
                        source_insert(app, "    ", EditKind::Typing)
                    } else if can_edit_selection(app) {
                        with_editor(app, |editor| {
                            // Tab 先跳出活动配对（光标在括号/引号内移到闭合符后）；
                            // 表格 Tab/Shift+Tab 切单元格；其余回退普通 Tab 规则。
                            if !shift && editor.tab_out_pair() {
                                return true;
                            }
                            editor.tab(shift).is_ok() || editor.table_tab(shift)
                        })
                    } else {
                        false
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Undo => {
                    let ok = with_editor(app, RichEditor::undo);
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Redo => {
                    let ok = with_editor(app, RichEditor::redo);
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Copy => {
                    let _ = super::clipboard::copy_selection(app, ui, false);
                }
                Key::Cut => {
                    let cut = super::clipboard::copy_selection(app, ui, true);
                    if cut {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= cut;
                }
                Key::SelectAll => {
                    let _ = with_editor(app, |editor| {
                        editor.select_all();
                        true
                    });
                }
                Key::Left => apply_move(app, laid, &engine, Move::Left, shift),
                Key::Right => apply_move(app, laid, &engine, Move::Right, shift),
                Key::Up => apply_move(app, laid, &engine, Move::Up, shift),
                Key::Down => apply_move(app, laid, &engine, Move::Down, shift),
                Key::Home => apply_move(app, laid, &engine, Move::Home, shift),
                Key::End => apply_move(app, laid, &engine, Move::End, shift),
                Key::Escape => {
                    if super::blocks::escape_close_source(app) {
                        changed = true;
                    } else if super::selection_toolbar::dismiss(app) {
                        // Esc 收起浮动工具栏；保留选区与焦点，直到选区变化。
                    } else {
                        ui.clear_focus();
                        app.rich_editor.focused = false;
                        app.rich_editor.last_preedit.clear();
                        app.rich_editor.clear_pending();
                    }
                }
                _ => {}
            }
        }
    }
    if changed {
        app.sync_rich_to_app();
        redraw = true;
    }
    if redraw {
        ui.request_repaint();
    }
}

/// 输入/移动后把光标所在行滚入视口（上下留一行）；只在 `follow` 置位时执行。
pub(crate) fn scroll_caret_into_view(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &Response,
    laid: &LaidDoc,
    fonts: &FontSystem,
    page_top: f32,
) {
    let state = &mut app.rich_editor;
    if !state.follow {
        return;
    }
    let Some(editor) = state.editor.as_ref() else {
        state.follow = false;
        return;
    };
    let caret = editor.selection.caret.clone();
    let engine = CpuiText(fonts);
    let Some(rect) = query::caret_rect(laid, &engine, &caret) else {
        return;
    };
    if state.view_h <= 1.0 {
        state.follow = false;
        return;
    }
    state.follow = false;
    let offset = ui.scroll_offset(scroll);
    let line_h = rect.height.max(16.0);
    let margin = line_h;
    let cy = page_top + rect.y;
    let target = if cy - margin < offset {
        (cy - margin).max(0.0)
    } else if cy + line_h + margin > offset + state.view_h {
        cy + line_h + margin - state.view_h
    } else {
        offset
    };
    if (target - offset).abs() > 0.5 {
        state.scroll_to = None;
        ui.set_scroll_offset(scroll, target);
    }
}

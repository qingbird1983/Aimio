//! 编辑页键鼠 / IME / 键盘事件处理（`handle_input` 的子步骤；拆自 `input.rs` 控体量）。

use aimio_markdown::document::{
    DocPos, DocSelection, EditError, EditKind, RichEditor, RuleTrigger,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Point, Scene};
use cpui::{Key, Response, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};

use super::super::command::with_editor;
use super::super::input_source;
use super::super::{blocks, clipboard, hits, inline_edit, selection_toolbar, slash_menu};
use super::{Move, apply_move, apply_rule, can_edit_selection, insert_text};

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_pointer_input(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    scroll: &Response,
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    scene: &Scene,
    empty_doc: bool,
) -> bool {
    let rect = canvas.rect();
    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let hit_at = |app: &App, x: f32, y: f32| -> Option<DocPos> {
        if empty_doc {
            return Some(DocPos::start());
        }
        let editor = app.rich_editor.editor.as_ref()?;
        query::caret::hit_editable_pos(laid, &editor.doc, engine, Point::new(x, y))
    };
    let mut redraw = false;

    // ---- 鼠标：点击落光标 / 拖选（边缘自动滚动）/ 源码卡内双击选词 / 三击选块 ----
    if let Some(pt) = pointer {
        let inside =
            pt.0 >= rect.x && pt.0 <= rect.right() && pt.1 >= rect.y && pt.1 <= rect.bottom();
        let local_x = pt.0 - rect.x;
        let local_y = pt.1 - rect.y;
        let on_action = blocks::point_on_action(scene, Point::new(local_x, local_y));
        let ctrl_on_link = ui.input().command
            && hits::link_cursor(scene, (rect.x, rect.y), Point::new(local_x, local_y));
        if pressed && canvas.pressed() && inside {
            if !on_action && let Some(expanded) = app.display.expanded {
                let clicked = query::block_at(laid, Point::new(local_x, local_y))
                    .and_then(|index| laid.blocks.get(index))
                    .map(|block| block.id);
                if clicked != Some(expanded) {
                    blocks::close_source(app, expanded);
                }
            }
            let source_hit = query::source_card_hit(laid, engine, Point::new(local_x, local_y));
            if on_action || ctrl_on_link {
                // 代码卡/表格操作按钮或 Ctrl+点击链接：不落光标、不开始拖选。
            } else if let Some(hit) = source_hit {
                // 统一源码卡：点击/拖选直接落整篇源字节选区，不落模型光标。
                ui.focus(canvas);
                app.rich_editor.focused = true;
                input_source::focus_card(app, hit.block, hit.source, ui.input().shift);
                app.rich_editor.selected_block = None;
                app.rich_editor.source_drag_anchor = Some(app.text.selection().caret);
                app.rich_editor.source_drag_origin = Some((local_x, local_y));
                app.rich_editor.dragging = None;
                app.rich_editor.follow = false;
            } else {
                ui.focus(canvas);
                app.rich_editor.focused = true;
                input_source::clear_focus(app);
                if let Some(pos) = hit_at(app, local_x, local_y) {
                    app.rich_editor.selected_block = None;
                    if let Some(editor) = app.rich_editor.editor.as_mut() {
                        editor.select_caret(pos.clone());
                    }
                    input_source::sync_selection_from_editor(app);
                    app.rich_editor.dragging = Some(pos);
                    app.rich_editor.drag_origin = Some((local_x, local_y));
                    app.rich_editor.preferred_x = None;
                    app.rich_editor.follow = true;
                } else {
                    // 不可编辑区域/对象：仅设置选中块（1px accent 发丝焦点环），无反馈动作。
                    app.rich_editor.selected_block =
                        query::block_at(laid, Point::new(local_x, local_y))
                            .and_then(|index| laid.blocks.get(index))
                            .map(|block| block.id);
                    app.rich_editor.dragging = None;
                    app.rich_editor.drag_origin = None;
                }
            }
            redraw = true;
        } else if let Some(anchor) = app.rich_editor.source_drag_anchor
            && down
            && let Some(block) = app.rich_editor.source_focus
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
            let moved = app.rich_editor.source_drag_origin.is_some_and(|(ox, oy)| {
                let dx = local_x - ox;
                let dy = local_y - oy;
                dx * dx + dy * dy > 9.0
            });
            if moved
                && let Some(hit) =
                    query::source_card_hit(laid, engine, Point::new(local_x, local_y))
                && let Some(range) = input_source::block_range(app, block)
            {
                input_source::set_selection(
                    app,
                    range,
                    aimio_markdown::document::SourceSelection::new(anchor, hit.source),
                );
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
            app.rich_editor.source_drag_anchor = None;
            app.rich_editor.source_drag_origin = None;
        }
    }
    if canvas.hovered() {
        ui.set_cursor(hits::hover_cursor(ui, scene, (rect.x, rect.y), pointer));
    }
    // 链接打开统一走 Ctrl/Command + 点击（网络外开 / 本地相对与锚点走文档链接解析）；
    // 普通点击链接文字/图片照常落光标与选字，不再弹链接浮层。
    let mut opened_link = false;
    if canvas.clicked()
        && !empty_doc
        && ui.input().command
        && let Some(pt) = pointer
        && hits::open_link_at(
            app,
            scene,
            (rect.x, rect.y),
            Point::new(pt.0 - rect.x, pt.1 - rect.y),
        )
    {
        opened_link = true;
        redraw = true;
    }
    let clicked_on_action = pointer
        .is_some_and(|pt| blocks::point_on_action(scene, Point::new(pt.0 - rect.x, pt.1 - rect.y)));
    if canvas.clicked() && !empty_doc && !clicked_on_action && !opened_link {
        let mut expand = None;
        if let Some(pt) = pointer {
            let point = Point::new(pt.0 - rect.x, pt.1 - rect.y);
            if let Some(hit) = query::source_card_hit(laid, engine, point) {
                // 源码卡内双击/三击：源码编辑器正常选词/选块，不折叠。
                if canvas.clicks() >= 3 {
                    input_source::focus_card(app, hit.block, hit.source, false);
                    input_source::select_all(app);
                } else if canvas.double_clicked() {
                    input_source::focus_card(app, hit.block, hit.source, false);
                    input_source::select_word(app, hit.source);
                }
            } else if canvas.double_clicked() {
                // 渲染区双击统一走块级展开路由（含可编辑文本块），不回退选词。
                expand = app.rich_editor.editor.as_ref().and_then(|editor| {
                    query::double_click_expand_target(&editor.doc, laid, point, |kind| {
                        app.config.editor_expand_kinds.contains(&kind)
                    })
                });
            }
        }
        if let Some(block) = expand {
            blocks::toggle_source(app, block, None);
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
        if inline_edit::object_pos_at(scene, local_x, local_y).is_none()
            && let Some(pos) = hit_at(app, local_x, local_y)
        {
            let inside_selection = app.rich_editor.editor.as_ref().is_some_and(|editor| {
                !editor.doc_selection().is_empty() && {
                    let (start, end) = editor.doc.ordered_selection(&editor.doc_selection());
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
    redraw
}

pub(super) fn handle_ime(app: &mut App, ui: &mut Ui<'_>, canvas: &Response) -> bool {
    let Some(ime) = ui.ime_on(canvas) else {
        app.rich_editor.last_preedit.clear();
        return false;
    };
    let raw = ime.text().to_owned();
    let pasted = ime.pasted();
    let preedit = ime.preedit().to_owned();
    let was_composing = !app.rich_editor.last_preedit.is_empty();
    app.rich_editor.last_preedit = preedit;
    if raw.is_empty() {
        return false;
    }
    let inserted = if input_source::has_edit_target(app) {
        let kind = if pasted {
            EditKind::Paste
        } else if was_composing {
            EditKind::Ime
        } else {
            EditKind::Typing
        };
        input_source::insert(app, &raw, kind)
    } else if !can_edit_selection(app) {
        false
    } else if pasted {
        clipboard::paste_clipboard(app, &raw, false)
    } else if was_composing {
        insert_text(app, &raw, true)
    } else {
        insert_text(app, &raw, false)
    };
    if inserted {
        app.rich_editor.selected_block = None;
    }
    inserted
}

pub(super) fn handle_key(
    app: &mut App,
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    key: Key,
    shift: bool,
) -> bool {
    if slash_menu::intercept_key(app, key) {
        return false;
    }
    let mut changed = false;
    let source_focus = input_source::has_focus(app);
    let source_editing = input_source::has_edit_target(app);
    match key {
        Key::Backspace => {
            let ok = if source_editing {
                input_source::backspace(app)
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
            let ok = if source_editing {
                input_source::delete(app)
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
            if !shift && !source_editing && inline_edit::open_selected(app) {
                return false;
            }
            let ok = if source_editing {
                input_source::insert(app, "\n", EditKind::Structure)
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
            let ok = if source_editing {
                input_source::insert(app, "    ", EditKind::Typing)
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
            let ok = if source_editing {
                input_source::undo(app)
            } else {
                with_editor(app, RichEditor::undo)
            };
            if ok {
                app.rich_editor.follow = true;
                app.rich_editor.preferred_x = None;
            }
            changed |= ok;
        }
        Key::Redo => {
            let ok = if source_editing {
                input_source::redo(app)
            } else {
                with_editor(app, RichEditor::redo)
            };
            if ok {
                app.rich_editor.follow = true;
                app.rich_editor.preferred_x = None;
            }
            changed |= ok;
        }
        Key::Copy => {
            let _ = clipboard::copy_selection(app, ui, false);
        }
        Key::Cut => {
            let cut = clipboard::copy_selection(app, ui, true);
            if cut {
                app.rich_editor.follow = true;
                app.rich_editor.preferred_x = None;
            }
            changed |= cut;
        }
        Key::SelectAll => {
            if source_focus {
                input_source::select_all(app);
            } else {
                let _ = with_editor(app, |editor| {
                    editor.select_all();
                    true
                });
            }
        }
        Key::Left if source_focus => {
            input_source::move_horizontal(app, false, shift);
        }
        Key::Right if source_focus => {
            input_source::move_horizontal(app, true, shift);
        }
        Key::Home if source_focus => {
            input_source::move_line_edge(app, false, shift);
        }
        Key::End if source_focus => {
            input_source::move_line_edge(app, true, shift);
        }
        Key::Up | Key::Down if source_focus => {}
        Key::Left => apply_move(app, laid, engine, Move::Left, shift),
        Key::Right => apply_move(app, laid, engine, Move::Right, shift),
        Key::Up => apply_move(app, laid, engine, Move::Up, shift),
        Key::Down => apply_move(app, laid, engine, Move::Down, shift),
        Key::Home => apply_move(app, laid, engine, Move::Home, shift),
        Key::End => apply_move(app, laid, engine, Move::End, shift),
        Key::Escape => {
            if blocks::escape_close_source(app) {
                changed = true;
            } else if selection_toolbar::dismiss(app) {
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
    if changed
        || matches!(
            key,
            Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::Escape
                | Key::SelectAll
        )
    {
        app.rich_editor.selected_block = None;
    }
    changed
}

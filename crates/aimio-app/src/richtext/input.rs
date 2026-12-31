//! 编辑页基础文本输入（第一轮）：鼠标点击/拖选/选词选块、键盘移动与编辑、IME 预编辑/提交、
//! 块级输入规则、撤销/重做、剪贴板与滚动跟随；所有修改经 `aimio_markdown::document::RichEditor` 事务。
//! 只读属性块点击/导航自动跳过，编辑操作仅作用于基础文本与 Mermaid/HTML 等源码框；公式走浮层。

use aimio_markdown::document::{
    DocPos, DocSelection, RichDoc, RichEditor, RuleTrigger, apply_block_rule, detect_block_rule,
};
use aimio_markdown::query;
use aimio_markdown::scene::Scene;
use cpui::{FontSystem, Key, Response, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};

use super::command::with_editor;
use super::input_source::normalize_newlines;

mod keys;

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
    app.rich_editor.editor.as_ref().is_some_and(|editor| {
        query::caret::editable_selection(&editor.doc, &editor.doc_selection())
    })
}

fn leaf_text(doc: &RichDoc, pos: &DocPos) -> Option<String> {
    doc.text_at(pos).map(|text| text.text.clone())
}

fn apply_rule(editor: &mut RichEditor, trigger: RuleTrigger) -> bool {
    let caret = editor.doc_selection().caret.clone();
    let Some(rule) = detect_block_rule(&editor.doc, &caret) else {
        return false;
    };
    if rule.trigger != trigger {
        return false;
    }
    match apply_block_rule(&editor.doc, &editor.doc_selection(), &caret, &rule) {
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
        let caret = &editor.doc_selection().caret;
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
    // 键盘进入块级公式：与点击一样打开公式浮层（不走源码卡）。
    if !shift {
        let _ = super::inline_edit::open_block(app, target.block);
    }
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return;
    };
    let selection = if shift {
        DocSelection::new(editor.doc_selection().anchor.clone(), target)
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
        || app.rich_editor.math_edit.is_some()
        || app.rich_editor.lang_edit.is_some()
        || app.rich_editor.callout_edit.is_some()
    {
        app.rich_editor.focused = false;
        return;
    }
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
    let mut changed = false;
    let mut redraw =
        keys::handle_pointer_input(app, ui, canvas, scroll, laid, &engine, scene, empty_doc);

    // ---- 键盘与 IME ----
    if focused {
        changed |= keys::handle_ime(app, ui, canvas);
        // 被 cpui 视作编辑键的块移动快捷键（默认 Alt+↑/↓）由命令层按生效键位消费执行；
        // 斜杠菜单打开时方向键归菜单导航。
        if app.rich_editor.slash.is_none() && super::command::consume_move_shortcut(app, ui) {
            redraw = true;
        }
        let shift = ui.input().shift;
        let keys: Vec<Key> = ui.input().keys.clone();
        for key in keys {
            redraw = true;
            changed |= keys::handle_key(app, ui, laid, &engine, key, shift);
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
    let engine = CpuiText(fonts);
    let rect = if let Some(block) = state.source_focus {
        query::source_card_caret_rect(laid, &engine, block, app.text.selection().caret)
    } else {
        let Some(editor) = state.editor.as_ref() else {
            state.follow = false;
            return;
        };
        let caret = editor.doc_selection().caret.clone();
        query::caret_rect(laid, &engine, &caret)
    };
    let Some(rect) = rect else {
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
        ui.set_scroll_offset(scroll, target);
    }
}

//! 行内富文本的文本选区：拖选 / 双击选词 / 三击全选 / Ctrl+C 复制（全局单选区，语义同
//! cpui 可选文本）。状态放在 thread-local 单例里，按段落 canvas 的 `Id` 与文本哈希校验。

use std::cell::RefCell;
use std::ops::Range;

use cpui::{CursorIcon, Id, Key, Rect, Response, Ui};

use super::layout::Layout;

struct Selection {
    owner: Id,
    anchor: usize,
    focus: usize,
    dragging: bool,
    hash: u64,
    /// 上一帧该段落画布在窗口中的矩形（用于“按在选区外清除”）。
    rect: Rect,
    len: usize,
}

thread_local! {
    static SELECTION: RefCell<Option<Selection>> = const { RefCell::new(None) };
}

fn clamp_range(anchor: usize, focus: usize, len: usize) -> Range<usize> {
    let (a, b) = (anchor.min(len), focus.min(len));
    a.min(b)..a.max(b)
}

/// 绘制用：本段落当前可见的选区（段落身份与文本哈希都匹配；同一时刻只有一个
/// 段落拥有选区，内容相同的重复段落不会同时高亮）。
pub(super) fn visible(owner: Id, hash: u64, len: usize) -> Option<Range<usize>> {
    SELECTION.with(|cell| {
        let slot = cell.borrow();
        let sel = slot.as_ref()?;
        if sel.owner != owner || sel.hash != hash {
            return None;
        }
        let range = clamp_range(sel.anchor, sel.focus, len.min(sel.len));
        (!range.is_empty()).then_some(range)
    })
}

fn word_range(text: &str, pos: usize) -> Range<usize> {
    fn char_class(ch: char) -> u8 {
        if ch.is_whitespace() {
            0
        } else if ch.is_alphanumeric() || ch == '_' {
            1
        } else {
            2
        }
    }
    let pos = pos.min(text.len());
    let before = text[..pos].chars().next_back();
    let after = text[pos..].chars().next();
    let class = match before.map(char_class) {
        Some(0) | None => match after.map(char_class) {
            Some(c) if c != 0 => c,
            Some(_) => 0,
            None => return pos..pos,
        },
        Some(c) => c,
    };
    let mut start = pos;
    let mut end = pos;
    while let Some(ch) = text[..start].chars().next_back() {
        if char_class(ch) != class {
            break;
        }
        start -= ch.len_utf8();
    }
    while let Some(ch) = text[end..].chars().next() {
        if char_class(ch) != class {
            break;
        }
        end += ch.len_utf8();
    }
    start..end
}

/// 处理可选段落的鼠标/键盘选择与复制。放在画布创建之后调用。
pub(super) fn interact(ui: &mut Ui<'_>, body: &Response, layout: &Layout, hash: u64) {
    let id = body.id();
    let rect = body.rect();
    let pointer = ui.pointer();
    let (pressed, down, released, copy, select_all) = {
        let input = ui.input();
        (
            input.pressed,
            input.down,
            input.released,
            input.keys.contains(&Key::Copy),
            input.keys.contains(&Key::SelectAll),
        )
    };
    let local = pointer.map(|(x, y)| (x - rect.x, y - rect.y));
    let inside = pointer.is_some_and(|(x, y)| rect.contains(x, y));
    let on_link = local.is_some_and(|(x, y)| layout.link_at(x, y).is_some());

    // 按在选区外（别的段落/按钮/空白）→ 清除全局选区；所有可见段落都会执行，幂等。
    if pressed && let Some((px, py)) = pointer {
        SELECTION.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.as_ref().is_some_and(|sel| !sel.rect.contains(px, py)) {
                *slot = None;
            }
        });
    }

    let mut changed = false;
    if pressed
        && inside
        && !on_link
        && let Some((lx, ly)) = local
    {
        let at = layout.hit(ui.font_system(), lx, ly);
        ui.clear_focus();
        SELECTION.with(|cell| {
            *cell.borrow_mut() = Some(Selection {
                owner: id,
                anchor: at,
                focus: at,
                dragging: true,
                hash,
                rect,
                len: layout.text.len(),
            });
        });
        changed = true;
    }

    if body.clicked() && inside && !on_link {
        let count = body.clicks();
        if let Some((lx, ly)) = local {
            let at = layout.hit(ui.font_system(), lx, ly);
            let range = if count >= 3 {
                Some(0..layout.text.len())
            } else if count == 2 {
                Some(word_range(&layout.text, at))
            } else {
                None
            };
            if let Some(range) = range {
                SELECTION.with(|cell| {
                    if let Some(sel) = cell.borrow_mut().as_mut()
                        && sel.owner == id
                    {
                        sel.anchor = range.start;
                        sel.focus = range.end;
                        sel.dragging = false;
                        sel.hash = hash;
                        sel.rect = rect;
                        sel.len = layout.text.len();
                    }
                });
                changed = true;
            }
        }
    }

    if down {
        let active = SELECTION.with(|cell| {
            cell.borrow()
                .as_ref()
                .is_some_and(|sel| sel.dragging && sel.owner == id && sel.hash == hash)
        });
        if active && let Some((lx, ly)) = local {
            let at = layout.hit(ui.font_system(), lx, ly);
            SELECTION.with(|cell| {
                if let Some(sel) = cell.borrow_mut().as_mut()
                    && sel.owner == id
                    && sel.focus != at
                {
                    sel.focus = at;
                    sel.rect = rect;
                    changed = true;
                }
            });
        }
    }

    if released {
        SELECTION.with(|cell| {
            if let Some(sel) = cell.borrow_mut().as_mut()
                && sel.owner == id
            {
                sel.dragging = false;
            }
        });
    }

    let owner = SELECTION.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|sel| sel.owner == id && sel.hash == hash)
    });
    if select_all && (inside || owner) {
        SELECTION.with(|cell| {
            let mut slot = cell.borrow_mut();
            match slot.as_mut() {
                Some(sel) if sel.owner == id || inside => {
                    sel.owner = id;
                    sel.anchor = 0;
                    sel.focus = layout.text.len();
                    sel.dragging = false;
                    sel.hash = hash;
                    sel.rect = rect;
                    sel.len = layout.text.len();
                    changed = true;
                }
                Some(_) => {}
                // 未点击过任何段落（全局还没有选区）时指针在段内按 Ctrl+A 也应全选。
                None if inside => {
                    *slot = Some(Selection {
                        owner: id,
                        anchor: 0,
                        focus: layout.text.len(),
                        dragging: false,
                        hash,
                        rect,
                        len: layout.text.len(),
                    });
                    changed = true;
                }
                None => {}
            }
        });
    }
    if copy {
        let selected = SELECTION.with(|cell| {
            let slot = cell.borrow();
            let sel = slot.as_ref()?;
            if sel.owner != id || sel.hash != hash {
                return None;
            }
            let range = clamp_range(sel.anchor, sel.focus, sel.len);
            (range.start < range.end).then(|| layout.text[range].to_string())
        });
        if let Some(text) = selected {
            ui.copy_text(text);
        }
    }
    if inside && !on_link {
        ui.set_cursor(CursorIcon::Text);
    }
    if changed {
        ui.request_repaint();
    }
}

//! 选区格式/链接活动态查询（Phase-13 M1c；浮动工具栏激活态用，零 UI）。
//!
//! 按 `RichDoc::editable_leaves()` 遍历与选区相交的叶，只统计可见正文 run（跳过行内对象
//! 与空白）；所有可见文本都带该标记才置真。

use std::cmp::Ordering;

use super::{DocSelection, OBJECT_CHAR, RichDoc};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionActivity {
    pub bold: bool,
    pub italic: bool,
    pub delete: bool,
    pub highlight: bool,
    pub code: bool,
    pub link: bool,
}

/// 选区五项格式与链接的激活态（空选区/无非空可见文本全假）。
pub fn selection_activity(doc: &RichDoc, selection: &DocSelection) -> SelectionActivity {
    let mut out = SelectionActivity::default();
    if selection.is_empty() || doc.blocks.is_empty() {
        return out;
    }
    let (sel_start, sel_end) = doc.ordered_selection(selection);
    let mut any = [false; 6];
    let mut all = [true; 6];
    for (leaf_start, leaf_end) in doc.editable_leaves() {
        if doc.cmp_pos(&leaf_end, &sel_start) == Ordering::Less
            || doc.cmp_pos(&leaf_start, &sel_end) == Ordering::Greater
        {
            continue;
        }
        let Some(text) = doc.text_at(&leaf_start) else {
            continue;
        };
        let len = text.text.len();
        let lo = if doc.cmp_pos(&leaf_start, &sel_start) == Ordering::Less {
            sel_start.offset.min(len)
        } else {
            0
        };
        let hi = if doc.cmp_pos(&leaf_end, &sel_end) == Ordering::Greater {
            sel_end.offset.min(len)
        } else {
            len
        };
        if lo >= hi || hi > len {
            continue;
        }
        for run in &text.runs {
            if run.marks.inline.is_some() {
                continue;
            }
            let from = lo.max(run.range.start);
            let to = hi.min(run.range.end);
            if from >= to {
                continue;
            }
            let visible = text.text.get(from..to).is_some_and(|slice| {
                slice
                    .chars()
                    .any(|ch| !ch.is_whitespace() && ch != OBJECT_CHAR)
            });
            if !visible {
                continue;
            }
            let flags = [
                run.marks.bold,
                run.marks.italic,
                run.marks.delete,
                run.marks.highlight,
                run.marks.code,
                run.marks.link.is_some(),
            ];
            for (index, flag) in flags.into_iter().enumerate() {
                any[index] = true;
                if !flag {
                    all[index] = false;
                }
            }
        }
    }
    let on = |index: usize| any[index] && all[index];
    out.bold = on(0);
    out.italic = on(1);
    out.delete = on(2);
    out.highlight = on(3);
    out.code = on(4);
    out.link = on(5);
    out
}

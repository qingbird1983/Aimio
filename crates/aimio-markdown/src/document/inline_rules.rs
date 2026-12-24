//! 行内输入辅助（Phase-20 M1）：键入单个 ASCII 字符时的纯函数规则规划。
//!
//! 四类规则按顺序尝试（命中即返回单个 `EditPlan`，`EditKind::Typing` 与键入同分组）：
//! 1. 行内定界符自动转换：`**粗**` / `*斜*` / `_斜_` / `__粗__` / `~~删~~` / `==高亮==` / `` `代码` ``；
//!    转换后后续键入回到转换前有效样式（退出新格式，Q-199）；
//! 2. 智能标点：`--` → `—`、`...` → `…`（不做引号转换）；
//! 3. 自动配对：`(` `[` `"` `'` 补闭合或包裹选区；
//! 4. 闭字符跳过：光标紧贴同类闭字符时键入它只移光标（type-over，Q-199）。
//!
//! 代码块内只允许括号/引号配对；源码框不走本入口（app 源文本路径）；全角/多字符不参与
//! （调用方只对单个 ASCII 传这里）。

use std::ops::Range;

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, leaf_block_ref};
use crate::document::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InlineMark {
    Bold,
    Italic,
    Delete,
    Highlight,
    Code,
}

fn mark_set(marks: &mut Marks, mark: InlineMark) {
    match mark {
        InlineMark::Bold => marks.bold = true,
        InlineMark::Italic => marks.italic = true,
        InlineMark::Delete => marks.delete = true,
        InlineMark::Highlight => marks.highlight = true,
        InlineMark::Code => marks.code = true,
    }
}

fn is_code_leaf(doc: &RichDoc, pos: &DocPos) -> bool {
    leaf_block_ref(doc, pos).is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
}

/// 外侧边界：行首/行尾、空白、标点、中文允许；紧贴 ASCII 字母或数字拒绝（防 `a*b*c`/`2*3*4`）。
fn outer_boundary_ok(ch: Option<char>) -> bool {
    match ch {
        None => true,
        Some(c) => !c.is_ascii_alphanumeric(),
    }
}

/// 定界符转换匹配结果（开/闭定界符为「已插入触发字符」坐标系；content 为原文本坐标系，
/// 两者在插入点之前偏移一致）。
struct DelimiterMatch {
    open: Range<usize>,
    content: Range<usize>,
    close: Range<usize>,
    mark: InlineMark,
}

fn valid_content(content: &str, delim: char) -> bool {
    if content.is_empty()
        || content.contains(OBJECT_CHAR)
        || content.contains('\n')
        || content.contains('\r')
        || content.contains(delim)
    {
        return false;
    }
    let trimmed = content.trim();
    trimmed.len() == content.len()
}

/// 双字符定界符（`**`/`__`/`~~`/`==`）：已有前半 + 新键入等于闭定界符。
fn match_doubled(
    text: &str,
    offset: usize,
    ch: char,
    needle: &str,
    mark: InlineMark,
) -> Option<DelimiterMatch> {
    // 闭定界符 = 原文本 [offset-1..offset] 的已键入字符 + 新键入的 ch。
    let close_start = offset.checked_sub(ch.len_utf8())?;
    if !text[..offset].ends_with(ch) {
        return None;
    }
    let head = &text[..close_start];
    let open_start = head.rfind(needle)?;
    let open_end = open_start + needle.len();
    if open_end >= close_start {
        return None;
    }
    let delim = needle.chars().next()?;
    let before_open = text[..open_start].chars().next_back();
    // 开定界符不能是更长连续字符的一部分，也不能被反斜杠转义。
    if before_open == Some(delim) || before_open == Some('\\') {
        return None;
    }
    if !outer_boundary_ok(before_open) {
        return None;
    }
    let after_close = text[offset..].chars().next();
    if after_close == Some(delim) || !outer_boundary_ok(after_close) {
        return None;
    }
    if !valid_content(&text[open_end..close_start], delim) {
        return None;
    }
    Some(DelimiterMatch {
        open: open_start..open_end,
        content: open_end..close_start,
        close: close_start..offset + ch.len_utf8(),
        mark,
    })
}

/// 单字符定界符（`*`/`_`/`` ` ``）：新键入字符自身即闭定界符。
fn match_single(
    text: &str,
    offset: usize,
    ch: char,
    mark: InlineMark,
    require_boundary: bool,
) -> Option<DelimiterMatch> {
    let close_start = offset;
    let head = &text[..close_start];
    // 紧贴同字符（`**`/`__` 等）由双字符规则处理或拒绝。
    if head.ends_with(ch) {
        return None;
    }
    let open_start = head.rfind(ch)?;
    let open_end = open_start + ch.len_utf8();
    if open_end >= close_start {
        return None;
    }
    let before_open = text[..open_start].chars().next_back();
    if before_open == Some('\\') {
        return None;
    }
    let after_close = text[offset..].chars().next();
    if require_boundary {
        if before_open == Some(ch) || !outer_boundary_ok(before_open) {
            return None;
        }
        if !outer_boundary_ok(after_close) {
            return None;
        }
    } else if after_close == Some(ch) {
        return None;
    }
    if !valid_content(&text[open_end..close_start], ch) {
        return None;
    }
    Some(DelimiterMatch {
        open: open_start..open_end,
        content: open_end..close_start,
        close: close_start..offset + ch.len_utf8(),
        mark,
    })
}

fn find_delimiter(text: &str, offset: usize, ch: char) -> Option<DelimiterMatch> {
    match ch {
        '*' => match_doubled(text, offset, ch, "**", InlineMark::Bold)
            .or_else(|| match_single(text, offset, ch, InlineMark::Italic, true)),
        '_' => match_doubled(text, offset, ch, "__", InlineMark::Bold)
            .or_else(|| match_single(text, offset, ch, InlineMark::Italic, true)),
        '~' => match_doubled(text, offset, ch, "~~", InlineMark::Delete),
        '=' => match_doubled(text, offset, ch, "==", InlineMark::Highlight),
        '`' => match_single(text, offset, ch, InlineMark::Code, false),
        _ => None,
    }
}

fn try_delimiter(
    doc: &RichDoc,
    caret: &DocPos,
    ch: char,
    marks: &Marks,
) -> Result<Option<(EditPlan, SmartRollback)>, EditError> {
    if !matches!(ch, '*' | '_' | '~' | '=' | '`') {
        return Ok(None);
    }
    let Some(text) = doc.text_at(caret) else {
        return Ok(None);
    };
    let offset = caret.offset;
    if offset > text.text.len() || !text.text.is_char_boundary(offset) {
        return Ok(None);
    }
    let Some(found) = find_delimiter(&text.text, offset, ch) else {
        return Ok(None);
    };
    let content_len = found.content.len();
    let open_start = found.open.start;
    let literal = format!("{}{}", &text.text[open_start..offset], ch);
    let mut work = doc.clone();
    let Some(work_text) = work.text_at_mut(caret) else {
        return Ok(None);
    };
    work_text.insert_text(offset, &ch.to_string(), marks.clone());
    work_text.delete_range(found.close);
    work_text.delete_range(found.open);
    let content = open_start..open_start + content_len;
    let mark = found.mark;
    work_text.edit_text_marks(content, |marks| mark_set(marks, mark));
    let new_caret = open_start + content_len;
    let selection_after = DocSelection::caret(DocPos {
        offset: new_caret,
        ..caret.clone()
    });
    let plan = finish_plan(doc, work, EditKind::Typing, selection_after)?;
    let rollback = SmartRollback {
        block: caret.block,
        path: caret.path.clone(),
        range: open_start..open_start + content_len,
        literal,
        caret_after: new_caret,
        marks: marks.clone(),
    };
    Ok(Some((plan, rollback)))
}

fn try_smart_punctuation(
    doc: &RichDoc,
    caret: &DocPos,
    ch: char,
    marks: &Marks,
) -> Result<Option<(EditPlan, SmartRollback)>, EditError> {
    if !matches!(ch, '-' | '.') {
        return Ok(None);
    }
    let Some(text) = doc.text_at(caret) else {
        return Ok(None);
    };
    let offset = caret.offset;
    if offset > text.text.len() || !text.text.is_char_boundary(offset) {
        return Ok(None);
    }
    let before = &text.text[..offset];
    let (range, replacement, literal) = match ch {
        '-' => {
            if !before.ends_with('-') {
                return Ok(None);
            }
            let dash_start = before.len() - 1;
            let prev = before[..dash_start].chars().next_back();
            // 行首/空白后的 `--` 保留（不抢 `---` 分隔线输入）；连续 `--` 只在第三个别触发。
            if matches!(prev, None | Some('-')) || prev.is_some_and(char::is_whitespace) {
                return Ok(None);
            }
            (dash_start..offset, "—", "--")
        }
        '.' => {
            if !before.ends_with("..") {
                return Ok(None);
            }
            let start = before.len() - 2;
            if before[..start].ends_with('.') {
                return Ok(None);
            }
            (start..offset, "…", "...")
        }
        _ => return Ok(None),
    };
    let mut work = doc.clone();
    let Some(work_text) = work.text_at_mut(caret) else {
        return Ok(None);
    };
    work_text.replace_range(range.clone(), replacement, marks.clone());
    let new_caret = range.start + replacement.len();
    let selection_after = DocSelection::caret(DocPos {
        offset: new_caret,
        ..caret.clone()
    });
    let plan = finish_plan(doc, work, EditKind::Typing, selection_after)?;
    let rollback = SmartRollback {
        block: caret.block,
        path: caret.path.clone(),
        range: range.start..new_caret,
        literal: literal.to_owned(),
        caret_after: new_caret,
        marks: marks.clone(),
    };
    Ok(Some((plan, rollback)))
}

fn is_closer(ch: char) -> bool {
    matches!(ch, ')' | ']' | '"' | '\'')
}

/// 光标紧贴同类闭字符时键入它：只移过已有闭字符，不插入新字符（不占撤销步）。
///
/// 文档未变，返回目标选区而不是事务计划：此前 `finish_plan(doc, doc.clone(), …)`
/// 每次键入深克隆整篇 `RichDoc`（100k 文档几百 KB/次键入），代价与效果不成比例
/// （审计 35·19）。
fn try_skip_closer(
    doc: &RichDoc,
    selection: &DocSelection,
    start: &DocPos,
    ch: char,
) -> Result<Option<DocSelection>, EditError> {
    if !selection.is_empty() || !is_closer(ch) {
        return Ok(None);
    }
    let Some(text) = doc.text_at(start) else {
        return Ok(None);
    };
    let offset = start.offset;
    if offset > text.text.len()
        || !text.text.is_char_boundary(offset)
        || !text.text[offset..].starts_with(ch)
    {
        return Ok(None);
    }
    Ok(Some(DocSelection::caret(DocPos {
        offset: offset + ch.len_utf8(),
        ..start.clone()
    })))
}

pub(crate) fn closing_for(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '"' => Some('"'),
        '\'' => Some('\''),
        _ => None,
    }
}

fn bracket_pair_end(text: &str, offset: usize, open: char, close: char) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    let mut open_idx = None;
    for (index, ch) in text[..offset].char_indices().rev() {
        if ch == close {
            depth += 1;
        } else if ch == open {
            if depth == 0 {
                open_idx = Some(index);
                break;
            }
            depth -= 1;
        }
    }
    let start = open_idx?;
    let mut depth = 0usize;
    for (rel, ch) in text[start..].char_indices() {
        let index = start + rel;
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return (index >= offset).then_some((start, index + ch.len_utf8()));
            }
        }
    }
    None
}

fn escaped_at(text: &str, index: usize) -> bool {
    let before = &text[..index];
    before.chars().rev().take_while(|&ch| ch == '\\').count() % 2 == 1
}

fn quote_pair_end(text: &str, offset: usize, quote: char) -> Option<(usize, usize)> {
    let mut open_idx = None;
    let mut depth = 0usize;
    for (index, ch) in text[..offset].char_indices() {
        if ch == quote && !escaped_at(text, index) {
            if depth == 0 {
                open_idx = Some(index);
                depth = 1;
            } else {
                open_idx = None;
                depth = 0;
            }
        }
    }
    let start = open_idx?;
    for (rel, ch) in text[offset..].char_indices() {
        let index = offset + rel;
        if ch == quote && !escaped_at(text, index) {
            return Some((start, index + ch.len_utf8()));
        }
    }
    None
}

/// 光标被配对包围时返回跳出配对后的偏移（Tab 跳出配对）。
pub(crate) fn enclosing_pair_end(text: &str, offset: usize) -> Option<usize> {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return None;
    }
    let mut best: Option<(usize, usize)> = None;
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let Some((start, end)) = bracket_pair_end(text, offset, open, close)
            && best.is_none_or(|(best_start, _)| start > best_start)
        {
            best = Some((start, end));
        }
    }
    for quote in ['"', '\''] {
        if let Some((start, end)) = quote_pair_end(text, offset, quote)
            && best.is_none_or(|(best_start, _)| start > best_start)
        {
            best = Some((start, end));
        }
    }
    best.map(|(_, end)| end)
}

fn try_auto_pair(
    doc: &RichDoc,
    selection: &DocSelection,
    start: &DocPos,
    end: &DocPos,
    ch: char,
    marks: &Marks,
) -> Result<Option<EditPlan>, EditError> {
    let Some(close) = closing_for(ch) else {
        return Ok(None);
    };
    if selection.is_empty() {
        let Some(text) = doc.text_at(start) else {
            return Ok(None);
        };
        let offset = start.offset;
        if offset > text.text.len() || !text.text.is_char_boundary(offset) {
            return Ok(None);
        }
        if let Some(next) = text.text[offset..].chars().next()
            && (next.is_ascii_alphanumeric() || next == '_' || next == close)
        {
            return Ok(None);
        }
        let mut work = doc.clone();
        let Some(work_text) = work.text_at_mut(start) else {
            return Ok(None);
        };
        let pair: String = [ch, close].iter().collect();
        work_text.insert_text(offset, &pair, marks.clone());
        let caret = offset + ch.len_utf8();
        let selection_after = DocSelection::caret(DocPos {
            offset: caret,
            ..start.clone()
        });
        return Ok(Some(finish_plan(
            doc,
            work,
            EditKind::Typing,
            selection_after,
        )?));
    }
    // 有选区：同叶内把选区包进开/闭字符（保留选区文本与样式），光标落闭字符之后。
    if start.block != end.block || start.path != end.path {
        return Ok(None);
    }
    let Some(text) = doc.text_at(start) else {
        return Ok(None);
    };
    let open_len = ch.len_utf8();
    let close_len = close.len_utf8();
    let start_offset = start.offset;
    let end_offset = end.offset;
    if start_offset > end_offset
        || end_offset > text.text.len()
        || !text.text.is_char_boundary(start_offset)
        || !text.text.is_char_boundary(end_offset)
    {
        return Ok(None);
    }
    let mut work = doc.clone();
    let Some(work_text) = work.text_at_mut(start) else {
        return Ok(None);
    };
    work_text.insert_text(end_offset, &close.to_string(), marks.clone());
    work_text.insert_text(start_offset, &ch.to_string(), marks.clone());
    let caret = end_offset + open_len + close_len;
    let selection_after = DocSelection::caret(DocPos {
        offset: caret,
        ..start.clone()
    });
    Ok(Some(finish_plan(
        doc,
        work,
        EditKind::Typing,
        selection_after,
    )?))
}

/// 智能输入回退记录：转换后紧接着一次 Backspace 还原为字面原文。
#[derive(Clone, Debug)]
pub struct SmartRollback {
    pub block: BlockId,
    pub path: PlacePath,
    /// 转换后落在文档里的替换区间。
    pub range: Range<usize>,
    pub literal: String,
    /// 转换后的光标位置（回退要求光标仍在此处）。
    pub caret_after: usize,
    pub marks: Marks,
}

/// 输入辅助命中结果：要么应用单事务计划，要么只移动选区（文档未变）。
pub enum InputAssistHit {
    /// 单事务计划 + 定界符转换后的退出样式与字面回退记录（`EditPlan` 含整篇文档，装箱）。
    Plan {
        plan: Box<EditPlan>,
        /// 定界符转换后退出新格式：后续键入按转换前的有效样式（`None` 表示沿用继承）。
        exit_marks: Option<Marks>,
        /// 定界符转换/智能标点命中后的字面回退记录（紧接 Backspace 还原；装箱）。
        rollback: Option<Box<SmartRollback>>,
    },
    /// 文档未变、只移动选区（type-over 闭字符跳过；不产生撤销步、不克隆整篇）。
    Selection(DocSelection),
}

impl InputAssistHit {
    fn plain(plan: EditPlan) -> Self {
        Self::Plan {
            plan: Box::new(plan),
            exit_marks: None,
            rollback: None,
        }
    }
}

/// 对刚键入的单个 ASCII 字符应用行内输入辅助（Phase-20 M1 / Q-199 退出机制）。
///
/// 返回 `Ok(Some(hit))` 表示命中规则并应整体应用该单事务计划；`Ok(None)` 表示走普通键入。
/// `marks` 为新键入/配对字符的文本样式（与普通键入的样式继承一致）。
pub fn apply_input_assist(
    doc: &RichDoc,
    selection: &DocSelection,
    ch: char,
    marks: &Marks,
) -> Result<Option<InputAssistHit>, EditError> {
    if doc.blocks.is_empty() || !ch.is_ascii() {
        return Ok(None);
    }
    let (start, end) = doc.ordered_selection(selection);
    let code = is_code_leaf(doc, &start);
    if selection.is_empty() && !code {
        if let Some((plan, rollback)) = try_delimiter(doc, &start, ch, marks)? {
            return Ok(Some(InputAssistHit::Plan {
                plan: Box::new(plan),
                exit_marks: Some(marks.clone()),
                rollback: Some(Box::new(rollback)),
            }));
        }
        if let Some((plan, rollback)) = try_smart_punctuation(doc, &start, ch, marks)? {
            return Ok(Some(InputAssistHit::Plan {
                plan: Box::new(plan),
                exit_marks: None,
                rollback: Some(Box::new(rollback)),
            }));
        }
    }
    if let Some(selection_after) = try_skip_closer(doc, selection, &start, ch)? {
        return Ok(Some(InputAssistHit::Selection(selection_after)));
    }
    Ok(try_auto_pair(doc, selection, &start, &end, ch, marks)?.map(InputAssistHit::plain))
}

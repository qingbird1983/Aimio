//! 块级 Markdown 输入规则检测（Phase-11 §4.3）：顶层 plain 段落前导标记 + 全角映射。
//! 纯查询；命中后由调用方以 `apply_block_rule`（清理 marker + 转换一步事务）应用。

use std::ops::Range;

use crate::document::convert::{BlockTarget, ConvertOptions, InsertBlock};
use crate::document::edit::EditError;
use crate::document::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleTrigger {
    /// 字符输入（行首标记 + 空格/全角空格）后检测。
    Type,
    /// Enter 触发（整段围栏代码/分隔线）。
    Enter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockRule {
    pub target: BlockTarget,
    /// 待移除的当前叶字节范围（含行首空格前缀；全角按原文字节偏移）。
    pub marker: Range<usize>,
    pub trigger: RuleTrigger,
    pub ordered_start: Option<u32>,
    pub task_checked: Option<bool>,
    pub code_lang: Option<String>,
}

impl BlockRule {
    /// 以光标所在叶为基准构造 marker 清理选区（同一块/path，起止偏移取 marker 范围）。
    pub fn cleanup_selection(&self, caret: &DocPos) -> DocSelection {
        DocSelection::new(
            DocPos {
                offset: self.marker.start,
                ..caret.clone()
            },
            DocPos {
                offset: self.marker.end,
                ..caret.clone()
            },
        )
    }
}

fn map_fullwidth(ch: char) -> Option<char> {
    match ch {
        '＃' => Some('#'),
        '＞' => Some('>'),
        '－' | '—' => Some('-'),
        '＊' => Some('*'),
        '＋' => Some('+'),
        '．' | '。' => Some('.'),
        '）' => Some(')'),
        '［' | '【' => Some('['),
        '］' | '】' => Some(']'),
        '　' => Some(' '),
        '０'..='９' => char::from_u32('0' as u32 + (ch as u32 - '０' as u32)),
        _ => None,
    }
}

fn normalized_chars(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut chars = Vec::new();
    let mut offsets = Vec::new();
    for (start, ch) in text.char_indices() {
        offsets.push(start);
        chars.push(map_fullwidth(ch).unwrap_or(ch));
    }
    offsets.push(text.len());
    (chars, offsets)
}

fn marker_is_plain(rich: &RichText, range: &Range<usize>) -> bool {
    if range.start >= range.end {
        return true;
    }
    rich.runs
        .iter()
        .filter(|run| run.range.end > range.start && run.range.start < range.end)
        .all(|run| run.marks.is_plain())
}

fn starts_with_chars(chars: &[char], pattern: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    chars.len() >= pat.len() && chars[..pat.len()] == pat[..]
}

fn match_task(rest: &[char]) -> Option<(usize, bool)> {
    let bullet = if starts_with_chars(rest, "- ")
        || starts_with_chars(rest, "* ")
        || starts_with_chars(rest, "+ ")
    {
        2
    } else {
        0
    };
    let tail = rest.get(bullet..)?;
    if tail.len() < 4 || tail[0] != '[' || tail[2] != ']' || tail[3] != ' ' {
        return None;
    }
    let checked = match tail[1] {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    Some((bullet + 4, checked))
}

/// 检测当前顶层 plain 段落光标处是否触发块级输入规则。
pub fn detect_block_rule(doc: &RichDoc, caret: &DocPos) -> Option<BlockRule> {
    if doc.blocks.is_empty() || caret.path != PlacePath::Text {
        return None;
    }
    let top_index = doc.top_index(caret.block)?;
    let block = &doc.blocks[top_index];
    if !matches!(block.kind, BlockKind::Paragraph)
        || !block.children.is_empty()
        || block.text.text.is_empty()
        || block.text.text.contains(OBJECT_CHAR)
    {
        return None;
    }
    let text = &block.text;
    let (chars, offsets) = normalized_chars(&text.text);
    let lead = chars.iter().take_while(|&&ch| ch == ' ').count();
    if lead > 3 {
        return None;
    }

    // 前缀规则：标记必须位于行首（允许 0~3 空格前缀），光标紧跟标记之后（刚键入空格/全角空格）。
    let rest = chars.get(lead..).unwrap_or(&[]);
    let prefix = (|| -> Option<(BlockTarget, usize, Option<u32>, Option<bool>)> {
        if let Some((consumed, checked)) = match_task(rest) {
            return Some((BlockTarget::TaskList, consumed, None, Some(checked)));
        }
        let hashes = rest.iter().take_while(|&&ch| ch == '#').count();
        if (1..=6).contains(&hashes) && rest.get(hashes) == Some(&' ') {
            return Some((BlockTarget::Heading(hashes as u8), hashes + 1, None, None));
        }
        let digits = rest.iter().take_while(|ch| ch.is_ascii_digit()).count();
        if (1..=6).contains(&digits)
            && matches!(rest.get(digits), Some('.' | ')'))
            && rest.get(digits + 1) == Some(&' ')
        {
            let value: String = rest[..digits].iter().collect();
            if let Ok(number) = value.parse::<u32>() {
                return Some((BlockTarget::OrderedList, digits + 2, Some(number), None));
            }
        }
        if starts_with_chars(rest, "> ") {
            return Some((BlockTarget::Blockquote, 2, None, None));
        }
        if starts_with_chars(rest, "- ")
            || starts_with_chars(rest, "* ")
            || starts_with_chars(rest, "+ ")
        {
            return Some((BlockTarget::BulletList, 2, None, None));
        }
        None
    })();
    if let Some((target, consumed, ordered_start, task_checked)) = prefix {
        let marker_chars = lead + consumed;
        let marker_end = *offsets.get(marker_chars)?;
        if caret.offset != marker_end || !marker_is_plain(text, &(0..marker_end)) {
            return None;
        }
        return Some(BlockRule {
            target,
            marker: 0..marker_end,
            trigger: RuleTrigger::Type,
            ordered_start,
            task_checked,
            code_lang: None,
        });
    }

    // 整段规则：仅在光标位于段落末尾时由 Enter 触发。
    if caret.offset != text.text.len() {
        return None;
    }
    let trailing = chars.iter().rev().take_while(|&&ch| ch == ' ').count();
    let core_end = chars.len().saturating_sub(trailing).max(lead);
    let core: Vec<char> = chars.get(lead..core_end)?.to_vec();
    let core_str: String = core.iter().collect();
    if let Some(rest) = core_str.strip_prefix("```")
        && rest
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '_'))
    {
        let marker = 0..text.text.len();
        if !marker_is_plain(text, &marker) {
            return None;
        }
        return Some(BlockRule {
            target: BlockTarget::CodeBlock,
            marker,
            trigger: RuleTrigger::Enter,
            ordered_start: None,
            task_checked: None,
            code_lang: (!rest.is_empty()).then(|| rest.to_owned()),
        });
    }
    let symbols: Vec<char> = core.iter().copied().filter(|&ch| ch != ' ').collect();
    if symbols.len() >= 3
        && matches!(symbols[0], '-' | '_' | '*')
        && symbols.iter().all(|&ch| ch == symbols[0])
        && top_index != 0
    {
        let marker = 0..text.text.len();
        if marker_is_plain(text, &marker) {
            return Some(BlockRule {
                target: BlockTarget::ThematicBreak,
                marker,
                trigger: RuleTrigger::Enter,
                ordered_start: None,
                task_checked: None,
                code_lang: None,
            });
        }
    }
    None
}

/// 应用输入规则：清理 marker 并完成转换/插入（单个 `EditKind::Structure` 事务）。
pub fn apply_block_rule(
    doc: &RichDoc,
    selection: &DocSelection,
    caret: &DocPos,
    rule: &BlockRule,
) -> Result<crate::document::edit::EditPlan, EditError> {
    let cleanup = rule.cleanup_selection(caret);
    if matches!(rule.target, BlockTarget::ThematicBreak) {
        crate::document::convert::insert_block(
            doc,
            selection,
            Some(cleanup),
            InsertBlock::ThematicBreak,
        )
    } else {
        crate::document::convert::set_block_kind_with(
            doc,
            selection,
            Some(cleanup),
            rule.target,
            ConvertOptions {
                ordered_start: rule.ordered_start,
                task_checked: rule.task_checked,
                code_lang: rule.code_lang.clone(),
            },
        )
    }
}

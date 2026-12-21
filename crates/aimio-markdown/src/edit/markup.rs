//! 编辑显示态 Markdown 标记投影（Phase-12 M4c-1）：由 `DisplayBlock` 的块类型与行内 runs
//! 合成规范标记（标题 `#` 前缀 + 样式/链接开闭标记），以次要色插入展示文本；标记字符没有
//! 模型位置，不修改 `DisplayBlock.text` 与模型偏移。展示文本/偏移换算集中在本模块，
//! 光标、命中、选区与查找高亮只经本模块的映射函数进出。

use std::ops::Range;

use crate::document::{LinkTarget, Marks};

use super::display::{DisplayBlock, DisplayKind, MarkupPiece};
use super::inline::StyleSpan;

/// 行内样式状态（相邻 run diff 后生成最少开闭标记；链接目标变化单独开关）。
#[derive(Clone, Default, PartialEq)]
struct RunState {
    bold: bool,
    italic: bool,
    delete: bool,
    highlight: bool,
    code: bool,
    link: Option<LinkTarget>,
}

impl RunState {
    fn from_marks(marks: &Marks) -> Self {
        Self {
            bold: marks.bold,
            italic: marks.italic,
            delete: marks.delete,
            highlight: marks.highlight,
            code: marks.code,
            link: marks.link.clone(),
        }
    }
}

fn close_link(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Inline { url, .. } => format!("]({url})"),
        LinkTarget::Ref { identifier, .. } => format!("][{identifier}]"),
    }
}

fn push_piece(out: &mut Vec<MarkupPiece>, at: usize, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.at == at
    {
        last.text.push_str(text);
    } else {
        out.push(MarkupPiece {
            at,
            text: text.to_owned(),
        });
    }
}

/// 同一插入点先关旧标记再开新标记（顺序与渲染属性无关；`[` 在样式外、`](url)` 在样式后）。
fn transition(out: &mut Vec<MarkupPiece>, at: usize, prev: &RunState, cur: &RunState) {
    if prev.code && !cur.code {
        push_piece(out, at, "`");
    }
    if prev.highlight && !cur.highlight {
        push_piece(out, at, "==");
    }
    if prev.delete && !cur.delete {
        push_piece(out, at, "~~");
    }
    if prev.italic && !cur.italic {
        push_piece(out, at, "*");
    }
    if prev.bold && !cur.bold {
        push_piece(out, at, "**");
    }
    if prev.link != cur.link
        && let Some(link) = &prev.link
    {
        let close = close_link(link);
        push_piece(out, at, &close);
    }
    if prev.link != cur.link && cur.link.is_some() {
        push_piece(out, at, "[");
    }
    if !prev.bold && cur.bold {
        push_piece(out, at, "**");
    }
    if !prev.italic && cur.italic {
        push_piece(out, at, "*");
    }
    if !prev.delete && cur.delete {
        push_piece(out, at, "~~");
    }
    if !prev.highlight && cur.highlight {
        push_piece(out, at, "==");
    }
    if !prev.code && cur.code {
        push_piece(out, at, "`");
    }
}

/// 由展示项合成规范标记片段（按模型字节偏移升序；同偏移合并）。
pub(super) fn build(block: &DisplayBlock) -> Vec<MarkupPiece> {
    let mut out = Vec::new();
    // 仅行内文本叶合成标记；代码卡/源码框/分隔线已有专属显示态，不叠加行内标记。
    if !matches!(
        block.kind,
        DisplayKind::Paragraph
            | DisplayKind::Heading(_)
            | DisplayKind::TableCell
            | DisplayKind::CalloutHead
            | DisplayKind::FootnoteHead
            | DisplayKind::Frontmatter
            | DisplayKind::Raw
    ) {
        return out;
    }
    // 独占图片段落的模型文本是 alt（由图片题注渲染），不叠加行内标记。
    if block.kind == DisplayKind::Paragraph && block.image.is_some() {
        return out;
    }
    if let DisplayKind::Heading(level) = block.kind {
        let level = level.clamp(1, 6) as usize;
        push_piece(&mut out, 0, &format!("{} ", "#".repeat(level)));
    }
    let len = block.text.len();
    let mut state = RunState::default();
    let mut cursor = 0usize;
    for run in &block.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            let next = RunState::default();
            if next != state {
                transition(&mut out, cursor, &state, &next);
                state = next;
            }
            cursor = start;
        }
        if end > start {
            let next = RunState::from_marks(&run.marks);
            if next != state {
                transition(&mut out, cursor, &state, &next);
                state = next;
            }
            cursor = end;
        }
    }
    if state != RunState::default() {
        transition(&mut out, cursor, &state, &RunState::default());
    }
    out
}

/// 用户选中的模型位置按字符显示时，模型范围起点 `start` 是否已越过该处标记
/// （`at <= offset` 的标记在光标左侧；`at == offset` 的前缀标记位于文本之前/中间）。
fn display_pos(block: &DisplayBlock, model_offset: usize, include_at: bool) -> usize {
    let model = model_offset.min(block.text.len());
    let inserted: usize = block
        .markup
        .iter()
        .filter(|piece| {
            if include_at {
                piece.at <= model
            } else {
                piece.at < model
            }
        })
        .map(|piece| piece.text.len())
        .sum();
    model + inserted
}

/// 模型偏移 → 展示偏移（光标 / 选区起点：越过该偏移处的前缀标记，落在正文前）。
pub fn display_offset(block: &DisplayBlock, shown: bool, model_offset: usize) -> usize {
    if !shown {
        return model_offset.min(block.text.len());
    }
    display_pos(block, model_offset, true)
}

/// 模型偏移 → 展示偏移（选区终点：不越过该偏移处的闭合标记）。
pub fn display_range(block: &DisplayBlock, shown: bool, range: Range<usize>) -> Range<usize> {
    if !shown {
        return range;
    }
    if range.start >= range.end {
        let at = display_offset(block, true, range.start);
        return at..at;
    }
    let start = display_offset(block, true, range.start);
    let end = display_pos(block, range.end, false).max(start);
    start..end
}

/// 展示偏移（字符边界）→ 模型偏移；落在标记字符内时归到该标记插入的模型位置。
pub fn model_offset(block: &DisplayBlock, shown: bool, display_offset: usize) -> usize {
    let text = &block.text;
    if !shown {
        return display_offset.min(text.len());
    }
    let markup = &block.markup;
    let mut disp = 0usize;
    let mut marker = 0usize;
    let mut chars = text.char_indices().peekable();
    loop {
        let at = chars.peek().map_or(text.len(), |(index, _)| *index);
        let mut mark_len = 0usize;
        while marker < markup.len() && markup[marker].at == at {
            mark_len += markup[marker].text.len();
            marker += 1;
        }
        if display_offset < disp + mark_len {
            return at;
        }
        disp += mark_len;
        let Some((_, ch)) = chars.next() else {
            return text.len();
        };
        disp += ch.len_utf8();
        if display_offset < disp {
            return at;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn marker_span(
    range: Range<usize>,
    model_at: usize,
    font: crate::scene::FontSpec,
    color: crate::scene::Color,
    own_baseline: f32,
    x_height: f32,
) -> StyleSpan {
    StyleSpan {
        range,
        model: model_at..model_at,
        font,
        color,
        bg: None,
        bg_radius: 0.0,
        pad_x: 0.0,
        strike: false,
        object: None,
        object_text: None,
        shift: 0.0,
        border: None,
        hidden: false,
        own_baseline,
        x_height,
    }
}

/// 生成展示文本与展示坐标 spans（仅 `MarkVisibility::Shown` 时调用；标记 span 用次要色）。
/// 原 spans 按标记插入点切分并平移到展示坐标，`model` 保留模型字节范围。
#[allow(clippy::too_many_arguments)]
pub(super) fn decorate(
    block: &DisplayBlock,
    spans: &[StyleSpan],
    base_font: crate::scene::FontSpec,
    muted: crate::scene::Color,
    own_baseline: f32,
    x_height: f32,
) -> (String, Vec<StyleSpan>) {
    let text = &block.text;
    if block.markup.is_empty() {
        return (text.clone(), spans.to_vec());
    }
    let mut display_text = String::with_capacity(
        text.len() + block.markup.iter().map(|p| p.text.len()).sum::<usize>(),
    );
    let mut cursor = 0usize;
    for piece in &block.markup {
        let at = piece.at.min(text.len());
        if at > cursor {
            display_text.push_str(&text[cursor..at]);
            cursor = at;
        }
        display_text.push_str(&piece.text);
    }
    if cursor < text.len() {
        display_text.push_str(&text[cursor..]);
    }

    let before = |model: usize| -> usize {
        let model = model.min(text.len());
        model
            + block
                .markup
                .iter()
                .filter(|piece| piece.at < model)
                .map(|piece| piece.text.len())
                .sum::<usize>()
    };
    let at_len = |model: usize| -> usize {
        block
            .markup
            .iter()
            .filter(|piece| piece.at == model)
            .map(|piece| piece.text.len())
            .sum()
    };

    let mut out: Vec<StyleSpan> = Vec::with_capacity(spans.len() + block.markup.len());
    let mut extra = 0usize;
    for piece in &block.markup {
        let start = piece.at.min(text.len()) + extra;
        let end = start + piece.text.len();
        extra += piece.text.len();
        out.push(marker_span(
            start..end,
            piece.at.min(text.len()),
            base_font,
            muted,
            own_baseline,
            x_height,
        ));
    }
    for span in spans {
        let start = span.range.start.min(text.len());
        let end = span.range.end.min(text.len()).max(start);
        if start == end {
            continue;
        }
        let mut bounds = vec![start];
        for piece in &block.markup {
            if piece.at > start && piece.at < end {
                bounds.push(piece.at);
            }
        }
        bounds.push(end);
        bounds.sort_unstable();
        bounds.dedup();
        for pair in bounds.windows(2) {
            let lo = pair[0];
            let hi = pair[1];
            if lo >= hi {
                continue;
            }
            let d_start = before(lo) + at_len(lo);
            let d_end = before(hi);
            if d_start >= d_end {
                continue;
            }
            let mut copy = span.clone();
            copy.range = d_start..d_end;
            copy.model = lo..hi;
            out.push(copy);
        }
    }
    out.sort_by_key(|span| span.range.start);
    (display_text, out)
}

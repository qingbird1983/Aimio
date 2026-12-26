//! 文本折行：UAX#14 断行 + 全角标点挤压 + 字素禁则（M2b 从 app `preview/inline_text/wrap.rs`
//! 迁入核心；与旧预览同一实现）。

use std::ops::Range;

use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// 与 cpui 同一 ICU 断行规则（const borrowed 字段不引入运行时初始化）。
const BREAKS: icu_segmenter::LineSegmenterBorrowed<'static> =
    LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());

/// 可挤压的全角标点（与 cpui-render `squeeze::candidate` 同范围）。
fn squeezable(c: char) -> bool {
    matches!(c as u32,
        0x2018..=0x201F | 0x3001..=0x303F | 0xFF01..=0xFF0F | 0xFF1A..=0xFF1F
        | 0xFF3B..=0xFF3D | 0xFF5B..=0xFF65)
}

const BLANK: [char; 2] = [' ', '\t'];

pub fn trim_end(text: &str, range: Range<usize>) -> Range<usize> {
    range.start..range.start + text[range].trim_end_matches(BLANK).len()
}

/// 编辑态保留行尾空白（光标随空格移动）；阅读态照旧去尾随空白。
fn trim(text: &str, range: Range<usize>, keep_trailing: bool) -> Range<usize> {
    if keep_trailing {
        range
    } else {
        trim_end(text, range)
    }
}

/// 禁则字符：不得出现在行首。
fn no_break_before(c: char) -> bool {
    matches!(c,
        ')' | ']' | '}' | '\u{00BB}' | '\u{203A}' | '\u{2019}' | '\u{201D}'
        | '\u{3001}'..='\u{3002}' | '\u{3005}'
        | '\u{3009}' | '\u{300B}' | '\u{300D}' | '\u{300F}' | '\u{3011}'
        | '\u{3015}' | '\u{3017}' | '\u{3019}' | '\u{301B}'
        | '\u{301C}' | '\u{301E}'..='\u{301F}'
        | '\u{3041}' | '\u{3043}' | '\u{3045}' | '\u{3047}' | '\u{3049}'
        | '\u{3063}' | '\u{3083}' | '\u{3085}' | '\u{3087}' | '\u{308E}'
        | '\u{3095}'..='\u{3096}' | '\u{309B}'..='\u{309E}'
        | '\u{30A1}' | '\u{30A3}' | '\u{30A5}' | '\u{30A7}' | '\u{30A9}'
        | '\u{30C3}' | '\u{30E3}' | '\u{30E5}' | '\u{30E7}' | '\u{30EE}'
        | '\u{30F5}'..='\u{30F6}' | '\u{30FB}'..='\u{30FC}'
        | '\u{30FD}'..='\u{30FE}'
        | '\u{FF01}' | '\u{FF09}' | '\u{FF0C}'..='\u{FF0E}'
        | '\u{FF1A}'..='\u{FF1B}' | '\u{FF1F}'
        | '\u{FF3D}' | '\u{FF5D}'
        | '\u{FF61}' | '\u{FF63}'..='\u{FF65}')
}

fn first_ink(text: &str, range: Range<usize>) -> Option<usize> {
    text[range.clone()]
        .grapheme_indices(true)
        .find(|(_, g)| !g.trim().is_empty())
        .map(|(at, g)| range.start + at + g.len())
}

fn break_before_marks(text: &str, least: usize, at: usize) -> usize {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    let mut cut = at;
    while cut > least && text[cut..].chars().next().is_some_and(no_break_before) {
        match cursor.prev_boundary(text, 0) {
            Ok(Some(prev)) if prev >= least => cut = prev,
            _ => break,
        }
    }
    cut
}

fn units(text: &str, base: usize) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut start = 0;
    BREAKS
        .segment_str(text)
        .filter(|&at| at > 0)
        .map(move |at| {
            let unit = base + start..base + at;
            start = at;
            unit
        })
}

/// 折行：每行 byte 范围（去尾随空白；`keep_trailing` 时保留）经 `emit` 回传。
/// `width_of(a,b)` 给 `text[a..b]` 的视觉宽度（含 run 首尾 padding 等）；
/// `first_line_width` 只收窄全文第一行（源码卡右上角浮动按钮避让），之后每行恢复 `width`。
pub fn wrap_styled(
    text: &str,
    width: f32,
    first_line_width: Option<f32>,
    width_of: &dyn Fn(usize, usize) -> f32,
    keep_trailing: bool,
    mut emit: impl FnMut(Range<usize>),
) {
    let width = width.max(1.0);
    let first_width = first_line_width.map(|value| value.max(1.0));
    let mut first = true;
    let cap = |first: bool| {
        if first {
            first_width.unwrap_or(width)
        } else {
            width
        }
    };
    let m_width = |a: usize, b: usize| width_of(a, b);
    let mut base = 0;
    for paragraph in text.split('\n') {
        let end = base + paragraph.len();
        if width_of(base, end) <= cap(first) {
            emit(trim(text, base..end, keep_trailing));
            first = false;
            base = end + 1;
            continue;
        }
        let mut start = base;
        let mut used = 0.0f32;
        let mut ink = false;
        let mut prev: Option<Range<usize>> = None;
        for unit in units(paragraph, base) {
            // 折行/宽度判定永远按阅读口径去行尾空白（预览唯一基准）；
            // `keep_trailing` 只影响 emit 出的行范围，供编辑态光标定位行尾空白。
            let trimmed = trim(text, unit.clone(), false);
            let alone = m_width(trimmed.start, trimmed.end);
            let mut visible = alone;
            let mut seam = prev
                .replace(unit.clone())
                .map_or(0.0, |prev| joint_styled(text, prev, unit.clone(), width_of));
            if ink && !trimmed.is_empty() && used + seam + visible > cap(first) {
                emit(trim(text, start..unit.start, keep_trailing));
                first = false;
                (start, used, ink, seam, visible) = (unit.start, 0.0, false, 0.0, alone);
            }
            if !ink && visible > 0.0 && used + visible > cap(first) {
                // 单元本身超宽：按字素拆分，首字素保留缩进；禁则标点随前字换行。
                for (at, g) in text[unit.clone()].grapheme_indices(true) {
                    let at = unit.start + at;
                    let w = m_width(at, at + g.len());
                    let visible = !g.trim().is_empty();
                    if ink && visible && used + w > cap(first) {
                        let least = first_ink(text, start..at).unwrap_or(at);
                        let cut = break_before_marks(text, least, at);
                        emit(trim(text, start..cut, keep_trailing));
                        first = false;
                        let moved = cut..at;
                        (start, used) = (cut, m_width(moved.start, moved.end));
                        ink = first_ink(text, moved).is_some();
                    }
                    used += w;
                    ink |= visible;
                }
                continue;
            }
            let full = if trimmed == unit {
                visible
            } else {
                m_width(unit.start, unit.end)
            };
            used += full + seam;
            ink |= visible > 0.0;
        }
        emit(trim(text, start..end, keep_trailing));
        first = false;
        base = end + 1;
    }
}

/// 相邻两单元因全角标点挤压而比分开测窄多少。
fn joint_styled(
    text: &str,
    a: Range<usize>,
    b: Range<usize>,
    width_of: &dyn Fn(usize, usize) -> f32,
) -> f32 {
    let (Some(p), Some(n)) = (
        text[a.clone()].chars().next_back(),
        text[b.clone()].chars().next(),
    ) else {
        return 0.0;
    };
    if !squeezable(p) || !squeezable(n) {
        return 0.0;
    }
    let (from, to) = (a.end - p.len_utf8(), b.start + n.len_utf8());
    width_of(from, to) - width_of(from, a.end) - width_of(b.start, to)
}

//! 行内文本测量与 Unicode 折行（与 cpui `wrap.rs` 同口径：icu_segmenter UAX#14 断行、全角标点夹挤、
//! 行首禁则、超宽单元按字素拆分、`\n` 硬换行；不改 cpui 快照）。

use std::ops::Range;

use cpui::{Font, FontSystem};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use super::layout::Span;

const TAB_SIZE: f32 = 4.0;

/// 与 cpui 折行同一份 ICU 断行规则（const borrowed 分段器，无运行时初始化）。
const BREAKS: icu_segmenter::LineSegmenterBorrowed<'static> =
    LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());

fn tab_stop(x: f32, digit: f32) -> f32 {
    let tab = TAB_SIZE * digit;
    match tab > 0.0 {
        true => (((x + digit / 2.0) / tab).floor() + 1.0) * tab,
        false => x,
    }
}

pub(super) fn measure_text(fonts: &FontSystem, font: Font, base: Font, s: &str) -> f32 {
    if !s.contains('\t') {
        return fonts.measure(font, s);
    }
    let digit = fonts.measure(base, "0");
    let mut w = 0.0;
    for (i, between) in s.split('\t').enumerate() {
        if i > 0 {
            w = tab_stop(w, digit);
        }
        w += fonts.measure(font, between);
    }
    w
}

/// 段落文本拼接后的测量器（与 cpui `RunWidths` 同口径：run 首尾 padding、标点挤压）。
pub(super) struct Measure<'a> {
    pub(super) fonts: &'a FontSystem,
    pub(super) spans: &'a [Span],
    pub(super) base_font: Font,
    pub(super) text: &'a str,
}

impl Measure<'_> {
    pub(super) fn width(&self, a: usize, b: usize) -> f32 {
        let a = a.min(self.text.len());
        let b = b.min(self.text.len()).max(a);
        let mut w = 0.0;
        for span in self.spans {
            let lo = a.max(span.range.start);
            let hi = b.min(span.range.end);
            if lo >= hi {
                continue;
            }
            if lo == span.range.start {
                w += span.pad;
            }
            w += measure_text(self.fonts, span.font, self.base_font, &self.text[lo..hi]);
            if hi == span.range.end {
                w += span.pad;
            }
        }
        w
    }
}

/// 可挤压的全角标点（与 cpui-render `squeeze::candidate` 同范围）。
fn squeezable(c: char) -> bool {
    matches!(c as u32,
        0x2018..=0x201F | 0x3001..=0x303F | 0xFF01..=0xFF0F | 0xFF1A..=0xFF1F
        | 0xFF3B..=0xFF3D | 0xFF5B..=0xFF65)
}

const BLANK: [char; 2] = [' ', '\t'];

pub(super) fn trim_end(text: &str, range: Range<usize>) -> Range<usize> {
    range.start..range.start + text[range].trim_end_matches(BLANK).len()
}

/// 行首禁则：这些字符不得出现在新行行首。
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

/// 折行：每行 byte 范围（去尾随空白）经 `emit` 回传；返回行数（至少 1）。
pub(super) fn wrap_lines(text: &str, width: f32, m: &Measure<'_>, emit: impl FnMut(Range<usize>)) {
    wrap_styled(text, width, &|a, b| m.width(a, b), emit);
}

/// 与 [`wrap_lines`] 同一口径的通用折行（编辑页复用，保证与预览同源不漂移）：
/// `width_of(a,b)` 给 `text[a..b]` 的视觉宽度（含 run 首尾 padding 等）。
pub(crate) fn wrap_styled(
    text: &str,
    width: f32,
    width_of: &dyn Fn(usize, usize) -> f32,
    mut emit: impl FnMut(Range<usize>),
) {
    let m_width = |a: usize, b: usize| width_of(a, b);
    let mut base = 0;
    for paragraph in text.split('\n') {
        let end = base + paragraph.len();
        if width_of(base, end) <= width {
            emit(trim_end(text, base..end));
            base = end + 1;
            continue;
        }
        let mut start = base;
        let mut used = 0.0f32;
        let mut ink = false;
        let mut prev: Option<Range<usize>> = None;
        for unit in units(paragraph, base) {
            let trimmed = trim_end(text, unit.clone());
            let alone = m_width(trimmed.start, trimmed.end);
            let mut visible = alone;
            let mut seam = prev
                .replace(unit.clone())
                .map_or(0.0, |prev| joint_styled(text, prev, unit.clone(), width_of));
            if ink && !trimmed.is_empty() && used + seam + visible > width {
                emit(trim_end(text, start..unit.start));
                (start, used, ink, seam, visible) = (unit.start, 0.0, false, 0.0, alone);
            }
            if !ink && visible > 0.0 && used + visible > width {
                // 单元本身超宽：按字素拆分，首字素保留缩进；禁则标点随前字换行。
                for (at, g) in text[unit.clone()].grapheme_indices(true) {
                    let at = unit.start + at;
                    let w = m_width(at, at + g.len());
                    let visible = !g.trim().is_empty();
                    if ink && visible && used + w > width {
                        let least = first_ink(text, start..at).unwrap_or(at);
                        let cut = break_before_marks(text, least, at);
                        emit(trim_end(text, start..cut));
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
        emit(trim_end(text, start..end));
        base = end + 1;
    }
    // 空文本时 `split('\n')` 仍产生一个空段落；若调用方传入空字符串以上 emit 至少一次。
}

/// 相邻两单元因全角标点挤压而比分开测窄多少（通用测量版）。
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

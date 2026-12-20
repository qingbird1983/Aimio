//! 行内文本测量与 Unicode 折行（与 cpui `wrap.rs` 同口径：icu_segmenter UAX#14 断行、全角标点夹挤、
//! 行首禁则、超宽单元按字素拆分、`\n` 硬换行；不改 cpui 快照）。

use std::ops::Range;

use cpui::{Font, FontSystem};

use super::layout::Span;

const TAB_SIZE: f32 = 4.0;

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

pub(super) use aimio_markdown::typeset::wrap::trim_end;
pub(crate) use aimio_markdown::typeset::wrap::wrap_styled;

/// 折行：每行 byte 范围（去尾随空白）经 `emit` 回传；返回行数（至少 1）。
pub(super) fn wrap_lines(text: &str, width: f32, m: &Measure<'_>, emit: impl FnMut(Range<usize>)) {
    wrap_styled(text, width, &|a, b| m.width(a, b), emit);
}

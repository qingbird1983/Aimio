//! W0 原型排版层：块内折行、行内 run 字体解析、命中与光标基础几何（无跨帧状态）。

use std::ops::Range;

use cpui::{Font, FontSystem, Theme};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) const PAD_X: f32 = 32.0;
pub(crate) const MAX_COL: f32 = 760.0;
pub(crate) const GAP: f32 = 12.0;
pub(crate) const CELL_PAD: f32 = 6.0;
pub(crate) const CODE_PAD: f32 = 12.0;
pub(crate) const PAD_BOTTOM: f32 = 24.0;

const BREAKS: icu_segmenter::LineSegmenterBorrowed<'static> =
    LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Paragraph,
    Heading(u8),
    Code,
    Table,
}

#[derive(Clone, Debug)]
pub(crate) struct StyleRun {
    pub(crate) range: Range<usize>,
    pub(crate) bold: bool,
    pub(crate) code: bool,
}

#[derive(Clone)]
pub(crate) struct Block {
    pub(crate) kind: Kind,
    pub(crate) text: String,
    pub(crate) runs: Vec<StyleRun>,
    pub(crate) cells: Vec<Vec<String>>,
    pub(crate) rev: u64,
    pub(crate) laid_rev: u64,
    pub(crate) laid_width: f32,
    pub(crate) layout: Option<BlockLayout>,
}

impl Block {
    pub(crate) fn paragraph(text: impl Into<String>) -> Self {
        Self::new(Kind::Paragraph, text, Vec::new())
    }

    pub(crate) fn styled(kind: Kind, text: impl Into<String>, runs: Vec<StyleRun>) -> Self {
        Self::new(kind, text, runs)
    }

    pub(crate) fn new(kind: Kind, text: impl Into<String>, runs: Vec<StyleRun>) -> Self {
        Self {
            kind,
            text: text.into(),
            runs,
            cells: Vec::new(),
            rev: 1,
            laid_rev: 0,
            laid_width: -1.0,
            layout: None,
        }
    }

    pub(crate) fn table(rows: Vec<Vec<&str>>) -> Self {
        Self {
            kind: Kind::Table,
            text: String::new(),
            runs: Vec::new(),
            cells: rows
                .into_iter()
                .map(|row| row.into_iter().map(str::to_owned).collect())
                .collect(),
            rev: 1,
            laid_rev: 0,
            laid_width: -1.0,
            layout: None,
        }
    }

    pub(crate) fn cols(&self) -> usize {
        self.cells.first().map_or(1, Vec::len).max(1)
    }

    pub(crate) fn rows(&self) -> usize {
        self.cells.len()
    }

    pub(crate) fn cell_rc(&self, cell: usize) -> (usize, usize) {
        let cols = self.cols();
        (cell / cols, cell % cols)
    }

    pub(crate) fn touch(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    pub(crate) fn cell_text(&self, cell: usize) -> &str {
        let (row, col) = self.cell_rc(cell);
        self.cells
            .get(row)
            .and_then(|r| r.get(col))
            .map_or("", String::as_str)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub(crate) struct Pos {
    pub(crate) block: usize,
    pub(crate) cell: usize,
    pub(crate) offset: usize,
}

#[derive(Clone)]
pub(crate) struct Line {
    pub(crate) range: Range<usize>,
    pub(crate) top: f32,
}

#[derive(Clone)]
pub(crate) struct TableLayout {
    pub(crate) cols: usize,
    pub(crate) col_w: Vec<f32>,
    pub(crate) row_h: Vec<f32>,
    pub(crate) cells: Vec<Vec<Line>>,
    pub(crate) line_h: f32,
}

#[derive(Clone)]
pub(crate) struct BlockLayout {
    pub(crate) height: f32,
    pub(crate) pad_top: f32,
    pub(crate) pad_left: f32,
    pub(crate) font_size: f32,
    pub(crate) line_h: f32,
    pub(crate) spans: Vec<(Range<usize>, Font)>,
    pub(crate) lines: Vec<Line>,
    pub(crate) table: Option<TableLayout>,
}

pub(crate) fn layout_block(
    block: &Block,
    fonts: &FontSystem,
    theme: &Theme,
    width: f32,
) -> BlockLayout {
    let base = theme.font_size;
    match block.kind {
        Kind::Paragraph => {
            let size = base;
            let line_h = (size * 1.6).round();
            let spans = resolve_spans(block, size, false);
            let lines = wrap_text(fonts, &block.text, &spans, width, line_h);
            BlockLayout {
                height: lines.len().max(1) as f32 * line_h + GAP,
                pad_top: 0.0,
                pad_left: 0.0,
                font_size: size,
                line_h,
                spans,
                lines,
                table: None,
            }
        }
        Kind::Heading(level) => {
            let scale = match level {
                1 => 1.75,
                2 => 1.42,
                3 => 1.2,
                _ => 1.08,
            };
            let size = base * scale;
            let line_h = (size * 1.45).round();
            let spans = resolve_spans(block, size, true);
            let lines = wrap_text(fonts, &block.text, &spans, width, line_h);
            BlockLayout {
                height: 8.0 + lines.len().max(1) as f32 * line_h + GAP,
                pad_top: 8.0,
                pad_left: 0.0,
                font_size: size,
                line_h,
                spans,
                lines,
                table: None,
            }
        }
        Kind::Code => {
            let size = base;
            let line_h = (size * 1.55).round();
            let inner_w = (width - 2.0 * CODE_PAD).max(40.0);
            let spans = vec![(0..block.text.len(), Font::mono(size))];
            let lines = wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            BlockLayout {
                height: CODE_PAD * 2.0 + lines.len().max(1) as f32 * line_h + GAP,
                pad_top: CODE_PAD,
                pad_left: CODE_PAD,
                font_size: size,
                line_h,
                spans,
                lines,
                table: None,
            }
        }
        Kind::Table => {
            let size = base * 0.95;
            let line_h = (base * 1.5).round();
            let cols = block.cols();
            let col_w = width / cols as f32;
            let mut cells = Vec::with_capacity(block.rows() * cols);
            let mut row_h = Vec::with_capacity(block.rows());
            for row in &block.cells {
                let mut max_lines = 1usize;
                for col in 0..cols {
                    let text = row.get(col).map_or("", String::as_str);
                    let spans = vec![(0..text.len(), Font::ui(size))];
                    let inner_w = (col_w - 2.0 * CELL_PAD).max(20.0);
                    let lines = wrap_text(fonts, text, &spans, inner_w, line_h);
                    max_lines = max_lines.max(lines.len());
                    cells.push(lines);
                }
                row_h.push(max_lines as f32 * line_h + 2.0 * CELL_PAD);
            }
            let total_h: f32 = row_h.iter().sum();
            let col_w_vec = vec![col_w; cols];
            BlockLayout {
                height: 4.0 + total_h + GAP,
                pad_top: 4.0,
                pad_left: 0.0,
                font_size: size,
                line_h,
                spans: Vec::new(),
                lines: Vec::new(),
                table: Some(TableLayout {
                    cols,
                    col_w: col_w_vec,
                    row_h,
                    cells,
                    line_h,
                }),
            }
        }
    }
}

/// 解析块内样式 runs 为连续覆盖的 `(字节范围, 字体)` 列表。
pub(crate) fn resolve_spans(
    block: &Block,
    size: f32,
    bold_default: bool,
) -> Vec<(Range<usize>, Font)> {
    let len = block.text.len();
    let default_font = default_font(block.kind, size, bold_default);
    let mut spans: Vec<(Range<usize>, Font)> = Vec::new();
    let mut sorted: Vec<&StyleRun> = block.runs.iter().collect();
    sorted.sort_by_key(|run| run.range.start);
    let mut cursor = 0usize;
    for run in sorted {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            spans.push((cursor..start, default_font));
        }
        if end > start {
            let font = match block.kind {
                Kind::Code => Font::mono(size),
                _ => {
                    let font = if run.code {
                        Font::mono(size)
                    } else {
                        Font::ui(size)
                    };
                    if run.bold || bold_default {
                        font.bold()
                    } else {
                        font
                    }
                }
            };
            spans.push((start..end, font));
        }
        cursor = end.max(cursor);
    }
    if cursor < len {
        spans.push((cursor..len, default_font));
    }
    if spans.is_empty() && len > 0 {
        spans.push((0..len, default_font));
    }
    spans
}

fn default_font(kind: Kind, size: f32, bold: bool) -> Font {
    match kind {
        Kind::Code => Font::mono(size),
        _ => {
            let font = Font::ui(size);
            if bold { font.bold() } else { font }
        }
    }
}

pub(crate) fn font_at(spans: &[(Range<usize>, Font)], offset: usize, fallback: Font) -> Font {
    spans
        .iter()
        .find(|(range, _)| range.contains(&offset))
        .or_else(|| spans.last())
        .map_or(fallback, |(_, font)| *font)
}

pub(crate) fn measure_range(
    measure: &dyn Fn(Font, &str) -> f32,
    spans: &[(Range<usize>, Font)],
    text: &str,
    range: Range<usize>,
) -> f32 {
    let start = range.start.min(text.len());
    let end = range.end.min(text.len()).max(start);
    let mut width = 0.0;
    for (span_range, font) in spans {
        let lo = start.max(span_range.start);
        let hi = end.min(span_range.end);
        if lo < hi {
            width += measure(*font, &text[lo..hi]);
        }
    }
    width
}

fn trim_ws(text: &str, range: Range<usize>) -> Range<usize> {
    let slice = &text[range.clone()];
    let trimmed = slice.trim_end_matches([' ', '\t', '\r']);
    range.start..range.start + trimmed.len()
}

/// 贪心折行（UAX#14 断行单元；超宽单元按字素拆分）；返回每行字节范围与行顶。
fn wrap_text(
    fonts: &FontSystem,
    text: &str,
    spans: &[(Range<usize>, Font)],
    width: f32,
    line_h: f32,
) -> Vec<Line> {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let width = width.max(1.0);
    let mut lines: Vec<Line> = Vec::new();
    let mut base = 0usize;
    for para in text.split('\n') {
        let end = base + para.len();
        let mut line_start = base;
        let mut row_cursor = lines.len();
        let mut unit_start = 0usize;
        let mut x = 0.0f32;
        let mut has_ink = false;
        for at in BREAKS.segment_str(para).filter(|&at| at > 0) {
            let unit = unit_start..at.min(para.len());
            let abs = base + unit.start..base + unit.end;
            let w = measure_range(&measure, spans, text, abs.clone());
            let ink = !text[abs.clone()].trim().is_empty();
            if !has_ink && w > width && unit.len() > 1 {
                // 超宽单元按字素拆分。
                let mut at_abs = base + unit.start;
                for g in para[unit.clone()].graphemes(true) {
                    let g_range = at_abs..at_abs + g.len();
                    let gw = measure_range(&measure, spans, text, g_range.clone());
                    let visible = !g.trim().is_empty();
                    if has_ink && visible && x + gw > width {
                        lines.push(Line {
                            range: trim_ws(text, line_start..at_abs),
                            top: row_cursor as f32 * line_h,
                        });
                        row_cursor += 1;
                        line_start = at_abs;
                        x = 0.0;
                        has_ink = false;
                    }
                    x += gw;
                    has_ink |= visible;
                    at_abs += g.len();
                }
                unit_start = at;
                continue;
            }
            if has_ink && x + w > width {
                lines.push(Line {
                    range: trim_ws(text, line_start..base + unit.start),
                    top: row_cursor as f32 * line_h,
                });
                row_cursor += 1;
                line_start = base + unit.start;
                x = 0.0;
                has_ink = false;
            }
            x += w;
            has_ink |= ink;
            unit_start = at;
        }
        lines.push(Line {
            range: trim_ws(text, line_start..end),
            top: row_cursor as f32 * line_h,
        });
        base = end + 1;
    }
    if lines.is_empty() {
        lines.push(Line {
            range: 0..0,
            top: 0.0,
        });
    }
    lines
}

pub(crate) fn line_for_offset(lines: &[Line], offset: usize) -> (usize, &Line) {
    for (index, line) in lines.iter().enumerate() {
        if offset <= line.range.end {
            return (index, line);
        }
    }
    let last = lines.len().saturating_sub(1);
    (last, &lines[last])
}

/// 命中行内位置：局部坐标（相对块内容区左/顶）→ 字节偏移。
pub(crate) fn hit_lines(
    fonts: &FontSystem,
    text: &str,
    spans: &[(Range<usize>, Font)],
    lines: &[Line],
    line_h: f32,
    x: f32,
    y: f32,
) -> usize {
    if lines.is_empty() {
        return 0;
    }
    let row = ((y.max(0.0) / line_h).floor() as usize).min(lines.len() - 1);
    let line = &lines[row];
    let fallback = Font::ui(14.0);
    let mut acc = 0.0f32;
    let mut offset = line.range.start;
    for ch in text[line.range.clone()].chars() {
        let font = font_at(spans, offset, fallback);
        let mut buf = [0u8; 4];
        let w = fonts.measure(font, ch.encode_utf8(&mut buf));
        if x < acc + w / 2.0 {
            break;
        }
        acc += w;
        offset += ch.len_utf8();
    }
    offset.clamp(line.range.start, line.range.end)
}

pub(crate) fn locate(sizes: &[f32], value: f32) -> (usize, f32) {
    let mut acc = 0.0;
    for (index, size) in sizes.iter().enumerate() {
        if value < acc + *size || index + 1 == sizes.len() {
            return (index, acc);
        }
        acc += *size;
    }
    (0, 0.0)
}

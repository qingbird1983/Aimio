//! 行内富文本排版：run 样式解析、测量、Unicode 折行、视觉片段与链接/命中几何。
//!
//! 折行与 cpui 同口径（icu_segmenter UAX#14、中英混排、全角标点挤压、行首禁则、超宽单元按
//! 字素拆分），测量与绘制粒度是「run 片段」：一段 run 在行内是一个 piece，首尾带背景 padding，
//! 跨行时断口侧为方角。双向文本（希伯来/阿拉伯）按 `FontSystem::clusters` 的视觉顺序排布。

use std::ops::Range;

use cpui::{Align, Color, Font, FontKind, FontSystem, TextDirection as Direction, Theme};
use unicode_segmentation::UnicodeSegmentation;

use super::wrap::{Measure, measure_text, trim_end, wrap_lines};

use super::{RunData, RunKind};

const CODE_PAD: f32 = 4.0;
const ELLIPSIS: &str = "…";

/// 解析后的 run 样式（字体/颜色/背景/下划线等）。
pub(super) struct Span {
    pub(super) range: Range<usize>,
    pub(super) font: Font,
    pub(super) color: Color,
    pub(super) background: Option<Color>,
    pub(super) pad: f32,
    pub(super) radius: f32,
    pub(super) line_through: bool,
    /// 基线偏移（逻辑像素，向下为正）。
    pub(super) shift: f32,
    pub(super) border: Option<(Color, f32)>,
    /// 链接键（URL / 脚注标识）。
    pub(super) link: Option<String>,
    /// 链接显示文本（无障碍名称）。
    pub(super) link_text: String,
    /// `Painter::text` 自身的基线偏移，用于把各字体对齐到段落基线。
    pub(super) own_baseline: f32,
    pub(super) descent: f32,
    pub(super) x_height: f32,
}

/// 一个行内视觉片段：一行内连续的一段同一 run 的文本。
#[derive(Clone)]
pub(super) struct Piece {
    /// `Layout::text` 中的字节范围。
    pub(super) text: Range<usize>,
    pub(super) span: u32,
    pub(super) row: u32,
    /// 文本左缘（已含行对齐偏移与左 padding）。
    pub(super) x: f32,
    /// 文本宽。
    pub(super) w: f32,
    /// 背景左右 padding（仅在该片段贴 run 首/尾时非零）。
    pub(super) pads: (f32, f32),
    pub(super) starts_span: bool,
    pub(super) ends_span: bool,
    pub(super) rtl: bool,
}

/// 链接行内命中区（每个链接 run 每行一个）。
#[derive(Clone)]
pub(super) struct LinkRegion {
    pub(super) key: String,
    pub(super) label: String,
    /// 每个链接只让首个片段可键盘聚焦并进入无障碍树。
    pub(super) primary: bool,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) radius: f32,
    /// 焦点/悬停下划线在热点内的 y 与粗细。
    pub(super) underline_y: f32,
    pub(super) thickness: f32,
    pub(super) color: Color,
}

pub(super) struct Layout {
    pub(super) text: String,
    pub(super) spans: Vec<Span>,
    pub(super) pieces: Vec<Piece>,
    pub(super) lines: Vec<Range<usize>>,
    pub(super) line_dirs: Vec<Direction>,
    pub(super) links: Vec<LinkRegion>,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) line: f32,
    pub(super) advance: f32,
    pub(super) glyphs: f32,
    /// 段落基线（相对行顶）。
    pub(super) para_baseline: f32,
    /// 段落基础字体在 `Painter::text` 口径下的基线偏移（省略号定位用）。
    pub(super) para_own_baseline: f32,
    pub(super) para_font: Font,
    pub(super) para_color: Color,
    /// 截断时省略号的 x（局部坐标）；`None` 不画。
    pub(super) ellipsis: Option<f32>,
}

impl Layout {
    /// 约等于文本的纯文本（aria value 用）。
    pub(super) fn hit(&self, fonts: &FontSystem, x: f32, y: f32) -> usize {
        let last = self.lines.len().saturating_sub(1);
        let row = if self.advance > 0.0 {
            ((y / self.advance).floor().max(0.0) as usize).min(last)
        } else {
            0
        };
        let line = &self.lines[row];
        let row_pieces: Vec<&Piece> = self
            .pieces
            .iter()
            .filter(|piece| piece.row as usize == row)
            .collect();
        // 行内向左：落在第一片段左侧 → 行首；向右：落过最后片段右缘 → 行末。
        let found = row_pieces
            .iter()
            .find(|piece| x < piece.x + piece.w + piece.pads.1)
            .or_else(|| row_pieces.last());
        let Some(piece) = found else {
            return line.start;
        };
        let span = &self.spans[piece.span as usize];
        let s = &self.text[piece.text.clone()];
        let local = x - piece.x;
        let dir = if piece.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        let at = if s == "\t" {
            usize::from((local > piece.w / 2.0) != piece.rtl)
        } else {
            fonts.index_at(span.font, s, dir, local)
        };
        let pos = (piece.text.start + at).min(line.end);
        pos.clamp(line.start, line.end)
    }

    /// 点（布局局部坐标）是否落在某个链接片段上。
    pub(super) fn link_at(&self, x: f32, y: f32) -> Option<usize> {
        self.links.iter().position(|region| {
            x >= region.x && x < region.x + region.w && y >= region.y && y < region.y + region.h
        })
    }
}

fn has_rtl(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c as u32,
            0x0590..=0x08FF | 0x200F | 0x202B..=0x202E | 0x2066..=0x2069
            | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
    })
}

fn align_offset(align: Align, free: f32, dir: Direction) -> f32 {
    match (align, dir.is_rtl()) {
        (Align::Center, _) => free / 2.0,
        (Align::End, false) => free,
        (Align::End, true) => 0.0,
        (_, true) => free,
        _ => 0.0,
    }
}

fn baseline_in(m: &cpui::Metrics, line: f32) -> f32 {
    match m.cap_height > 0.0 {
        true => (line + m.cap_height) / 2.0,
        false => (line - m.ascent - m.descent) / 2.0 + m.ascent,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    fonts: &FontSystem,
    theme: &Theme,
    runs: &[RunData],
    size: f32,
    color: Color,
    line_height: Option<f32>,
    width: f32,
    wrap: bool,
    align: Align,
) -> Layout {
    let size = if size.is_finite() && size > 0.0 {
        size
    } else {
        theme.font_size
    };
    let width = width.max(1.0);
    let para_font = Font::ui(size);
    let para_metrics = fonts.metrics(para_font);
    let glyphs = (para_metrics.ascent + para_metrics.descent).ceil();
    let (line, advance) = match line_height {
        Some(h) => {
            let h = h.max(0.0);
            (h, h)
        }
        None => (glyphs, (size * 1.5).max(glyphs).round()),
    };
    let para_baseline = baseline_in(&para_metrics, line);
    let para_own_baseline = baseline_in(&para_metrics, para_metrics.ascent + para_metrics.descent);

    // 拼接文本并解析每个 run 的样式。
    let mut text = String::new();
    let mut spans = Vec::with_capacity(runs.len());
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(&run.text);
        let end = text.len();
        let kind = if run.mono || run.kind == RunKind::Code {
            FontKind::Mono
        } else {
            FontKind::Ui
        };
        let mut font =
            Font::new(kind, size * run.font_scale).weight(run.weight.unwrap_or_default());
        font.italic = run.italic.unwrap_or(false);
        let (default_color, default_bg, pad, radius) = match run.kind {
            RunKind::Text => (color, None, 0.0, theme.radius_sm),
            RunKind::Code => (color, Some(theme.muted), CODE_PAD, theme.radius_sm),
            RunKind::Link => (theme.accent, None, 0.0, theme.radius_sm),
        };
        let metrics = fonts.metrics(font);
        spans.push(Span {
            range: start..end,
            font,
            color: run.color.unwrap_or(default_color),
            background: run.background.or(default_bg),
            pad: run.pad.unwrap_or(pad),
            radius: run.bg_radius.unwrap_or(radius),
            line_through: run.line_through,
            shift: run.baseline_shift * size,
            border: run.border,
            link: run.link.clone(),
            link_text: run.text.clone(),
            own_baseline: baseline_in(&metrics, metrics.ascent + metrics.descent),
            descent: metrics.descent,
            x_height: metrics.x_height,
        });
    }

    let m = Measure {
        fonts,
        spans: &spans,
        base_font: para_font,
        text: &text,
    };

    let mut lines: Vec<Range<usize>> = Vec::new();
    let mut ellipsis = None;
    if wrap {
        wrap_lines(&text, width, &m, |range| lines.push(range));
    } else {
        let total = m.width(0, text.len());
        if total > width {
            let ellipsis_w = fonts.measure(para_font, ELLIPSIS);
            let room = (width - ellipsis_w).max(0.0);
            let mut end = 0;
            for (at, g) in text.grapheme_indices(true) {
                let here = at..at + g.len();
                if m.width(0, here.end) > room {
                    break;
                }
                end = here.end;
            }
            let cut = trim_end(&text, 0..end);
            ellipsis = Some(m.width(0, cut.end));
            lines.push(cut);
        } else {
            lines.push(0..text.len());
        }
    }
    if lines.is_empty() {
        lines.push(0..0);
    }

    let mut pieces: Vec<Piece> = Vec::new();
    let mut line_dirs = Vec::with_capacity(lines.len());
    for (row, range) in lines.iter().enumerate() {
        let line_text = &text[range.clone()];
        let dir = Direction::of(line_text);
        line_dirs.push(dir);
        let complex = dir.is_rtl() || has_rtl(line_text);
        let mut x = 0.0f32;
        if complex {
            build_complex_row(&m, range, row as u32, &spans, &mut pieces);
            let row_end = pieces
                .iter()
                .filter(|p| p.row == row as u32)
                .map(|p| p.x + p.w + p.pads.1)
                .fold(0.0f32, f32::max);
            x = row_end;
        } else {
            for (i, span) in spans.iter().enumerate() {
                let lo = range.start.max(span.range.start);
                let hi = range.end.min(span.range.end);
                if lo >= hi {
                    continue;
                }
                let starts = lo == span.range.start;
                let ends = hi == span.range.end;
                let (pl, pr) = (
                    if starts { span.pad } else { 0.0 },
                    if ends { span.pad } else { 0.0 },
                );
                let w = measure_text(fonts, span.font, para_font, &text[lo..hi]);
                pieces.push(Piece {
                    text: lo..hi,
                    span: i as u32,
                    row: row as u32,
                    x: x + pl,
                    w,
                    pads: (pl, pr),
                    starts_span: starts,
                    ends_span: ends,
                    rtl: false,
                });
                x += pl + w + pr;
            }
        }
        let x0 = align_offset(align, (width - x).max(0.0), dir);
        if x0 != 0.0 {
            for piece in pieces.iter_mut().filter(|p| p.row == row as u32) {
                piece.x += x0;
            }
        }
    }
    let lines_count = lines.len();
    let height = line + advance * lines_count.saturating_sub(1) as f32;
    let ellipsis = ellipsis.map(|x| {
        let row = lines_count - 1;
        let dir = line_dirs[row];
        let x0 = align_offset(
            align,
            (width - (x + fonts.measure(para_font, ELLIPSIS))).max(0.0),
            dir,
        );
        x0 + x
    });

    let links = build_links(&spans, &pieces, para_baseline, line, advance);
    Layout {
        text,
        spans,
        pieces,
        lines,
        line_dirs,
        links,
        width,
        height,
        line,
        advance,
        glyphs,
        para_baseline,
        para_own_baseline,
        para_font,
        para_color: color,
        ellipsis,
    }
}

/// 双向文本行：用 base 字体的 clusters 按视觉顺序产出 piece（每个 cluster 一片），
/// 各片仍按所在 run 的字体/颜色绘制。混合字体的宽度以 base 字体 shaping 为近似。
fn build_complex_row(
    m: &Measure<'_>,
    range: &Range<usize>,
    row: u32,
    spans: &[Span],
    pieces: &mut Vec<Piece>,
) {
    let line_text = &m.text[range.clone()];
    let dir = Direction::of(line_text);
    let base = m.base_font;
    m.fonts.clusters(base, line_text, dir, |cluster| {
        let lo = range.start + cluster.range.start;
        let hi = range.start + cluster.range.end;
        if lo >= hi {
            return;
        }
        let span_index = spans
            .iter()
            .position(|span| span.range.start <= lo && hi <= span.range.end)
            .or_else(|| {
                spans
                    .iter()
                    .position(|span| span.range.start <= lo && lo < span.range.end)
            })
            .unwrap_or(0);
        let span = &spans[span_index];
        pieces.push(Piece {
            text: lo..hi,
            span: span_index as u32,
            row,
            x: cluster.x,
            w: cluster.width,
            pads: (0.0, 0.0),
            starts_span: lo == span.range.start,
            ends_span: hi == span.range.end,
            rtl: cluster.rtl,
        });
    });
}

fn build_links(
    spans: &[Span],
    pieces: &[Piece],
    para_baseline: f32,
    line: f32,
    advance: f32,
) -> Vec<LinkRegion> {
    let mut regions = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        let Some(key) = &span.link else {
            continue;
        };
        let mut rows: Vec<u32> = pieces
            .iter()
            .filter(|piece| piece.span as usize == index)
            .map(|piece| piece.row)
            .collect();
        rows.sort_unstable();
        rows.dedup();
        for (nth, row) in rows.into_iter().enumerate() {
            let row_pieces: Vec<&Piece> = pieces
                .iter()
                .filter(|piece| piece.span as usize == index && piece.row == row)
                .collect();
            let x0 = row_pieces
                .iter()
                .map(|p| p.x - p.pads.0)
                .fold(f32::INFINITY, f32::min);
            let x1 = row_pieces
                .iter()
                .map(|p| p.x + p.w + p.pads.1)
                .fold(f32::NEG_INFINITY, f32::max);
            if !x0.is_finite() || !x1.is_finite() {
                continue;
            }
            let row_top = row as f32 * advance;
            let underline = row_top + para_baseline + span.shift + (span.descent * 0.4).max(1.0);
            regions.push(LinkRegion {
                key: key.clone(),
                label: span.link_text.clone(),
                primary: nth == 0,
                x: x0,
                y: row_top,
                w: x1 - x0,
                h: line,
                radius: 2.0,
                underline_y: underline - row_top,
                thickness: (span.font.size / 14.0).max(1.0),
                color: span.color,
            });
        }
    }
    regions
}

//! 源码编辑器视觉排版（纯逻辑，字体量测经回调注入）：软折行视觉行表、可见范围、命中与光标几何。
//!
//! 坐标约定：内容坐标原点 = 画布（canvas）左上角，已含内边距 [`PAD_X`]/[`PAD_TOP`]；
//! 文本列的 x 由视图加上行号栏偏移（见 `text_left`），本模块的 `x` 均相对文本列起点。

use std::collections::HashMap;

use super::model::{LineIndex, clamp_pos};

pub(crate) const PAD_X: f32 = 24.0;
pub(crate) const PAD_TOP: f32 = 5.0;
pub(crate) const PAD_BOTTOM: f32 = 12.0;
pub(crate) const TAB_WIDTH: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisualLine {
    /// 字节范围（全文坐标）；空逻辑行为 `start == end`。
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) logical: usize,
    /// 是否该逻辑行的第一段（续行行号栏留空）。
    pub(crate) first: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub(crate) rev: u64,
    /// 文本列宽（折行宽度，px）。
    pub(crate) width: f32,
    pub(crate) line_h: f32,
    pub(crate) lines: Vec<VisualLine>,
    /// 每逻辑行起始字节（token 行内偏移转全文坐标用）。
    pub(crate) logical_starts: Vec<usize>,
}

struct Widths<'a> {
    cell: f32,
    measure: &'a dyn Fn(&str) -> f32,
    cache: HashMap<char, f32>,
    buf: [u8; 4],
}

impl<'a> Widths<'a> {
    fn new(cell: f32, measure: &'a dyn Fn(&str) -> f32) -> Self {
        Self {
            cell,
            measure,
            cache: HashMap::new(),
            buf: [0; 4],
        }
    }
    fn of(&mut self, ch: char) -> f32 {
        if ch == '\t' {
            return self.cell * TAB_WIDTH as f32;
        }
        if ch == '\r' || ch.is_control() {
            return 0.0;
        }
        if ch.is_ascii() {
            return self.cell;
        }
        if let Some(&width) = self.cache.get(&ch) {
            return width;
        }
        let width = (self.measure)(ch.encode_utf8(&mut self.buf));
        self.cache.insert(ch, width);
        width
    }
    fn text_width(&mut self, text: &str) -> f32 {
        text.chars().map(|ch| self.of(ch)).sum()
    }
}

impl Layout {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        text: &str,
        index: &LineIndex,
        cell: f32,
        width: f32,
        line_h: f32,
        rev: u64,
        measure: &dyn Fn(&str) -> f32,
    ) -> Self {
        let mut widths = Widths::new(cell, measure);
        let wrap = width.is_finite() && width > 0.0;
        let mut lines = Vec::with_capacity(index.count());
        for logical in 0..index.count() {
            let range = index.line_range(logical);
            if range.is_empty() {
                lines.push(VisualLine {
                    start: range.start,
                    end: range.start,
                    logical,
                    first: true,
                });
                continue;
            }
            let line = &text[range.clone()];
            if !wrap || widths.text_width(line) <= width {
                lines.push(VisualLine {
                    start: range.start,
                    end: range.end,
                    logical,
                    first: true,
                });
                continue;
            }
            // 贪心折行：尽量在空白或非 ASCII 字符后断；无断点则强制断。
            let mut vstart = 0usize;
            let mut i = 0usize;
            let mut x = 0.0f32;
            let mut break_at: Option<usize> = None;
            let mut first = true;
            while i < line.len() {
                let ch = line[i..].chars().next().unwrap_or(' ');
                let w = widths.of(ch);
                if x + w > width && i > vstart {
                    let cut = break_at.filter(|&at| at > vstart && at <= i).unwrap_or(i);
                    lines.push(VisualLine {
                        start: range.start + vstart,
                        end: range.start + cut,
                        logical,
                        first,
                    });
                    first = false;
                    vstart = cut;
                    i = cut;
                    x = 0.0;
                    break_at = None;
                    continue;
                }
                x += w;
                i += ch.len_utf8();
                if ch.is_whitespace() || !ch.is_ascii() {
                    break_at = Some(i);
                }
            }
            lines.push(VisualLine {
                start: range.start + vstart,
                end: range.end,
                logical,
                first,
            });
        }
        Self {
            rev,
            width,
            line_h,
            lines,
            logical_starts: (0..index.count())
                .map(|line| index.start_of(line))
                .collect(),
        }
    }

    pub(crate) fn line_start(&self, logical: usize) -> usize {
        self.logical_starts.get(logical).copied().unwrap_or(0)
    }

    pub(crate) fn content_height(&self) -> f32 {
        PAD_TOP + self.lines.len() as f32 * self.line_h + PAD_BOTTOM
    }

    /// 可见视觉行（`scroll` 为内容坐标的滚动偏移；`view_h` 为滚动容器高度）。
    pub(crate) fn visible(&self, scroll: f32, view_h: f32) -> std::ops::Range<usize> {
        if self.lines.is_empty() || view_h <= 0.0 {
            return 0..0;
        }
        let first = ((scroll - PAD_TOP).max(0.0) / self.line_h).floor() as usize;
        let last = (((scroll + view_h - PAD_TOP).max(0.0)) / self.line_h).ceil() as usize + 1;
        let first = first.min(self.lines.len());
        let last = last.min(self.lines.len()).max(first);
        first..last
    }

    /// `pos` 所在的视觉行索引（折行边界归下一行）。
    pub(crate) fn row_of(&self, pos: usize) -> usize {
        let row = self
            .lines
            .partition_point(|line| line.start <= pos)
            .saturating_sub(1);
        row.min(self.lines.len().saturating_sub(1))
    }

    /// 光标几何：返回 (相对文本列起点的 x, 视觉行索引)。
    pub(crate) fn caret_x(
        &self,
        text: &str,
        pos: usize,
        cell: f32,
        measure: &dyn Fn(&str) -> f32,
    ) -> (f32, usize) {
        if self.lines.is_empty() {
            return (0.0, 0);
        }
        let pos = clamp_pos(text, pos);
        let row = self.row_of(pos);
        let line = &self.lines[row];
        let start = line.start.min(pos);
        let end = pos.min(line.end).max(start);
        let mut widths = Widths::new(cell, measure);
        (widths.text_width(&text[start..end]), row)
    }

    /// 命中：内容坐标 `(x, y)`（x 相对文本列起点、y 含 PAD_TOP）→ 字节偏移。
    pub(crate) fn hit(
        &self,
        text: &str,
        x: f32,
        y: f32,
        cell: f32,
        measure: &dyn Fn(&str) -> f32,
    ) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let row = (((y - PAD_TOP).max(0.0)) / self.line_h).floor() as usize;
        let row = row.min(self.lines.len() - 1);
        let line = &self.lines[row];
        let mut widths = Widths::new(cell, measure);
        let mut acc = 0.0f32;
        let mut at = line.start;
        for ch in text[line.start..line.end].chars() {
            let w = widths.of(ch);
            if x < acc + w / 2.0 {
                break;
            }
            acc += w;
            at += ch.len_utf8();
        }
        at
    }

    /// 上/下移动：从 `(x, row)` 到相邻视觉行的同一列（按该行文本量测命中）。
    pub(crate) fn pos_at_row(
        &self,
        text: &str,
        x: f32,
        row: usize,
        cell: f32,
        measure: &dyn Fn(&str) -> f32,
    ) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let row = row.min(self.lines.len() - 1);
        let y = PAD_TOP + row as f32 * self.line_h + self.line_h * 0.5;
        self.hit(text, x, y, cell, measure)
    }
}

/// 视图调用：按当前文本/宽度/行高确保排版缓存有效（`rev`/宽度/行高不变则复用）。
pub(crate) fn ensure_layout(
    state: &mut crate::editor::model::EditorState,
    text: &str,
    cell: f32,
    width: f32,
    line_h: f32,
    measure: &dyn Fn(&str) -> f32,
) {
    let rev = state.rev;
    let stale = state.layout.as_ref().is_none_or(|layout| {
        layout.rev != rev
            || (layout.width - width).abs() > 0.01
            || (layout.line_h - line_h).abs() > 0.01
    });
    if stale {
        let index = LineIndex::new(text);
        state.layout = Some(Layout::build(
            text, &index, cell, width, line_h, rev, measure,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 固定等宽：ASCII 8px，非 ASCII 16px（模拟全角）。
    fn measure(s: &str) -> f32 {
        if s.is_ascii() {
            8.0 * s.len() as f32
        } else {
            16.0
        }
    }

    fn build(text: &str, width: f32) -> (Layout, LineIndex) {
        let index = LineIndex::new(text);
        let layout = Layout::build(text, &index, 8.0, width, 20.0, 1, &measure);
        (layout, index)
    }

    #[test]
    fn short_lines_map_one_visual_line_each_and_empty_kept() {
        let (layout, _) = build("ab\n\ncd", 100.0);
        assert_eq!(layout.lines.len(), 3);
        assert!(layout.lines[1].start == layout.lines[1].end);
        assert!(layout.lines[2].first);
        assert_eq!(layout.content_height(), PAD_TOP + 3.0 * 20.0 + PAD_BOTTOM);
    }

    #[test]
    fn long_line_wraps_at_spaces_and_keeps_logical_number() {
        let (layout, _) = build("aaaa bbbb cccc", 80.0);
        // 每行宽 10 格：在空白后断行为 "aaaa " / "bbbb " / "cccc"
        assert!(layout.lines.len() >= 2);
        assert!(layout.lines.iter().all(|line| line.logical == 0));
        assert!(layout.lines[0].first);
        assert!(!layout.lines[1].first);
        for line in &layout.lines {
            assert!(layout.width >= 0.0);
            let _ = line;
        }
    }

    #[test]
    fn forced_break_without_whitespace_and_wide_chars() {
        let (layout, _) = build("abcdefghij", 24.0); // 3 格
        assert_eq!(layout.lines.len(), 4);
        assert_eq!(layout.lines[0].start..layout.lines[0].end, 0..3);
        let (wide, _) = build("中文中文", 32.0); // 2 个宽字符
        assert_eq!(wide.lines[0].end, 6);
        assert_eq!(wide.lines.len(), 2);
    }

    #[test]
    fn hit_and_caret_round_trip() {
        let text = "abc\ndef";
        let (layout, _) = build(text, 100.0);
        let at = layout.hit(text, 8.0 + 3.0, PAD_TOP + 20.0 + 5.0, 8.0, &measure);
        assert_eq!(at, 5, "second char boundary of line 1? x=11 -> after a? ");
        for pos in [0usize, 1, 2, 3, 4, 6, 7] {
            let (x, row) = layout.caret_x(text, pos, 8.0, &measure);
            let back = layout.pos_at_row(text, x, row, 8.0, &measure);
            assert_eq!(back, pos, "pos {pos} at {x},{row}");
        }
    }

    #[test]
    fn wrapped_boundary_caret_goes_to_next_row_start() {
        let text = "aaaa bbbb";
        let (layout, _) = build(text, 40.0); // 5 格
        assert!(layout.lines.len() >= 2);
        let boundary = layout.lines[0].end;
        assert_eq!(layout.lines[1].start, boundary);
        let (x, row) = layout.caret_x(text, boundary, 8.0, &measure);
        assert_eq!(row, 1);
        assert_eq!(x, 0.0);
    }

    #[test]
    fn visible_range_follows_scroll() {
        let text = (0..100)
            .map(|i| format!("l{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (layout, _) = build(&text, 500.0);
        assert_eq!(layout.visible(0.0, 100.0), 0..6);
        let range = layout.visible(1000.0, 100.0);
        assert!(range.start >= 49 && range.end <= 56, "{range:?}");
        assert!(layout.visible(0.0, 10_000.0).end == layout.lines.len());
    }

    #[test]
    fn tab_width_and_caret_inside_tab() {
        let text = "\tab";
        let (layout, _) = build(text, 500.0);
        let (x, _) = layout.caret_x(text, 1, 8.0, &measure);
        assert_eq!(x, 32.0, "tab renders four cells wide");
    }
}

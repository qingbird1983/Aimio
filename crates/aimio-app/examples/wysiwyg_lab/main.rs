//! Phase-10 W0：cpui 可编辑块原型（段落/标题/代码/表格 + 富文本折行、命中、光标、选区、
//! IME 候选窗定位、滚动跟随、跨块拖选与自动滚动、200KB 帧耗）。
//!
//! ```text
//! cargo run --release -p aimio-app --example wysiwyg_lab -- --check
//! cargo run --release -p aimio-app --example wysiwyg_lab -- --bench
//! cargo run --release -p aimio-app --example wysiwyg_lab
//! ```
//!
//! 原型只验证 cpui 公开能力（canvas + FontSystem + ime/ime_caret + scroll）能否承载
//! 富文档编辑层；正式 `richtext/` 组在 W1/W2 落地（复用本原型结论，不直接搬本文件）。

mod layout;

use std::time::{Duration, Instant};

use cpui::{CursorIcon, Font, FontSystem, Key, Painter, Rect, Sizing, Theme, Ui};
use layout::{
    Block, BlockLayout, Kind, PAD_BOTTOM, PAD_X, Pos, StyleRun, font_at, hit_lines, layout_block,
    line_for_offset, locate, measure_range,
};

struct Lab {
    blocks: Vec<Block>,
    block_ys: Vec<f32>,
    content_h: f32,
    col_x: f32,
    col_w: f32,
    caret: Pos,
    anchor: Pos,
    preferred_x: Option<f32>,
    dragging: bool,
    drag_anchor: Option<Pos>,
    focused: bool,
    follow: bool,
    last_preedit: String,
    view_offset: f32,
    view_h: f32,
    dark: bool,
}

impl Lab {
    fn from_blocks(blocks: Vec<Block>, dark: bool) -> Self {
        Self {
            blocks,
            block_ys: Vec::new(),
            content_h: 0.0,
            col_x: 0.0,
            col_w: 720.0,
            caret: Pos::default(),
            anchor: Pos::default(),
            preferred_x: None,
            dragging: false,
            drag_anchor: None,
            focused: false,
            follow: false,
            last_preedit: String::new(),
            view_offset: 0.0,
            view_h: 1.0,
            dark,
        }
    }

    fn demo(dark: bool) -> Self {
        let p1 = "这是一段中英混排的富文本：富文本编辑层需要把样式 runs 折行、命中与选区映射到模型偏移，The quick brown fox jumps over the lazy dog 以及更长的句子触发自动换行。";
        let p2 = "第二段包含行内 `code_span()` 与 **粗体** 的展示；点击、拖选、双击、三击与中文输入法都在同一画布上验证。";
        let mut blocks = vec![
            Block::styled(Kind::Heading(1), "所见即所得编辑器原型", Vec::new()),
            Block::styled(
                Kind::Paragraph,
                p1,
                vec![StyleRun {
                    range: styled_range(p1, "富文本编辑层"),
                    bold: true,
                    code: false,
                }],
            ),
            Block::styled(
                Kind::Paragraph,
                p2,
                vec![
                    StyleRun {
                        range: styled_range(p2, "code_span()"),
                        bold: false,
                        code: true,
                    },
                    StyleRun {
                        range: styled_range(p2, "粗体"),
                        bold: true,
                        code: false,
                    },
                ],
            ),
            Block::styled(
                Kind::Code,
                "fn main() {\n    println!(\"Aimio WYSIWYG\");\n}",
                Vec::new(),
            ),
            Block::table(vec![
                vec!["栏目", "说明", "备注"],
                vec!["段落", "富文本折行", "命中/光标/选区"],
                vec!["表格", "单元格直接编辑", "Tab 导航"],
            ]),
        ];
        for i in 0..30 {
            blocks.push(Block::paragraph(format!(
                "第 {i} 段填充文本：用于验证滚动跟随、窗口化绘制与长文档下的帧耗预算。The layout engine only paints visible blocks."
            )));
        }
        let mut lab = Self::from_blocks(blocks, dark);
        lab.caret = Pos {
            block: 1,
            cell: 0,
            offset: 0,
        };
        lab.anchor = lab.caret;
        lab
    }

    fn bench(target_bytes: usize, dark: bool) -> Self {
        let para = "上一节我们讨论了富文档模型与 Markdown 往返的边界条件。The quick brown fox jumps over the lazy dog, and a second clause keeps the line long enough to wrap across multiple visual lines in the test viewport.";
        let mut blocks = Vec::new();
        let mut total = 0usize;
        let mut section = 0usize;
        while total < target_bytes {
            let heading = format!("第 {section} 节 基准段落");
            total += heading.len();
            blocks.push(Block::styled(Kind::Heading(2), heading, Vec::new()));
            let bold = "富文档模型".to_owned();
            let start = para.find(&bold).unwrap_or(0);
            total += para.len();
            blocks.push(Block::styled(
                Kind::Paragraph,
                para,
                vec![StyleRun {
                    range: start..start + bold.len(),
                    bold: true,
                    code: false,
                }],
            ));
            if section.is_multiple_of(3) {
                let code = "fn render(blocks: &[Block], viewport: Range<f32>) -> usize {\n    blocks.iter().filter(|b| b.y < viewport.end).count()\n}";
                total += code.len();
                blocks.push(Block::styled(Kind::Code, code, Vec::new()));
            }
            if section.is_multiple_of(5) {
                let table = Block::table(vec![
                    vec!["项目", "结果", "备注"],
                    vec!["折行", "UAX#14", "中英混排"],
                    vec!["帧耗", "<16.7ms", "只看可见块"],
                ]);
                for row in &table.cells {
                    for cell in row {
                        total += cell.len();
                    }
                }
                blocks.push(table);
            }
            section += 1;
        }
        let mut lab = Self::from_blocks(blocks, dark);
        lab.caret = Pos {
            block: 1,
            cell: 0,
            offset: 0,
        };
        lab.anchor = lab.caret;
        lab
    }

    fn total_bytes(&self) -> usize {
        self.blocks
            .iter()
            .map(|b| {
                b.text.len()
                    + b.cells
                        .iter()
                        .flat_map(|row| row.iter())
                        .map(String::len)
                        .sum::<usize>()
            })
            .sum()
    }

    // -----------------------------------------------------------------------
    // 排版缓存
    // -----------------------------------------------------------------------

    fn ensure_layout(&mut self, fonts: &FontSystem, theme: &Theme, width: f32) {
        for block in &mut self.blocks {
            let stale = block.layout.is_none()
                || block.laid_rev != block.rev
                || (block.laid_width - width).abs() > 0.01;
            if stale {
                let layout = layout_block(block, fonts, theme, width);
                block.layout = Some(layout);
                block.laid_rev = block.rev;
                block.laid_width = width;
            }
        }
        self.block_ys.clear();
        let mut y = 0.0;
        for block in &self.blocks {
            self.block_ys.push(y);
            y += block.layout.as_ref().map_or(0.0, |l| l.height);
        }
        self.content_h = y + PAD_BOTTOM;
    }

    fn layout_is_fresh(&self, index: usize) -> bool {
        self.block_ys.len() == self.blocks.len()
            && self
                .blocks
                .get(index)
                .is_some_and(|b| b.layout.is_some() && b.laid_rev == b.rev)
    }

    // -----------------------------------------------------------------------
    // 几何
    // -----------------------------------------------------------------------

    fn hit_pos(&self, fonts: &FontSystem, content_x: f32, content_y: f32) -> Pos {
        if self.blocks.is_empty() {
            return Pos::default();
        }
        let mut index = self
            .block_ys
            .partition_point(|&y| y <= content_y)
            .saturating_sub(1);
        if index >= self.blocks.len() {
            index = self.blocks.len() - 1;
        }
        let block = &self.blocks[index];
        let Some(layout) = block.layout.as_ref() else {
            return Pos {
                block: index,
                ..Pos::default()
            };
        };
        let origin_y = self.block_ys.get(index).copied().unwrap_or(0.0);
        let local_y = content_y - origin_y;
        if matches!(block.kind, Kind::Table)
            && let Some(table) = &layout.table
        {
            let ty = (local_y - layout.pad_top).max(0.0);
            let (row, row_top) = locate(&table.row_h, ty);
            let (col, col_left) = locate(&table.col_w, (content_x - self.col_x).max(0.0));
            let cols = table.cols.max(1);
            let cell = (row * cols + col).min(block.rows() * cols - 1);
            let text = block.cell_text(cell);
            let font = Font::ui(layout.font_size);
            let spans = vec![(0..text.len(), font)];
            let lines = table.cells.get(cell).map(Vec::as_slice).unwrap_or(&[]);
            let x = content_x - self.col_x - col_left - layout::CELL_PAD;
            let y = ty - row_top - layout::CELL_PAD;
            let offset = hit_lines(fonts, text, &spans, lines, table.line_h, x, y);
            return Pos {
                block: index,
                cell,
                offset,
            };
        }
        let x = content_x - self.col_x - layout.pad_left;
        let y = local_y - layout.pad_top;
        let offset = hit_lines(
            fonts,
            &block.text,
            &layout.spans,
            &layout.lines,
            layout.line_h,
            x,
            y,
        );
        Pos {
            block: index,
            cell: 0,
            offset,
        }
    }

    fn caret_geom(&self, measure: &dyn Fn(Font, &str) -> f32, pos: Pos) -> Option<(f32, f32, f32)> {
        let pos = self.clamped_pos(pos);
        if !self.layout_is_fresh(pos.block) {
            return None;
        }
        let block = self.blocks.get(pos.block)?;
        let layout = block.layout.as_ref()?;
        let origin_y = *self.block_ys.get(pos.block)?;
        if matches!(block.kind, Kind::Table)
            && let Some(table) = layout.table.as_ref()
        {
            let cols = table.cols.max(1);
            let cell = pos.cell.min(block.rows() * cols - 1);
            let (row, col) = block.cell_rc(cell);
            let cell_text = block.cell_text(cell);
            let font = Font::ui(layout.font_size);
            let spans = vec![(0..cell_text.len(), font)];
            let lines = table.cells.get(cell)?;
            let (_, line) = line_for_offset(lines, pos.offset);
            let start = line.range.start.min(cell_text.len());
            let end = pos.offset.clamp(start, line.range.end.min(cell_text.len()));
            let x = measure_range(measure, &spans, cell_text, start..end);
            let row_top: f32 = table.row_h.iter().take(row).sum();
            let col_left: f32 = table.col_w.iter().take(col).sum();
            let cx = self.col_x + col_left + layout::CELL_PAD + x;
            let cy = origin_y + layout.pad_top + row_top + layout::CELL_PAD + line.top;
            return Some((cx, cy, table.line_h));
        }
        let (_, line) = line_for_offset(&layout.lines, pos.offset);
        let start = line.range.start.min(block.text.len());
        let end = pos
            .offset
            .clamp(start, line.range.end.min(block.text.len()));
        let x = measure_range(measure, &layout.spans, &block.text, start..end);
        let cx = self.col_x + layout.pad_left + x;
        let cy = origin_y + layout.pad_top + line.top;
        Some((cx, cy, layout.line_h))
    }

    fn clamped_pos(&self, pos: Pos) -> Pos {
        if self.blocks.is_empty() {
            return Pos::default();
        }
        let block = pos.block.min(self.blocks.len() - 1);
        let data = &self.blocks[block];
        let is_table = matches!(data.kind, Kind::Table);
        let cell_count = (data.rows() * data.cols()).max(1);
        let cell = if is_table {
            pos.cell.min(cell_count - 1)
        } else {
            0
        };
        let text = if is_table {
            data.cell_text(cell)
        } else {
            data.text.as_str()
        };
        let offset = clamp_offset(text, pos.offset);
        Pos {
            block,
            cell,
            offset,
        }
    }

    fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    fn ordered_selection(&self) -> (Pos, Pos) {
        let a = self.clamped_pos(self.anchor);
        let b = self.clamped_pos(self.caret);
        if a <= b { (a, b) } else { (b, a) }
    }

    /// 某块内与当前选区相交的 `(cell, 字节范围)`；非表格块 cell 恒为 0。
    fn block_selection_parts(&self, index: usize) -> Vec<(usize, std::ops::Range<usize>)> {
        if !self.has_selection() {
            return Vec::new();
        }
        let (start, end) = self.ordered_selection();
        if index < start.block || index > end.block {
            return Vec::new();
        }
        let block = &self.blocks[index];
        if matches!(block.kind, Kind::Table) {
            let cols = block.cols();
            let count = (block.rows() * cols).max(1);
            let first = if index == start.block {
                start.cell.min(count - 1)
            } else {
                0
            };
            let last = if index == end.block {
                end.cell.min(count - 1)
            } else {
                count - 1
            };
            let mut parts = Vec::new();
            for cell in first..=last {
                let text = block.cell_text(cell);
                let len = text.len();
                let from = if index == start.block && cell == start.cell {
                    start.offset.min(len)
                } else {
                    0
                };
                let to = if index == end.block && cell == end.cell {
                    end.offset.min(len)
                } else {
                    len
                };
                if from < to {
                    parts.push((cell, from..to));
                }
            }
            parts
        } else {
            let len = block.text.len();
            let from = if index == start.block {
                start.offset.min(len)
            } else {
                0
            };
            let to = if index == end.block {
                end.offset.min(len)
            } else {
                len
            };
            if from < to {
                vec![(0, from..to)]
            } else {
                Vec::new()
            }
        }
    }

    // -----------------------------------------------------------------------
    // 编辑
    // -----------------------------------------------------------------------

    fn text_at(&self, pos: Pos) -> &str {
        let pos = self.clamped_pos(pos);
        let block = &self.blocks[pos.block];
        if matches!(block.kind, Kind::Table) {
            block.cell_text(pos.cell)
        } else {
            &block.text
        }
    }

    fn set_caret(&mut self, pos: Pos, shift: bool) {
        let pos = self.clamped_pos(pos);
        if shift {
            self.caret = pos;
        } else {
            self.caret = pos;
            self.anchor = pos;
        }
        self.follow = true;
    }

    fn insert_text(&mut self, raw: &str) {
        let text = raw.replace("\r\n", "\n").replace('\r', "\n");
        if text.is_empty() {
            return;
        }
        if self.has_selection() {
            self.delete_selection();
        }
        let pos = self.clamped_pos(self.caret);
        let block = &mut self.blocks[pos.block];
        let mut new_offset = pos.offset;
        if matches!(block.kind, Kind::Table) {
            let (row, col) = block.cell_rc(pos.cell);
            if let Some(cell) = block.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
                let at = clamp_offset(cell, pos.offset);
                cell.insert_str(at, &text);
                new_offset = at + text.len();
            }
        } else {
            let at = clamp_offset(&block.text, pos.offset);
            block.text.insert_str(at, &text);
            new_offset = at + text.len();
            block.runs.clear();
        }
        block.touch();
        self.caret = Pos {
            offset: new_offset,
            ..pos
        };
        self.anchor = self.caret;
        self.follow = true;
        self.preferred_x = None;
    }

    fn delete_selection(&mut self) -> bool {
        let (start, end) = self.ordered_selection();
        if start == end {
            self.caret = start;
            self.anchor = start;
            return false;
        }
        let start_table = matches!(self.blocks[start.block].kind, Kind::Table);
        let end_table = matches!(self.blocks[end.block].kind, Kind::Table);
        if !start_table && !end_table {
            let (s, e, suffix) = {
                let end_text = &self.blocks[end.block].text;
                let e = clamp_offset(end_text, end.offset);
                let start_text = &self.blocks[start.block].text;
                let s = clamp_offset(start_text, start.offset);
                (s, e, end_text[e..].to_owned())
            };
            let _ = e;
            {
                let block = &mut self.blocks[start.block];
                block.text.truncate(s);
                block.text.push_str(&suffix);
                block.runs.clear();
                block.touch();
            }
            self.blocks.drain(start.block + 1..=end.block);
            self.caret = Pos { offset: s, ..start };
            self.anchor = self.caret;
            self.follow = true;
            return true;
        }
        if start_table && end_table && start.block == end.block {
            let block = &mut self.blocks[start.block];
            let cols = block.cols();
            let first = start.cell.min((block.rows() * cols).saturating_sub(1));
            let last = end.cell.min((block.rows() * cols).saturating_sub(1));
            for cell in first..=last {
                let (row, col) = (cell / cols, cell % cols);
                if let Some(text) = block.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
                    if first == last {
                        let s = clamp_offset(text, start.offset);
                        let e = clamp_offset(text, end.offset).max(s);
                        text.replace_range(s..e, "");
                    } else if cell == first {
                        let s = clamp_offset(text, start.offset);
                        text.truncate(s);
                    } else if cell == last {
                        let e = clamp_offset(text, end.offset);
                        text.replace_range(0..e, "");
                    } else {
                        text.clear();
                    }
                }
            }
            block.touch();
            self.caret = start;
            self.anchor = start;
            self.follow = true;
            return true;
        }
        // 表格涉及的跨块选区（原型范围外）：仅删除光标块内选区并收拢。
        let pos = self.clamped_pos(self.caret);
        let block = &mut self.blocks[pos.block];
        if matches!(block.kind, Kind::Table) {
            let (row, col) = block.cell_rc(pos.cell);
            if let Some(text) = block.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
                let at = clamp_offset(text, pos.offset);
                let len = text.len();
                text.replace_range(at..len, "");
            }
        } else {
            let at = clamp_offset(&block.text, pos.offset);
            let len = block.text.len();
            block.text.replace_range(at..len, "");
            block.runs.clear();
        }
        block.touch();
        self.caret = pos;
        self.anchor = pos;
        self.follow = true;
        true
    }

    fn delete_char(&mut self, back: bool) {
        if self.has_selection() {
            self.delete_selection();
            return;
        }
        let pos = self.clamped_pos(self.caret);
        if back && pos.cell == 0 && pos.offset == 0 && self.merge_back() {
            return;
        }
        let block = &mut self.blocks[pos.block];
        let mut new_offset = pos.offset;
        if matches!(block.kind, Kind::Table) {
            let (row, col) = block.cell_rc(pos.cell);
            if let Some(text) = block.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
                let at = clamp_offset(text, pos.offset);
                let range = if back {
                    prev_boundary(text, at)..at
                } else {
                    at..next_boundary(text, at)
                };
                if range.is_empty() {
                    return;
                }
                new_offset = range.start;
                text.replace_range(range, "");
            }
        } else {
            let at = clamp_offset(&block.text, pos.offset);
            let range = if back {
                prev_boundary(&block.text, at)..at
            } else {
                at..next_boundary(&block.text, at)
            };
            if range.is_empty() {
                return;
            }
            new_offset = range.start;
            block.text.replace_range(range, "");
            block.runs.clear();
        }
        block.touch();
        self.caret = Pos {
            offset: new_offset,
            ..pos
        };
        self.anchor = self.caret;
        self.follow = true;
        self.preferred_x = None;
    }

    fn merge_back(&mut self) -> bool {
        let pos = self.clamped_pos(self.caret);
        if pos.block == 0 || pos.cell != 0 || pos.offset != 0 {
            return false;
        }
        let current_table = matches!(self.blocks[pos.block].kind, Kind::Table);
        let prev_table = matches!(self.blocks[pos.block - 1].kind, Kind::Table);
        if current_table || prev_table {
            return false;
        }
        let tail = self.blocks[pos.block].text.clone();
        let prev = &mut self.blocks[pos.block - 1];
        let len = prev.text.len();
        prev.text.push_str(&tail);
        prev.runs.clear();
        prev.touch();
        self.blocks.remove(pos.block);
        self.caret = Pos {
            block: pos.block - 1,
            cell: 0,
            offset: len,
        };
        self.anchor = self.caret;
        self.follow = true;
        true
    }

    fn split_block(&mut self) {
        if self.has_selection() {
            self.delete_selection();
        }
        let pos = self.clamped_pos(self.caret);
        if matches!(self.blocks[pos.block].kind, Kind::Table) {
            return;
        }
        let block = &mut self.blocks[pos.block];
        let at = clamp_offset(&block.text, pos.offset);
        let tail = block.text.split_off(at);
        block.runs.clear();
        block.touch();
        let kind = match block.kind {
            Kind::Heading(_) => Kind::Paragraph,
            other => other,
        };
        self.blocks
            .insert(pos.block + 1, Block::new(kind, tail, Vec::new()));
        self.caret = Pos {
            block: pos.block + 1,
            cell: 0,
            offset: 0,
        };
        self.anchor = self.caret;
        self.follow = true;
        self.preferred_x = None;
    }

    fn select_word_at(&mut self, pos: Pos) {
        let pos = self.clamped_pos(pos);
        let text = self.text_at(pos).to_owned();
        let offset = clamp_offset(&text, pos.offset);
        let class = |ch: char| {
            if ch.is_whitespace() {
                0u8
            } else if ch.is_alphanumeric() || ch == '_' {
                1
            } else {
                2
            }
        };
        let before = text[..offset].chars().next_back();
        let after = text[offset..].chars().next();
        let kind = match before.map(class) {
            Some(c) if c != 0 => c,
            _ => after.map(class).unwrap_or(0),
        };
        let mut start = offset;
        let mut end = offset;
        while let Some(ch) = text[..start].chars().next_back() {
            if class(ch) != kind {
                break;
            }
            start -= ch.len_utf8();
        }
        while let Some(ch) = text[end..].chars().next() {
            if class(ch) != kind {
                break;
            }
            end += ch.len_utf8();
        }
        self.anchor = Pos {
            offset: start,
            ..pos
        };
        self.caret = Pos { offset: end, ..pos };
        self.preferred_x = None;
    }

    fn select_block_at(&mut self, pos: Pos) {
        let pos = self.clamped_pos(pos);
        let block = &self.blocks[pos.block];
        if matches!(block.kind, Kind::Table) {
            let count = (block.rows() * block.cols()).max(1);
            let last = count - 1;
            let len = block.cell_text(last).len();
            self.anchor = Pos {
                block: pos.block,
                cell: 0,
                offset: 0,
            };
            self.caret = Pos {
                block: pos.block,
                cell: last,
                offset: len,
            };
        } else {
            self.anchor = Pos {
                block: pos.block,
                cell: 0,
                offset: 0,
            };
            self.caret = Pos {
                block: pos.block,
                cell: 0,
                offset: block.text.len(),
            };
        }
        self.preferred_x = None;
    }

    fn select_all(&mut self) {
        let last_block = self.blocks.len().saturating_sub(1);
        let block = &self.blocks[last_block];
        let (cell, offset) = if matches!(block.kind, Kind::Table) {
            let last_cell = (block.rows() * block.cols()).saturating_sub(1);
            (last_cell, block.cell_text(last_cell).len())
        } else {
            (0, block.text.len())
        };
        self.anchor = Pos {
            block: 0,
            cell: 0,
            offset: 0,
        };
        self.caret = Pos {
            block: last_block,
            cell,
            offset,
        };
        self.follow = true;
    }

    fn move_horizontal(&mut self, right: bool, shift: bool) {
        if self.has_selection() && !shift {
            let (start, end) = self.ordered_selection();
            self.set_caret(if right { end } else { start }, false);
            self.preferred_x = None;
            return;
        }
        let pos = self.clamped_pos(self.caret);
        let text = self.text_at(pos).to_owned();
        let at = clamp_offset(&text, pos.offset);
        let offset = if right {
            next_boundary(&text, at)
        } else {
            prev_boundary(&text, at)
        };
        self.set_caret(Pos { offset, ..pos }, shift);
        self.preferred_x = None;
    }

    fn move_vertical(&mut self, fonts: &FontSystem, down: bool, shift: bool) {
        let measure = |font: Font, s: &str| fonts.measure(font, s);
        let pos = self.clamped_pos(self.caret);
        let Some((cx, cy, _)) = self.caret_geom(&measure, pos) else {
            return;
        };
        let px = self.preferred_x.unwrap_or(cx);
        let block = &self.blocks[pos.block];
        let Some(layout) = block.layout.as_ref() else {
            return;
        };
        let origin_y = self.block_ys[pos.block];
        if matches!(block.kind, Kind::Table)
            && let Some(table) = layout.table.as_ref()
        {
            // 表格内上下移动：同列下一行/上一行。
            let cols = table.cols.max(1);
            let cell = pos.cell.min(block.rows() * cols - 1);
            let row = cell / cols;
            let col = cell % cols;
            let target_row = if down { row + 1 } else { row.saturating_sub(1) };
            let moved = if down {
                if target_row < block.rows() {
                    Some(target_row)
                } else {
                    None
                }
            } else if row > 0 {
                Some(target_row)
            } else {
                None
            };
            if let Some(target_row) = moved {
                let cell = target_row * cols + col;
                let len = block.cell_text(cell).len();
                self.set_caret(
                    Pos {
                        block: pos.block,
                        cell,
                        offset: len,
                    },
                    shift,
                );
                self.preferred_x = Some(px);
                return;
            }
            // 已到表格首/末行：落出表格到相邻块（走下方跨块分支）。
        }
        let rel = (cy - origin_y - layout.pad_top).max(0.0);
        let line_idx = (rel / layout.line_h).floor() as usize;
        let target = if down {
            line_idx + 1
        } else {
            line_idx.checked_sub(1).unwrap_or(line_idx)
        };
        if target < layout.lines.len() && target != line_idx {
            let line = &layout.lines[target];
            let text = &block.text;
            let font_fallback = Font::ui(layout.font_size);
            let mut acc = 0.0f32;
            let mut offset = line.range.start;
            let x_local = px - self.col_x - layout.pad_left;
            for ch in text[line.range.clone()].chars() {
                let font = font_at(&layout.spans, offset, font_fallback);
                let mut buf = [0u8; 4];
                let w = fonts.measure(font, ch.encode_utf8(&mut buf));
                if x_local < acc + w / 2.0 {
                    break;
                }
                acc += w;
                offset += ch.len_utf8();
            }
            self.set_caret(
                Pos {
                    block: pos.block,
                    cell: 0,
                    offset,
                },
                shift,
            );
            self.preferred_x = Some(px);
            return;
        }
        // 跨块移动：到下一块块首 / 上一块块尾。
        if down && pos.block + 1 < self.blocks.len() {
            let next = pos.block + 1;
            self.set_caret(
                Pos {
                    block: next,
                    cell: 0,
                    offset: 0,
                },
                shift,
            );
        } else if !down && pos.block > 0 {
            let prev = pos.block - 1;
            let prev_block = &self.blocks[prev];
            let (cell, offset) = if matches!(prev_block.kind, Kind::Table) {
                let last = (prev_block.rows() * prev_block.cols()).saturating_sub(1);
                (last, prev_block.cell_text(last).len())
            } else {
                (0, prev_block.text.len())
            };
            self.set_caret(
                Pos {
                    block: prev,
                    cell,
                    offset,
                },
                shift,
            );
        }
        self.preferred_x = Some(px);
    }

    fn move_line_edge(&mut self, end: bool, shift: bool) {
        let pos = self.clamped_pos(self.caret);
        if !self.layout_is_fresh(pos.block) {
            return;
        }
        let block = &self.blocks[pos.block];
        let Some(layout) = block.layout.as_ref() else {
            return;
        };
        if matches!(block.kind, Kind::Table)
            && let Some(table) = layout.table.as_ref()
        {
            let cols = table.cols.max(1);
            let cell = pos.cell.min(block.rows() * cols - 1);
            let lines = table.cells.get(cell);
            if let Some(lines) = lines {
                let (_, line) = line_for_offset(lines, pos.offset);
                let offset = if end {
                    line.range.end
                } else {
                    line.range.start
                };
                self.set_caret(Pos { offset, ..pos }, shift);
            }
            return;
        }
        let (_, line) = line_for_offset(&layout.lines, pos.offset);
        let offset = if end {
            line.range.end
        } else {
            line.range.start
        };
        self.set_caret(Pos { offset, ..pos }, shift);
    }

    fn move_table_cell(&mut self, forward: bool) {
        let pos = self.clamped_pos(self.caret);
        let block = &self.blocks[pos.block];
        if !matches!(block.kind, Kind::Table) {
            return;
        }
        let count = (block.rows() * block.cols()).max(1);
        let next = if forward {
            (pos.cell + 1).min(count - 1)
        } else {
            pos.cell.saturating_sub(1)
        };
        self.set_caret(
            Pos {
                cell: next,
                offset: 0,
                ..pos
            },
            false,
        );
    }

    // -----------------------------------------------------------------------
    // 输入
    // -----------------------------------------------------------------------

    fn handle_input(
        &mut self,
        ui: &mut Ui<'_>,
        canvas: &cpui::Response,
        scroll_resp: &cpui::Response,
        fonts: &FontSystem,
    ) {
        let pointer = ui.input().pointer;
        let pressed = ui.input().pressed;
        let down = ui.input().down;
        let shift = ui.input().shift;
        let focused = canvas.focused();
        self.focused = focused;
        let rect = canvas.rect();

        if let Some(pt) = pointer {
            let content_x = pt.0 - rect.x;
            let content_y = pt.1 - rect.y;
            if pressed && canvas.pressed() {
                ui.focus(canvas);
                self.focused = true;
                let pos = self.hit_pos(fonts, content_x, content_y);
                self.caret = pos;
                self.anchor = pos;
                self.dragging = true;
                self.drag_anchor = Some(pos);
                self.preferred_x = None;
            } else if self.dragging && down {
                // 视口上下边缘拖选自动滚动。
                let edge = 28.0;
                let view_h = self.view_h.max(1.0);
                let mut offset = ui.scroll_offset(scroll_resp);
                if pt.1 < edge {
                    offset = (offset - 24.0).max(0.0);
                    ui.set_scroll_offset(scroll_resp, offset);
                    ui.request_repaint();
                } else if pt.1 > view_h - edge {
                    offset += 24.0;
                    ui.set_scroll_offset(scroll_resp, offset);
                    ui.request_repaint();
                }
                let pos = self.hit_pos(fonts, content_x, content_y);
                if let Some(anchor) = self.drag_anchor {
                    self.anchor = anchor;
                    self.caret = self.clamped_pos(pos);
                }
            }
            if !down && self.dragging {
                self.dragging = false;
                self.drag_anchor = None;
            }
        }
        if canvas.hovered() {
            ui.set_cursor(CursorIcon::Text);
        }
        if canvas.clicked() {
            let pos = pointer.map_or(self.caret, |pt| {
                self.hit_pos(fonts, pt.0 - rect.x, pt.1 - rect.y)
            });
            if canvas.clicks() >= 3 {
                self.select_block_at(pos);
            } else if canvas.double_clicked() {
                self.select_word_at(pos);
            }
        }

        if focused {
            self.last_preedit = ui
                .ime_on(canvas)
                .map(|ime| ime.preedit().to_owned())
                .unwrap_or_default();
            let incoming = ui
                .ime_on(canvas)
                .map(|ime| ime.text().to_owned())
                .unwrap_or_default();
            if !incoming.is_empty() {
                self.insert_text(&incoming);
            }
            let keys: Vec<Key> = ui.input().keys.clone();
            let mut clear_focus = false;
            for key in keys {
                match key {
                    Key::Left | Key::Right => self.move_horizontal(key == Key::Right, shift),
                    Key::Up | Key::Down => self.move_vertical(fonts, key == Key::Down, shift),
                    Key::Home | Key::End => self.move_line_edge(key == Key::End, shift),
                    Key::Backspace => self.delete_char(true),
                    Key::Delete => self.delete_char(false),
                    Key::Enter => {
                        let pos = self.clamped_pos(self.caret);
                        match self.blocks[pos.block].kind {
                            Kind::Table => self.move_table_cell(true),
                            Kind::Code => self.insert_text("\n"),
                            _ => self.split_block(),
                        }
                    }
                    Key::Tab => {
                        let pos = self.clamped_pos(self.caret);
                        match self.blocks[pos.block].kind {
                            Kind::Table => self.move_table_cell(!shift),
                            Kind::Code => self.insert_text("    "),
                            _ => {}
                        }
                        ui.take_key(Key::Tab);
                    }
                    Key::SelectAll => self.select_all(),
                    Key::Escape => clear_focus = true,
                    _ => {}
                }
            }
            if clear_focus {
                ui.clear_focus();
                self.focused = false;
            }
        } else {
            self.last_preedit.clear();
        }
    }

    fn follow_caret(&mut self, ui: &mut Ui<'_>, scroll_resp: &cpui::Response, fonts: &FontSystem) {
        if !self.follow || self.view_h <= 1.0 {
            return;
        }
        let measure = |font: Font, s: &str| fonts.measure(font, s);
        let Some((_, cy, ch)) = self.caret_geom(&measure, self.caret) else {
            return;
        };
        self.follow = false;
        let offset = ui.scroll_offset(scroll_resp);
        let margin = ch.max(16.0);
        let target = if cy - margin < offset {
            (cy - margin).max(0.0)
        } else if cy + ch + margin > offset + self.view_h {
            cy + ch + margin - self.view_h
        } else {
            offset
        };
        if (target - offset).abs() > 0.5 {
            ui.set_scroll_offset(scroll_resp, target);
        }
    }

    // -----------------------------------------------------------------------
    // 绘制
    // -----------------------------------------------------------------------

    fn paint(&self, p: &mut Painter<'_>, theme: &Theme, caret_visible: bool) {
        let visible_top = self.view_offset;
        let visible_bottom = self.view_offset + self.view_h.max(1.0);
        for index in 0..self.blocks.len() {
            let block = &self.blocks[index];
            let Some(layout) = block.layout.as_ref() else {
                continue;
            };
            let Some(&origin_y) = self.block_ys.get(index) else {
                continue;
            };
            if origin_y + layout.height < visible_top {
                continue;
            }
            if origin_y > visible_bottom {
                break;
            }
            if matches!(block.kind, Kind::Table) {
                self.paint_table(p, index, block, layout, origin_y, theme, caret_visible);
            } else {
                self.paint_text_block(p, index, block, layout, origin_y, theme, caret_visible);
            }
        }
    }

    fn paint_caret(
        &self,
        p: &mut Painter<'_>,
        theme: &Theme,
        pos: Pos,
        font: Font,
        caret_visible: bool,
    ) {
        let preedit = match p.ime() {
            Some(ime) => ime.preedit().to_owned(),
            None => return,
        };
        let geom = {
            let measure = |f: Font, s: &str| p.measure(f, s);
            self.caret_geom(&measure, pos)
        };
        let Some((cx, cy, ch)) = geom else {
            return;
        };
        let mut caret_x = cx;
        if !preedit.is_empty() {
            let color = theme.muted_foreground;
            p.text(font, (cx, cy), &preedit, color);
            let width = p.measure(font, &preedit);
            let underline = cy + ch - 1.5;
            p.line((cx, underline), (cx + width, underline), 1.0, color);
            caret_x = cx + width;
        }
        p.ime_caret(Rect::new(caret_x, cy, 2.0, ch));
        if caret_visible {
            p.rect(Rect::new(caret_x, cy, 2.0, ch), theme.foreground);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_text_block(
        &self,
        p: &mut Painter<'_>,
        index: usize,
        block: &Block,
        layout: &BlockLayout,
        origin_y: f32,
        theme: &Theme,
        caret_visible: bool,
    ) {
        let content_top = origin_y + layout.pad_top;
        let content_left = self.col_x + layout.pad_left;
        if matches!(block.kind, Kind::Code) {
            let rect = Rect::new(
                self.col_x,
                origin_y + 2.0,
                self.col_w,
                (layout.height - layout::GAP - 4.0).max(1.0),
            );
            p.rounded(rect, 6.0, theme.muted);
        }
        // 选区底。
        for (_, range) in self.block_selection_parts(index) {
            for line in &layout.lines {
                let lo = range.start.max(line.range.start);
                let hi = range.end.min(line.range.end);
                if lo >= hi {
                    continue;
                }
                let (x1, x2) = {
                    let measure = |f: Font, s: &str| p.measure(f, s);
                    (
                        measure_range(&measure, &layout.spans, &block.text, line.range.start..lo),
                        measure_range(&measure, &layout.spans, &block.text, line.range.start..hi),
                    )
                };
                p.rect(
                    Rect::new(
                        content_left + x1,
                        content_top + line.top,
                        x2 - x1,
                        layout.line_h,
                    ),
                    theme.selection,
                );
            }
        }
        // 文本。
        for line in &layout.lines {
            let mut x = content_left;
            for (span_range, font) in &layout.spans {
                let lo = line.range.start.max(span_range.start);
                let hi = line.range.end.min(span_range.end);
                if lo >= hi {
                    continue;
                }
                let slice = &block.text[lo..hi];
                p.text(*font, (x, content_top + line.top), slice, theme.foreground);
                x += p.measure(*font, slice);
            }
        }
        if self.focused && self.caret.block == index {
            let fallback = Font::ui(layout.font_size);
            let font = font_at(&layout.spans, self.caret.offset, fallback);
            self.paint_caret(p, theme, self.caret, font, caret_visible);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_table(
        &self,
        p: &mut Painter<'_>,
        index: usize,
        block: &Block,
        layout: &BlockLayout,
        origin_y: f32,
        theme: &Theme,
        caret_visible: bool,
    ) {
        let Some(table) = layout.table.as_ref() else {
            return;
        };
        let table_top = origin_y + layout.pad_top;
        let total_h: f32 = table.row_h.iter().sum();
        p.rect(
            Rect::new(self.col_x, table_top, self.col_w, total_h),
            theme.surface,
        );
        // 网格线。
        let mut x = self.col_x;
        p.line((x, table_top), (x, table_top + total_h), 1.0, theme.border);
        for width in &table.col_w {
            x += width;
            p.line((x, table_top), (x, table_top + total_h), 1.0, theme.border);
        }
        let mut y = table_top;
        p.line(
            (self.col_x, y),
            (self.col_x + self.col_w, y),
            1.0,
            theme.border,
        );
        for height in &table.row_h {
            y += height;
            p.line(
                (self.col_x, y),
                (self.col_x + self.col_w, y),
                1.0,
                theme.border,
            );
        }
        let parts = self.block_selection_parts(index);
        let cols = table.cols.max(1);
        let font = Font::ui(layout.font_size);
        let mut row_y = table_top;
        for (row_index, row) in block.cells.iter().enumerate() {
            let mut col_x = self.col_x;
            for col in 0..cols {
                let cell_idx = row_index * cols + col;
                let text = row.get(col).map_or("", String::as_str);
                let col_w = table.col_w.get(col).copied().unwrap_or(0.0);
                let lines = table.cells.get(cell_idx).map(Vec::as_slice).unwrap_or(&[]);
                let spans = vec![(0..text.len(), font)];
                let cell_left = col_x + layout::CELL_PAD;
                let cell_top = row_y + layout::CELL_PAD;
                if let Some((_, range)) = parts.iter().find(|(cell, _)| *cell == cell_idx) {
                    for line in lines {
                        let lo = range.start.max(line.range.start);
                        let hi = range.end.min(line.range.end);
                        if lo >= hi {
                            continue;
                        }
                        let (x1, x2) = {
                            let measure = |f: Font, s: &str| p.measure(f, s);
                            (
                                measure_range(&measure, &spans, text, line.range.start..lo),
                                measure_range(&measure, &spans, text, line.range.start..hi),
                            )
                        };
                        p.rect(
                            Rect::new(cell_left + x1, cell_top + line.top, x2 - x1, table.line_h),
                            theme.selection,
                        );
                    }
                }
                for line in lines {
                    p.text(
                        font,
                        (cell_left, cell_top + line.top),
                        &text[line.range.clone()],
                        theme.foreground,
                    );
                }
                if self.focused && self.caret.block == index && self.caret.cell == cell_idx {
                    self.paint_caret(p, theme, self.caret, font, caret_visible);
                }
                col_x += col_w;
            }
            row_y += table.row_h.get(row_index).copied().unwrap_or(0.0);
        }
    }
}

impl cpui::App for Lab {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let fonts = ui.font_system().clone();
        let theme = ui.theme();
        let window_w = ui.window_size().0;
        let col_w = (window_w - 2.0 * PAD_X).clamp(240.0, layout::MAX_COL);
        let col_x = ((window_w - col_w) / 2.0).round();
        self.col_w = col_w;
        self.col_x = col_x;
        self.ensure_layout(&fonts, &theme, col_w);
        let content_h = self.content_h.max(100.0);
        let elapsed = ui.elapsed().as_millis();
        let caret_visible = elapsed % 1000 < 500;
        let dark = theme.is_dark();
        self.dark = dark;
        let (canvas, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
            let state = &*self;
            ui.canvas(Sizing::FILL, content_h)
                .ime()
                .aria_role(cpui::accesskit::Role::MultilineTextInput)
                .aria_label("WYSIWYG lab editor")
                .paint(|p| state.paint(p, &theme, caret_visible))
        });
        if let Some(metrics) = ui.scroll_metrics(&scroll_resp) {
            self.view_h = metrics.viewport.max(1.0);
        } else {
            self.view_h = ui.window_size().1.max(1.0);
        }
        self.view_offset = ui.scroll_offset(&scroll_resp);
        self.handle_input(ui, &canvas, &scroll_resp, &fonts);
        if self.focused {
            ui.request_repaint_after(Duration::from_millis((500 - elapsed % 500) as u64));
        }
        self.follow_caret(ui, &scroll_resp, &fonts);
    }
}

fn styled_range(text: &str, needle: &str) -> std::ops::Range<usize> {
    let start = text.find(needle).unwrap_or(0);
    start..start + needle.len()
}

fn clamp_offset(text: &str, offset: usize) -> usize {
    let mut at = offset.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn prev_boundary(text: &str, at: usize) -> usize {
    let mut pos = clamp_offset(text, at);
    if pos == 0 {
        return 0;
    }
    pos -= 1;
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn next_boundary(text: &str, at: usize) -> usize {
    let mut pos = clamp_offset(text, at);
    if pos >= text.len() {
        return text.len();
    }
    pos += 1;
    while pos < text.len() && !text.is_char_boundary(pos) {
        pos += 1;
    }
    pos
}

const BUDGET_P95_MS: f64 = 16.7;

fn p95(samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[(samples.len() as f64 * 0.95) as usize - 1]
}

fn harness_for(lab: Lab) -> cpui_test::Harness<Lab> {
    let setup = cpui_test::Setup::new()
        .size(900.0, 600.0)
        .theme(aimio_app::theme(false))
        .fonts(aimio_app::document_fonts())
        .motion(false);
    let mut harness = cpui_test::Harness::with(setup, lab);
    harness.settle();
    harness
}

fn check() -> bool {
    use cpui_test::Role;
    let mut ok = true;
    let mut expect = |name: &str, condition: bool, detail: String| {
        println!("[{name}] {}", if condition { "PASS" } else { "FAIL" });
        if !condition {
            println!("  {detail}");
        }
        ok &= condition;
    };

    // 1) 聚焦 + 输入。
    let mut harness = harness_for(Lab::demo(false));
    let rect = harness.only(Role::MultilineTextInput).rect();
    harness.click_at((rect.x + 160.0, rect.y + 18.0));
    harness.settle();
    let focused = harness.focused().map(|e| e.node.role());
    expect(
        "focus",
        focused == Some(Role::MultilineTextInput),
        format!("focused={focused:?}"),
    );
    harness.type_text("ABC");
    expect(
        "typing",
        harness.app.blocks[0].text.contains("ABC"),
        format!("heading={:?}", harness.app.blocks[0].text),
    );

    // 2) 跨块拖选 + 替换。
    let y1 = rect.y + harness.app.block_ys[1] + 12.0;
    let y2 = rect.y + harness.app.block_ys[2] + 12.0;
    let x = rect.x + harness.app.col_x + 40.0;
    harness.press_at((x, y1));
    harness.move_to((x + 60.0, y2));
    harness.release_at((x + 60.0, y2));
    harness.settle();
    let cross = harness.app.anchor.block != harness.app.caret.block;
    expect(
        "cross-block drag selection",
        cross,
        format!(
            "anchor={:?} caret={:?}",
            harness.app.anchor, harness.app.caret
        ),
    );
    harness.type_text("Q");
    expect(
        "replace cross-block selection",
        harness.app.anchor == harness.app.caret && harness.app.blocks[1].text.contains('Q'),
        format!("block1={:?}", harness.app.blocks[1].text),
    );

    // 3) 双击选词。
    let word_y = rect.y + harness.app.block_ys[1] + 12.0;
    harness.click_at((x, word_y));
    harness.click_at((x, word_y));
    harness.settle();
    expect(
        "double-click word",
        harness.app.has_selection(),
        format!(
            "anchor={:?} caret={:?}",
            harness.app.anchor, harness.app.caret
        ),
    );

    // 4) IME 预编辑 + 提交。
    let ime_y = rect.y + harness.app.block_ys[1] + 12.0;
    harness.click_at((x, ime_y));
    harness.settle();
    let before_preedit = harness.snapshot().pixels.clone();
    harness.compose("zhong");
    let after_preedit = harness.snapshot().pixels.clone();
    let preedit_seen = harness.app.last_preedit == "zhong";
    let preedit_drawn = before_preedit != after_preedit;
    harness.type_text("中文");
    expect(
        "IME preedit + commit",
        preedit_seen && preedit_drawn && harness.app.blocks[1].text.contains("中文"),
        format!(
            "preedit={:?} drawn={preedit_drawn} block1={:?}",
            harness.app.last_preedit, harness.app.blocks[1].text
        ),
    );

    // 5) 代码块编辑。
    let code_index = harness
        .app
        .blocks
        .iter()
        .position(|b| matches!(b.kind, Kind::Code))
        .unwrap_or(0);
    let code_y = rect.y + harness.app.block_ys[code_index] + 18.0;
    harness.click_at((rect.x + harness.app.col_x + 30.0, code_y));
    harness.type_text("!");
    expect(
        "code block edit",
        harness.app.blocks[code_index].text.contains('!'),
        format!("code={:?}", harness.app.blocks[code_index].text),
    );

    // 6) 表格单元格 + Tab 导航。
    let table_index = harness
        .app
        .blocks
        .iter()
        .position(|b| matches!(b.kind, Kind::Table))
        .unwrap_or(0);
    let table_y = rect.y + harness.app.block_ys[table_index] + 18.0;
    let table_x = rect.x + harness.app.col_x + 30.0;
    harness.click_at((table_x, table_y));
    harness.type_text("X");
    harness.key(Key::Tab);
    harness.type_text("Y");
    let table = &harness.app.blocks[table_index];
    let table_ok = table.cell_text(0).contains('X') && table.cell_text(1).contains('Y');
    expect(
        "table cell edit + Tab navigation",
        table_ok,
        format!("cells={:?}", table.cells),
    );

    // 7) 长文档滚动跟随（Down 跨块）+ 拖选自动滚动。
    let mut long = harness_for(Lab::demo(false));
    let rect = long.only(Role::MultilineTextInput).rect();
    long.click_at((rect.x + 160.0, rect.y + 18.0));
    long.settle();
    for _ in 0..50 {
        long.key(Key::Down);
    }
    long.settle();
    let followed = long.app.view_offset > 2.0;
    expect(
        "scroll follows caret",
        followed,
        format!("offset={} caret={:?}", long.app.view_offset, long.app.caret),
    );

    let mut drag = harness_for(Lab::demo(false));
    let rect = drag.only(Role::MultilineTextInput).rect();
    let start = (rect.x + 160.0, rect.y + 18.0);
    drag.press_at(start);
    drag.move_to((start.0 + 40.0, 590.0));
    for _ in 0..10 {
        drag.frame();
    }
    drag.release_at((start.0 + 40.0, 590.0));
    drag.settle();
    let auto_scrolled = drag.app.view_offset > 10.0;
    expect(
        "drag auto-scroll",
        auto_scrolled,
        format!("offset={}", drag.app.view_offset),
    );

    ok
}

fn bench() -> bool {
    let target = 200_000usize;
    let lab = Lab::bench(target, false);
    let bytes = lab.total_bytes();
    let blocks = lab.blocks.len();
    let setup = cpui_test::Setup::new()
        .size(1300.0, 820.0)
        .theme(aimio_app::theme(false))
        .fonts(aimio_app::document_fonts())
        .motion(false);
    let start = Instant::now();
    let mut harness = cpui_test::Harness::with(setup, lab);
    harness.settle();
    let open_ms = start.elapsed().as_secs_f64() * 1000.0;
    let rect = harness.only(cpui_test::Role::MultilineTextInput).rect();
    harness.click_at((rect.x + 260.0, rect.y + 40.0));
    harness.settle();
    for _ in 0..5 {
        harness.frame();
    }
    let mut scroll_ms = Vec::new();
    for i in 0..40 {
        let start = Instant::now();
        harness.scroll_at((650.0, 400.0), 0.0, if i % 2 == 0 { 42.0 } else { -18.0 });
        scroll_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let scroll_end = harness.app.view_offset;
    let mut type_ms = Vec::new();
    for _ in 0..40 {
        let start = Instant::now();
        harness.type_text("a");
        type_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let scroll_p95 = p95(&mut scroll_ms);
    let type_p95 = p95(&mut type_ms);
    let pass = scroll_p95 <= BUDGET_P95_MS && type_p95 <= BUDGET_P95_MS && scroll_end > 0.0;
    println!(
        "wysiwyg bench: bytes={bytes} blocks={blocks} open={open_ms:.1}ms scroll_p95={scroll_p95:.2}ms type_p95={type_p95:.2}ms budget={BUDGET_P95_MS:.1}ms {}",
        if pass { "PASS" } else { "FAIL" }
    );
    println!(
        "  scroll_offset_after_scroll={scroll_end} view_h={}",
        harness.app.view_h
    );
    pass
}

fn main() -> Result<(), cpui::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--check") {
        if !check() {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--bench") {
        if !bench() {
            std::process::exit(1);
        }
        return Ok(());
    }
    let options = cpui::Options::new("Aimio WYSIWYG Lab")
        .size(1100, 780)
        .centered();
    cpui::run(options, Lab::demo(false))
}

//! 选区 Markdown 切片（Phase-11 §4.6）：复制/剪切输出规范 Markdown。
//!
//! - 完整顶层块走 `serialize_block`（标题/列表/引用/代码围栏/GFM 表/公式等）；
//! - 部分块按选区输出行内片段（marks/行内对象/转义）、列表项前缀、引用 `> ` 前缀；
//! - 表格多格选区按行列范围输出 TSV（单格仍输出行内片段）；
//! - 邻块以空行连接（`eol+eol`）。

use crate::document::model::*;

fn clamp_range(text: &str, from: usize, to: usize) -> (usize, usize) {
    let mut f = from.min(text.len());
    while f > 0 && !text.is_char_boundary(f) {
        f -= 1;
    }
    let mut t = to.min(text.len()).max(f);
    while t < text.len() && !text.is_char_boundary(t) {
        t += 1;
    }
    (f, t)
}

/// 从 `RichText` 切出字节范围（对齐字符边界；完整覆盖的行内对象保留，部分覆盖忽略）。
pub(crate) fn rich_text_slice(rich: &RichText, from: usize, to: usize) -> RichText {
    let (from, to) = clamp_range(&rich.text, from, to);
    let mut out = RichText::default();
    if from >= to {
        return out;
    }
    for run in &rich.runs {
        let lo = from.max(run.range.start);
        let hi = to.min(run.range.end);
        if lo >= hi {
            continue;
        }
        if run.marks.inline.is_some() {
            if lo == run.range.start && hi == run.range.end {
                out.push(&OBJECT_CHAR.to_string(), run.marks.clone());
            }
            continue;
        }
        if let Some(slice) = rich.text.get(lo..hi) {
            out.push(slice, run.marks.clone());
        }
    }
    out
}

/// 行内切片 → 规范 Markdown（保留 marks 与完整行内对象，按需转义）。
pub fn rich_text_slice_markdown(rich: &RichText, from: usize, to: usize, eol: Eol) -> String {
    let sub = rich_text_slice(rich, from, to);
    if sub.text.is_empty() {
        return String::new();
    }
    crate::document::inline::inline_markdown(&sub, eol)
}

fn span_of(block: &Block, top_id: BlockId, base: &[u32]) -> Option<(DocPos, DocPos)> {
    let mut first_indices = base.to_vec();
    let first = first_pos_in_block(block, top_id, &mut first_indices)?;
    let mut last_indices = base.to_vec();
    let last = last_pos_in_block(block, top_id, &mut last_indices)?;
    Some((first, last))
}

fn intersects(doc: &RichDoc, span: &(DocPos, DocPos), start: &DocPos, end: &DocPos) -> bool {
    doc.cmp_pos(&span.1, start) == std::cmp::Ordering::Greater
        && doc.cmp_pos(&span.0, end) == std::cmp::Ordering::Less
}

fn covers(doc: &RichDoc, span: &(DocPos, DocPos), start: &DocPos, end: &DocPos) -> bool {
    doc.cmp_pos(start, &span.0) != std::cmp::Ordering::Greater
        && doc.cmp_pos(end, &span.1) != std::cmp::Ordering::Less
}

fn leaf_part(start: &DocPos, end: &DocPos, leaf: &DocPos, len: usize) -> Option<(usize, usize)> {
    let from = if start.block == leaf.block && start.path == leaf.path {
        start.offset.min(len)
    } else {
        0
    };
    let to = if end.block == leaf.block && end.path == leaf.path {
        end.offset.min(len)
    } else {
        len
    };
    (from < to).then_some((from, to))
}

fn escape_alt(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// 剪贴板可读串的图片/链接 url 定界（与导出 `write_link_dest` 同口径，
/// 审计 27·20）：含空格/括号时包 `<>`，否则粘贴解析会断在空白处。
fn readable_dest(url: &str) -> String {
    if url
        .chars()
        .any(|ch| matches!(ch, ' ' | '(' | ')' | '<' | '>'))
    {
        format!("<{}>", url.replace('<', "\\<").replace('>', "\\>"))
    } else {
        url.to_owned()
    }
}

fn object_readable(object: &InlineObject) -> String {
    match object {
        InlineObject::Math(tex) => format!("${tex}$"),
        InlineObject::Image { url, alt, title } => {
            let alt = escape_alt(alt);
            let dest = readable_dest(url);
            match title.as_deref().filter(|title| !title.is_empty()) {
                Some(title) => format!("![{alt}]({dest} \"{}\")", title.replace('"', "\\\"")),
                None => format!("![{alt}]({dest})"),
            }
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => format!(
            "![{}][{}]",
            escape_alt(alt),
            label.as_deref().unwrap_or(identifier)
        ),
        InlineObject::FootnoteRef { identifier, label } => {
            format!("[^{}]", label.as_deref().unwrap_or(identifier))
        }
        InlineObject::RawHtml { raw } => raw.clone(),
        InlineObject::Break { .. } => " ".to_owned(),
    }
}

fn plain_cell_text(rich: &RichText, from: usize, to: usize) -> String {
    let (from, to) = clamp_range(&rich.text, from, to);
    let mut out = String::new();
    for run in &rich.runs {
        let lo = from.max(run.range.start);
        let hi = to.min(run.range.end);
        if lo >= hi {
            continue;
        }
        if let Some(object) = &run.marks.inline {
            if lo == run.range.start && hi == run.range.end {
                out.push_str(&object_readable(object));
            }
            continue;
        }
        if let Some(slice) = rich.text.get(lo..hi) {
            out.push_str(slice);
        }
    }
    out.replace(['\t', '\n', '\r'], " ")
}

fn child_base(base: &[u32], index: usize) -> Vec<u32> {
    let mut out = base.to_vec();
    out.push(index as u32);
    out
}

fn partial_table(
    _doc: &RichDoc,
    block: &Block,
    top_id: BlockId,
    base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<String> {
    let cols = match &block.kind {
        BlockKind::Table { header, .. } => header.len(),
        _ => return None,
    };
    if cols == 0 {
        return None;
    }
    let rows_count = match &block.kind {
        BlockKind::Table { rows, .. } => rows.len(),
        _ => 0,
    };
    let total = cols * (1 + rows_count);
    if total == 0 {
        return None;
    }
    let cell_path = |cell: usize| path_from_indices(base, PlacePath::Cell(cell as u32));
    let mut start_cell = 0usize;
    let mut start_offset = 0usize;
    for cell in 0..total {
        let path = cell_path(cell);
        if start.block == top_id && start.path == path {
            start_cell = cell;
            start_offset =
                table_cell_ref(block, cell).map_or(0, |t| start.offset.min(t.text.len()));
            break;
        }
    }
    let mut end_cell = total - 1;
    let mut end_offset = table_cell_ref(block, total - 1).map_or(0, |t| t.text.len());
    for cell in 0..total {
        let path = cell_path(cell);
        if end.block == top_id && end.path == path {
            end_cell = cell;
            end_offset = table_cell_ref(block, cell).map_or(0, |t| end.offset.min(t.text.len()));
            break;
        }
    }
    if start_cell == end_cell {
        let text = table_cell_ref(block, start_cell)?;
        let (from, to) = clamp_range(&text.text, start_offset, end_offset);
        if from >= to {
            return None;
        }
        return Some(rich_text_slice_markdown(text, from, to, eol));
    }
    if start_cell > end_cell {
        std::mem::swap(&mut start_cell, &mut end_cell);
    }
    let start_row = start_cell / cols;
    let start_col = start_cell % cols;
    let end_row = end_cell / cols;
    let end_col = end_cell % cols;
    let r1 = start_row.min(end_row);
    let r2 = start_row.max(end_row);
    let c1 = start_col.min(end_col);
    let c2 = start_col.max(end_col);
    let mut lines = Vec::new();
    for row in r1..=r2 {
        let mut cells = Vec::new();
        for col in c1..=c2 {
            let cell = row * cols + col;
            if cell >= total {
                continue;
            }
            let Some(rich) = table_cell_ref(block, cell) else {
                cells.push(String::new());
                continue;
            };
            let (from, to) = clamp_range(
                &rich.text,
                if cell == start_cell { start_offset } else { 0 },
                if cell == end_cell {
                    end_offset
                } else {
                    rich.text.len()
                },
            );
            cells.push(plain_cell_text(rich, from, to));
        }
        lines.push(cells.join("\t"));
    }
    Some(lines.join("\n"))
}

fn partial_children_plain(
    doc: &RichDoc,
    block: &Block,
    top_id: BlockId,
    base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<String> {
    let mut pieces = Vec::new();
    for (index, child) in block.children.iter().enumerate() {
        let cb = child_base(base, index);
        let Some(span) = span_of(child, top_id, &cb) else {
            continue;
        };
        if !intersects(doc, &span, start, end) {
            continue;
        }
        let piece = if covers(doc, &span, start, end) {
            crate::document::export::serialize_block(child, eol).ok()
        } else {
            partial_piece(doc, child, top_id, &cb, start, end, eol)
        };
        if let Some(piece) = piece
            && !piece.is_empty()
        {
            pieces.push(piece);
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let blank = format!("{}{}", eol.as_str(), eol.as_str());
    Some(pieces.join(&blank))
}

fn partial_quote(
    doc: &RichDoc,
    block: &Block,
    top_id: BlockId,
    base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<String> {
    let body = partial_children_plain(doc, block, top_id, base, start, end, eol)?;
    let mut lines = Vec::new();
    for line in body.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            lines.push(">".to_owned());
        } else {
            lines.push(format!("> {line}"));
        }
    }
    Some(lines.join(eol.as_str()))
}

fn partial_list_item(
    doc: &RichDoc,
    item: &Block,
    top_id: BlockId,
    item_base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<Block> {
    let mut children = Vec::new();
    for (index, child) in item.children.iter().enumerate() {
        let cb = child_base(item_base, index);
        let Some(span) = span_of(child, top_id, &cb) else {
            continue;
        };
        if !intersects(doc, &span, start, end) {
            continue;
        }
        if covers(doc, &span, start, end) {
            children.push(child.clone());
        } else if matches!(child.kind, BlockKind::Paragraph) {
            let leaf = DocPos {
                block: top_id,
                path: path_from_indices(&cb, PlacePath::Text),
                offset: 0,
            };
            let len = child.text.text.len();
            if let Some((from, to)) = leaf_part(start, end, &leaf, len) {
                let mut sliced = child.clone();
                sliced.text = rich_text_slice(&child.text, from, to);
                children.push(sliced);
            }
        } else if let Some(piece) = partial_piece(doc, child, top_id, &cb, start, end, eol) {
            children.push(Block::new(
                BlockKind::Paragraph,
                RichText::plain(piece),
                Vec::new(),
            ));
        }
    }
    if children.is_empty() {
        return None;
    }
    let mut clone = item.clone();
    clone.children = children;
    Some(clone)
}

fn partial_list(
    doc: &RichDoc,
    block: &Block,
    top_id: BlockId,
    base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<String> {
    let (ordered, start_num) = match &block.kind {
        BlockKind::List { ordered, start } => (*ordered, start.unwrap_or(1)),
        _ => return None,
    };
    let mut lines = Vec::new();
    for (index, item) in block.children.iter().enumerate() {
        let item_base = child_base(base, index);
        let Some(span) = span_of(item, top_id, &item_base) else {
            continue;
        };
        if !intersects(doc, &span, start, end) {
            continue;
        }
        let number_start = if ordered {
            Some(start_num.saturating_add(index as u32))
        } else {
            None
        };
        if covers(doc, &span, start, end) {
            let list = Block::new(
                BlockKind::List {
                    ordered,
                    start: number_start,
                },
                RichText::default(),
                vec![item.clone()],
            );
            if let Ok(text) = crate::document::export::serialize_block(&list, eol) {
                lines.push(text);
            }
        } else if let Some(partial) =
            partial_list_item(doc, item, top_id, &item_base, start, end, eol)
        {
            let list = Block::new(
                BlockKind::List {
                    ordered,
                    start: number_start,
                },
                RichText::default(),
                vec![partial],
            );
            if let Ok(text) = crate::document::export::serialize_block(&list, eol) {
                lines.push(text);
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join(eol.as_str()))
    }
}

fn partial_piece(
    doc: &RichDoc,
    block: &Block,
    top_id: BlockId,
    base: &[u32],
    start: &DocPos,
    end: &DocPos,
    eol: Eol,
) -> Option<String> {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => {
            let leaf = DocPos {
                block: top_id,
                path: path_from_indices(base, PlacePath::Text),
                offset: 0,
            };
            let len = block.text.text.len();
            let (from, to) = leaf_part(start, end, &leaf, len)?;
            let piece = rich_text_slice_markdown(&block.text, from, to, eol);
            (!piece.is_empty()).then_some(piece)
        }
        BlockKind::CodeBlock { .. } => {
            let leaf = DocPos {
                block: top_id,
                path: path_from_indices(base, PlacePath::Text),
                offset: 0,
            };
            let len = block.text.text.len();
            let (from, to) = leaf_part(start, end, &leaf, len)?;
            let (from, to) = clamp_range(&block.text.text, from, to);
            let piece = block.text.text.get(from..to)?.to_owned();
            (!piece.is_empty()).then_some(piece)
        }
        BlockKind::Table { .. } => partial_table(doc, block, top_id, base, start, end, eol),
        BlockKind::Blockquote { .. } => partial_quote(doc, block, top_id, base, start, end, eol),
        BlockKind::List { .. } => partial_list(doc, block, top_id, base, start, end, eol),
        _ if !block.children.is_empty() => {
            partial_children_plain(doc, block, top_id, base, start, end, eol)
        }
        _ => crate::document::export::serialize_block(block, eol).ok(),
    }
}

/// 复制/剪切：把选区序列化为规范 Markdown 文本（无选区/无效位置返回空串）。
pub fn selection_markdown(doc: &RichDoc, selection: &DocSelection) -> String {
    if doc.blocks.is_empty() || selection.is_empty() {
        return String::new();
    }
    let (start, end) = doc.ordered_selection(selection);
    if doc.cmp_pos(&start, &end) != std::cmp::Ordering::Less {
        return String::new();
    }
    let Some(start_top) = doc.top_index(start.block) else {
        return String::new();
    };
    let Some(end_top) = doc.top_index(end.block) else {
        return String::new();
    };
    let eol = doc.eol;
    let mut pieces: Vec<String> = Vec::new();
    for index in start_top..=end_top {
        let block = &doc.blocks[index];
        let top_id = block.id;
        let span = span_of(block, top_id, &[]);
        let piece: Option<String> = match span {
            None => {
                if index > start_top && index < end_top {
                    crate::document::export::serialize_block(block, eol).ok()
                } else {
                    None
                }
            }
            Some(span) => {
                if !intersects(doc, &span, &start, &end) {
                    continue;
                }
                if covers(doc, &span, &start, &end) {
                    if matches!(block.kind, BlockKind::Paragraph)
                        && block.text.text.is_empty()
                        && block.children.is_empty()
                    {
                        None
                    } else {
                        crate::document::export::serialize_block(block, eol).ok()
                    }
                } else {
                    partial_piece(doc, block, top_id, &[], &start, &end, eol)
                }
            }
        };
        if let Some(piece) = piece
            && !piece.is_empty()
        {
            pieces.push(piece);
        }
    }
    let blank = format!("{}{}", eol.as_str(), eol.as_str());
    pieces.join(&blank)
}

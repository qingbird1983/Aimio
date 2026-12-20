//! 纯文本粘贴（W3）：单换行在段内转硬换行（`InlineObject::Break`），空行分段；
//! 代码块保留原始换行；多段粘贴仅支持顶层段落（首段并入当前段、末段承接原文尾部）。

use crate::document::edit::{
    EditError, EditKind, EditPlan, finish_plan, leaf_block_ref, validate_pos, validate_selection,
};
use crate::document::model::*;
use crate::document::mutation::delete_selection_in_work;

/// 把规范化换行后的纯文本拆成段落片段：每段内单换行以 U+FFFC `Break` 连接，空行分段，
/// 忽略首尾空行与连续空行。单行（含仅空白）仍是一个片段。
pub(crate) fn parse_fragments(text: &str) -> Vec<RichText> {
    if !text.contains('\n') {
        return vec![RichText::plain(text)];
    }
    let mut fragments: Vec<RichText> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let flush = |lines: &mut Vec<&str>, out: &mut Vec<RichText>| {
        if lines.is_empty() {
            return;
        }
        let mut rich = RichText::default();
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                let marks = Marks {
                    inline: Some(InlineObject::Break { hard: true }),
                    ..Marks::default()
                };
                rich.push(&OBJECT_CHAR.to_string(), marks);
            }
            rich.push(line, Marks::default());
        }
        out.push(rich);
        lines.clear();
    };
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut lines, &mut fragments);
        } else {
            lines.push(line);
        }
    }
    flush(&mut lines, &mut fragments);
    fragments
}

fn insert_fragment(rich: &mut RichText, offset: usize, fragment: &RichText) -> usize {
    let tail = rich.split_off(offset);
    let inserted = fragment.text.len();
    rich.append(fragment.clone());
    rich.append(tail);
    offset + inserted
}

fn blocks_from_fragments(work: &mut RichDoc, fragments: &[RichText]) -> DocPos {
    let mut last = DocPos::start();
    for fragment in fragments {
        let id = work.alloc_id();
        let mut block = Block::new(BlockKind::Paragraph, fragment.clone(), Vec::new());
        block.id = id;
        last = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: block.text.text.len(),
        };
        work.blocks.push(block);
    }
    last
}

pub(crate) fn paste_in_work(
    work: &mut RichDoc,
    selection: &DocSelection,
    text: &str,
) -> Result<DocPos, EditError> {
    let fragments = parse_fragments(text);
    if fragments.is_empty() {
        return Err(EditError::InvalidText(
            "paste contains only blank lines".into(),
        ));
    }
    if work.blocks.is_empty() {
        return Ok(blocks_from_fragments(work, &fragments));
    }
    let (start, _) = work.ordered_selection(selection);
    let kind = leaf_block_ref(work, &start)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    if matches!(kind, BlockKind::CodeBlock { .. }) {
        return crate::document::mutation::insert_text_in_work(
            work,
            selection,
            text,
            &Marks::default(),
        );
    }
    let caret = if selection.is_empty() {
        selection.caret.clone()
    } else {
        let caret = crate::document::mutation::delete_selection_in_work(work, selection)?;
        if work.blocks.is_empty() {
            return Ok(blocks_from_fragments(work, &fragments));
        }
        caret
    };
    validate_pos(work, &caret)?;
    let target_kind = leaf_block_ref(work, &caret)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    let multi_line = fragments.len() > 1 || fragments[0].text.contains(OBJECT_CHAR);
    if matches!(target_kind, BlockKind::Heading { .. }) && multi_line {
        return Err(EditError::Unsupported(
            "multi-line paste inside a heading".into(),
        ));
    }
    if matches!(target_kind, BlockKind::Table { .. }) && multi_line {
        return Err(EditError::Unsupported(
            "multi-line paste inside a table cell".into(),
        ));
    }
    if fragments.len() == 1 {
        let rich = work
            .text_at_mut(&caret)
            .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
        let new_offset = insert_fragment(rich, caret.offset, &fragments[0]);
        return Ok(DocPos {
            offset: new_offset,
            ..caret
        });
    }
    if caret.path != PlacePath::Text {
        return Err(EditError::Unsupported(
            "multi-paragraph paste inside a nested block".into(),
        ));
    }
    if !matches!(target_kind, BlockKind::Paragraph) {
        return Err(EditError::Unsupported(
            "multi-paragraph paste requires a paragraph".into(),
        ));
    }
    let top_index = work
        .top_index(caret.block)
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    let mut tail = {
        let rich = work
            .text_at_mut(&caret)
            .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
        let tail = rich.split_off(caret.offset);
        rich.append(fragments[0].clone());
        Some(tail)
    };
    let count = fragments.len();
    let mut new_blocks = Vec::with_capacity(count - 1);
    let mut last_caret = DocPos::start();
    for (index, fragment) in fragments.iter().enumerate().skip(1) {
        let id = work.alloc_id();
        let mut rich = fragment.clone();
        let caret_offset = rich.text.len();
        if index + 1 == count
            && let Some(tail) = tail.take()
        {
            rich.append(tail);
        }
        let mut block = Block::new(BlockKind::Paragraph, rich, Vec::new());
        block.id = id;
        last_caret = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: caret_offset,
        };
        new_blocks.push(block);
    }
    work.blocks.splice(top_index + 1..top_index + 1, new_blocks);
    Ok(last_caret)
}

// ---------------------------------------------------------------------------
// Markdown / TSV 结构化粘贴（Phase-11 §4.6）
// ---------------------------------------------------------------------------

fn normalize_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_tsv_grid(text: &str) -> bool {
    let normalized = normalize_text(text);
    let trimmed = normalized.trim_end_matches('\n');
    if trimmed.is_empty() {
        return false;
    }
    let lines: Vec<&str> = trimmed.split('\n').collect();
    if lines.len() < 2 {
        return false;
    }
    let mut cols: Option<usize> = None;
    let mut any_tab = false;
    for line in lines {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.contains('\t') {
            any_tab = true;
        }
        let count = line.split('\t').count();
        if count < 2 {
            return false;
        }
        match cols {
            None => cols = Some(count),
            Some(expected) if expected != count => return false,
            _ => {}
        }
    }
    any_tab
}

fn line_is_atx_heading(line: &str) -> bool {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|&ch| ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return false;
    }
    let rest = &trimmed[hashes..];
    rest.strip_prefix(' ')
        .is_some_and(|content| !content.trim().is_empty())
}

fn line_is_list_item(line: &str) -> bool {
    let trimmed = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(marker)
            && !rest.trim().is_empty()
        {
            return true;
        }
    }
    let digits = trimmed.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits > 0
        && let Some(rest) = trimmed[digits..]
            .strip_prefix(". ")
            .or_else(|| trimmed[digits..].strip_prefix(") "))
        && !rest.trim().is_empty()
    {
        return true;
    }
    false
}

fn line_is_quote(line: &str) -> bool {
    line.trim_start()
        .strip_prefix("> ")
        .is_some_and(|rest| !rest.trim().is_empty())
}

fn line_is_table_delimiter(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') || !trimmed.contains('-') {
        return false;
    }
    let inner = trimmed.trim_matches('|');
    if inner.is_empty() {
        return false;
    }
    inner.split('|').all(|cell| {
        let cell = cell.trim();
        let cell = cell.strip_prefix(':').unwrap_or(cell);
        let cell = cell.strip_suffix(':').unwrap_or(cell);
        !cell.is_empty() && cell.chars().all(|ch| ch == '-')
    })
}

fn has_fenced_code(lines: &[&str]) -> bool {
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let fence_char = if trimmed.starts_with("```") {
            '`'
        } else if trimmed.starts_with("~~~") {
            '~'
        } else {
            continue;
        };
        let fence: String = std::iter::repeat_n(fence_char, 3).collect();
        if lines[index + 1..]
            .iter()
            .any(|later| later.trim_start().starts_with(&fence))
        {
            return true;
        }
    }
    false
}

/// 保守判断一段剪贴板纯文本是否是结构化 Markdown / TSV 网格。
pub fn looks_structured_markdown(text: &str) -> bool {
    let normalized = normalize_text(text);
    if is_tsv_grid(&normalized) {
        return true;
    }
    let lines: Vec<&str> = normalized.lines().collect();
    if lines.len() < 2 {
        return false;
    }
    if has_fenced_code(&lines) {
        return true;
    }
    for (index, line) in lines.iter().enumerate() {
        if line_is_atx_heading(line) || line_is_list_item(line) || line_is_quote(line) {
            return true;
        }
        if line.contains('|')
            && index + 2 < lines.len()
            && line_is_table_delimiter(lines[index + 1])
            && lines[index + 2].contains('|')
        {
            return true;
        }
    }
    false
}

fn parse_tsv_rows(text: &str) -> Option<Vec<Vec<String>>> {
    let normalized = normalize_text(text);
    let trimmed = normalized.trim_end_matches('\n');
    if trimmed.is_empty() {
        return None;
    }
    let lines: Vec<&str> = trimmed.split('\n').collect();
    if lines.len() < 2 {
        return None;
    }
    let mut has_tab = false;
    let mut rows: Vec<Vec<String>> = Vec::with_capacity(lines.len());
    for line in lines {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.contains('\t') {
            has_tab = true;
        }
        rows.push(line.split('\t').map(str::to_owned).collect());
    }
    if !has_tab || rows.iter().all(|row| row.len() < 2) {
        return None;
    }
    Some(rows)
}

fn cell_rich(text: String) -> RichText {
    if text.is_empty() {
        RichText::default()
    } else {
        RichText::plain(text)
    }
}

fn reassign_ids(work: &mut RichDoc, block: &mut Block) {
    block.id = work.alloc_id();
    block.source = 0..0;
    for child in &mut block.children {
        reassign_ids(work, child);
    }
    block.origin_hash = semantic_hash(block);
}

fn is_top_text_leaf(doc: &RichDoc, pos: &DocPos) -> bool {
    if pos.path != PlacePath::Text {
        return false;
    }
    let Some(index) = doc.top_index(pos.block) else {
        return false;
    };
    matches!(
        doc.blocks[index].kind,
        BlockKind::Paragraph | BlockKind::Heading { .. }
    )
}

fn end_pos_within_top(doc: &RichDoc, block_id: BlockId) -> Option<DocPos> {
    let block = doc.blocks.iter().find(|block| block.id == block_id)?;
    if let Some(source) = source_text(block) {
        return Some(DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: source.len(),
        });
    }
    last_pos_in_block(block, block_id, &mut Vec::new())
}

/// 把剪贴板纯文本按结构化 Markdown / TSV 粘贴为对应块（`EditKind::Paste` 一步撤销）。
/// 非顶层文本块位置/无结构结果返回 `Unsupported`（调用方回退普通纯文本粘贴）。
pub fn paste_markdown(
    doc: &RichDoc,
    selection: &DocSelection,
    text: &str,
) -> Result<EditPlan, EditError> {
    let normalized = normalize_text(text);
    if normalized.is_empty() {
        return Err(EditError::InvalidText("empty text".into()));
    }
    if normalized.contains(OBJECT_CHAR) {
        return Err(EditError::InvalidText("text contains U+FFFC".into()));
    }
    let mut work = doc.clone();
    if work.blocks.is_empty() {
        if selection.anchor != DocPos::start() || selection.caret != DocPos::start() {
            return Err(EditError::InvalidPosition(
                "empty document only accepts sentinel caret".into(),
            ));
        }
    } else {
        validate_selection(&work, selection)?;
        let (sel_start, _) = work.ordered_selection(selection);
        if !is_top_text_leaf(&work, &sel_start) {
            return Err(EditError::Unsupported(
                "structured paste requires a top-level text block".into(),
            ));
        }
    }

    // 解析结构化片段：
    // - TSV 网格 → 表格（首行表头，列数=最大列数，缺列补空）
    // - Markdown → import；空/无结构（全为 Paragraph）/Frontmatter/仅 Raw → Unsupported
    let mut parsed_blocks: Vec<Block> = if let Some(rows) = parse_tsv_rows(&normalized) {
        if rows.iter().flatten().any(|cell| cell.contains(OBJECT_CHAR)) {
            return Err(EditError::InvalidText("text contains U+FFFC".into()));
        }
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let mut padded: Vec<Vec<String>> = rows
            .into_iter()
            .map(|mut row| {
                row.resize(cols, String::new());
                row
            })
            .collect();
        let header: Vec<RichText> = padded.remove(0).into_iter().map(cell_rich).collect();
        let body: Vec<Vec<RichText>> = padded
            .into_iter()
            .map(|row| row.into_iter().map(cell_rich).collect())
            .collect();
        let table = work.new_block(
            BlockKind::Table {
                align: vec![Align::None; cols],
                header,
                rows: body,
            },
            RichText::default(),
            Vec::new(),
        );
        vec![table]
    } else {
        let parsed = crate::document::import::import(&normalized)
            .map_err(|error| EditError::InvalidText(format!("markdown parse failed: {error}")))?;
        let blocks = parsed.blocks;
        if blocks.is_empty()
            || blocks
                .iter()
                .any(|block| matches!(block.kind, BlockKind::Frontmatter { .. }))
            || blocks
                .iter()
                .all(|block| matches!(block.kind, BlockKind::Raw { .. }))
            || blocks
                .iter()
                .all(|block| matches!(block.kind, BlockKind::Paragraph))
        {
            return Err(EditError::Unsupported(
                "markdown fragment has no supported block structure".into(),
            ));
        }
        blocks
    };

    // 删除选区（有选区时）并定位插入点。
    let caret = if work.blocks.is_empty() {
        DocPos::start()
    } else if selection.is_empty() {
        selection.caret.clone()
    } else {
        delete_selection_in_work(&mut work, selection)?
    };

    for block in &mut parsed_blocks {
        reassign_ids(&mut work, block);
    }
    let last_id = parsed_blocks
        .last()
        .map(|block| block.id)
        .ok_or_else(|| EditError::InvalidText("nothing to paste".into()))?;

    let mut tail_pos: Option<DocPos> = None;
    if work.blocks.is_empty() {
        work.blocks.extend(parsed_blocks);
    } else {
        validate_pos(&work, &caret)?;
        if !is_top_text_leaf(&work, &caret) {
            return Err(EditError::Unsupported(
                "structured paste requires a top-level text block".into(),
            ));
        }
        let top_index = work
            .top_index(caret.block)
            .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
        let blank_paragraph = matches!(work.blocks[top_index].kind, BlockKind::Paragraph)
            && work.blocks[top_index].text.text.is_empty()
            && work.blocks[top_index].children.is_empty();
        if blank_paragraph && selection.is_empty() {
            work.blocks.splice(top_index..=top_index, parsed_blocks);
        } else if blank_paragraph {
            // 选区删除后落在空段落：同样替换该占位段。
            work.blocks.splice(top_index..=top_index, parsed_blocks);
        } else {
            let tail = {
                let current = &mut work.blocks[top_index];
                let mut tail = current.text.split_off(caret.offset);
                tail.trim_edge_breaks();
                current.text.trim_edge_breaks();
                tail
            };
            let tail_id = work.alloc_id();
            let mut tail_block = Block::new(BlockKind::Paragraph, tail, Vec::new());
            tail_block.id = tail_id;
            tail_pos = Some(DocPos {
                block: tail_id,
                path: PlacePath::Text,
                offset: 0,
            });
            let insert_at = top_index + 1;
            let mut inserted = parsed_blocks;
            inserted.push(tail_block);
            work.blocks.splice(insert_at..insert_at, inserted);
        }
    }

    let end_pos = end_pos_within_top(&work, last_id)
        .or(tail_pos)
        .unwrap_or_else(|| work.end_pos());
    finish_plan(doc, work, EditKind::Paste, DocSelection::caret(end_pos))
}

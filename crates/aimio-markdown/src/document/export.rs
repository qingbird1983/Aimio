//! 富模型导出：编辑块规范化序列化 + 源区间补丁（未编辑顶层块原字节保留）。
//!
//! 序列化是规范形式：文本按上下文反斜杠转义，样式按固定顺序叠加定界符；
//! 未触达的顶层块从不重序列化，导出直接返回文件投影 `source`。

use std::fmt;

use crate::document::inline::{inline_markdown, table_cell};
use crate::document::model::*;

/// 序列化/补丁失败（事务拒绝并保留原文本）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportError(pub String);

impl ExportError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

/// 把一个块序列化为规范 Markdown（不含块间分隔空行）。
pub fn serialize_block(block: &Block, eol: Eol) -> Result<String, ExportError> {
    let nl = eol.as_str();
    match &block.kind {
        BlockKind::Paragraph => Ok(inline_markdown(&block.text, eol)),
        BlockKind::Heading { level } => {
            let level = (*level).clamp(1, 6) as usize;
            let inline = inline_markdown(&block.text, eol);
            if inline.is_empty() {
                Ok("#".repeat(level))
            } else {
                Ok(format!("{} {inline}", "#".repeat(level)))
            }
        }
        BlockKind::Blockquote { callout } => serialize_blockquote(callout, &block.children, eol),
        BlockKind::List { ordered, start } => {
            serialize_list(*ordered, *start, &block.children, eol)
        }
        BlockKind::ListItem { checked } => {
            let checked = *checked;
            let prefix = match checked {
                Some(true) => "- [x] ",
                Some(false) => "- [ ] ",
                None => "- ",
            };
            serialize_item(&block.children, prefix, "  ", eol)
        }
        BlockKind::CodeBlock { lang } => serialize_code(lang.as_deref(), &block.text.text, eol),
        BlockKind::Table {
            align,
            header,
            rows,
        } => serialize_table(align, header, rows, eol),
        BlockKind::MathBlock { tex } => Ok(format!("$${nl}{tex}{nl}$$")),
        BlockKind::Image { source } => {
            if source.trim().is_empty() {
                return Err(ExportError::new("image source is empty"));
            }
            Ok(trim_trailing_eol(source))
        }
        BlockKind::HtmlBlock { raw }
        | BlockKind::Frontmatter { raw }
        | BlockKind::Definition { raw }
        | BlockKind::Raw { raw } => Ok(trim_trailing_eol(raw)),
        BlockKind::ThematicBreak => Ok("---".to_owned()),
        BlockKind::FootnoteDefinition { identifier, label } => {
            let label = label.as_deref().unwrap_or(identifier);
            serialize_footnote(label, &block.children, eol)
        }
    }
}

/// 原样保留块的块尾换行只属于块间分隔（源字符串内部换行保留）：序列化去掉尾部 EOL，
/// 避免源码框末尾回车向下一块前累积空行。
fn trim_trailing_eol(raw: &str) -> String {
    let end = raw.trim_end_matches(['\r', '\n']).len();
    raw[..end].to_owned()
}

fn serialize_blocks(blocks: &[Block], eol: Eol) -> Result<String, ExportError> {
    let nl = eol.as_str();
    let separator = format!("{nl}{nl}");
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        out.push(serialize_block(block, eol)?);
    }
    Ok(out.join(&separator))
}

/// 把整篇顶层块序列化为规范 Markdown（块间空行分隔）。
pub fn export_markdown(doc: &RichDoc) -> Result<String, ExportError> {
    serialize_blocks(&doc.blocks, doc.eol)
}

fn serialize_blockquote(
    callout: &Option<CalloutHead>,
    children: &[Block],
    eol: Eol,
) -> Result<String, ExportError> {
    let nl = eol.as_str();
    let body = serialize_blocks(children, eol)?;
    let mut lines = Vec::new();
    if let Some(head) = callout {
        lines.push(format!("> {}", head.raw.trim()));
    }
    for line in split_lines(&body) {
        if line.is_empty() {
            lines.push(">".to_owned());
        } else {
            lines.push(format!("> {line}"));
        }
    }
    Ok(lines.join(nl))
}

fn serialize_list(
    ordered: bool,
    start: Option<u32>,
    items: &[Block],
    eol: Eol,
) -> Result<String, ExportError> {
    let nl = eol.as_str();
    let mut number = start.unwrap_or(1);
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let marker = if ordered {
            let text = format!("{number}. ");
            number = number.saturating_add(1);
            text
        } else {
            "- ".to_owned()
        };
        let indent = " ".repeat(marker.len());
        match &item.kind {
            BlockKind::ListItem { checked } => {
                let prefix = match checked {
                    Some(true) => format!("{marker}[x] "),
                    Some(false) => format!("{marker}[ ] "),
                    None => marker,
                };
                out.push(serialize_item(&item.children, &prefix, &indent, eol)?);
            }
            _ => {
                let body = serialize_block(item, eol)?;
                let mut lines = split_lines(&body);
                let first = lines.first().copied().unwrap_or("");
                let mut text = format!("{marker}{first}");
                for line in lines.drain(..).skip(1) {
                    text.push_str(nl);
                    if !line.is_empty() {
                        text.push_str(&indent);
                        text.push_str(line);
                    }
                }
                out.push(text);
            }
        }
    }
    Ok(out.join(nl))
}

fn serialize_item(
    children: &[Block],
    prefix: &str,
    indent: &str,
    eol: Eol,
) -> Result<String, ExportError> {
    let nl = eol.as_str();
    if children.is_empty() {
        return Ok(prefix.trim_end().to_owned());
    }
    let first_is_paragraph = matches!(
        children.first().map(|b| &b.kind),
        Some(BlockKind::Paragraph)
    );
    if first_is_paragraph {
        let first = &children[0];
        let inline = inline_markdown(&first.text, eol);
        let inline_lines = split_lines(&inline);
        let mut out = if inline.is_empty() {
            prefix.trim_end().to_owned()
        } else {
            let mut text = format!("{prefix}{}", inline_lines.first().copied().unwrap_or(""));
            for line in inline_lines.iter().skip(1) {
                text.push_str(nl);
                if !line.is_empty() {
                    text.push_str(indent);
                    text.push_str(line);
                }
            }
            text
        };
        for child in &children[1..] {
            out.push_str(nl);
            out.push_str(nl);
            let body = serialize_block(child, eol)?;
            out.push_str(&indent_lines(&body, indent, nl));
        }
        Ok(out)
    } else {
        let mut out = prefix.trim_end().to_owned();
        for (index, child) in children.iter().enumerate() {
            out.push_str(nl);
            if index > 0 {
                out.push_str(nl);
            }
            let body = serialize_block(child, eol)?;
            out.push_str(&indent_lines(&body, indent, nl));
        }
        Ok(out)
    }
}

fn serialize_footnote(label: &str, children: &[Block], eol: Eol) -> Result<String, ExportError> {
    let nl = eol.as_str();
    let indent = "    ";
    if children.is_empty() {
        return Ok(format!("[^{label}]:"));
    }
    let first_is_paragraph = matches!(
        children.first().map(|b| &b.kind),
        Some(BlockKind::Paragraph)
    );
    let mut out;
    let rest: &[Block];
    if first_is_paragraph {
        let inline = inline_markdown(&children[0].text, eol);
        let inline_lines = split_lines(&inline);
        if inline.is_empty() {
            out = format!("[^{label}]:");
        } else {
            out = format!(
                "[^{label}]: {}",
                inline_lines.first().copied().unwrap_or("")
            );
            for line in inline_lines.iter().skip(1) {
                out.push_str(nl);
                if !line.is_empty() {
                    out.push_str(indent);
                    out.push_str(line);
                }
            }
        }
        rest = &children[1..];
    } else {
        out = format!("[^{label}]:");
        rest = children;
    }
    for child in rest {
        out.push_str(nl);
        out.push_str(nl);
        let body = serialize_block(child, eol)?;
        out.push_str(&indent_lines(&body, indent, nl));
    }
    Ok(out)
}

fn serialize_code(lang: Option<&str>, text: &str, eol: Eol) -> Result<String, ExportError> {
    let nl = eol.as_str();
    let mut max_run = 0usize;
    let mut run = 0usize;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((max_run + 1).max(3));
    let lang = lang.unwrap_or("");
    let body = text.replace("\r\n", "\n").replace('\n', nl);
    if body.is_empty() {
        Ok(format!("{fence}{lang}{nl}{nl}{fence}"))
    } else {
        Ok(format!("{fence}{lang}{nl}{body}{nl}{fence}"))
    }
}

fn serialize_table(
    align: &[Align],
    header: &[RichText],
    rows: &[Vec<RichText>],
    eol: Eol,
) -> Result<String, ExportError> {
    let nl = eol.as_str();
    if header.is_empty() {
        return Err(ExportError::new("table has no header"));
    }
    let mut lines_out = Vec::with_capacity(rows.len() + 2);
    let header_cells: Vec<String> = header.iter().map(|cell| table_cell(cell, eol)).collect();
    lines_out.push(format!("| {} |", header_cells.join(" | ")));
    let mut delimiters: Vec<&str> = align
        .iter()
        .map(|align| match align {
            Align::None => "---",
            Align::Left => ":---",
            Align::Right => "---:",
            Align::Center => ":---:",
        })
        .collect();
    while delimiters.len() < header.len() {
        delimiters.push("---");
    }
    delimiters.truncate(header.len());
    lines_out.push(format!("| {} |", delimiters.join(" | ")));
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| table_cell(cell, eol)).collect();
        lines_out.push(format!("| {} |", cells.join(" | ")));
    }
    Ok(lines_out.join(nl))
}

fn indent_lines(text: &str, indent: &str, nl: &str) -> String {
    split_lines(text)
        .iter()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join(nl)
}

fn split_lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

// 源区间补丁
// ---------------------------------------------------------------------------

impl RichDoc {
    /// 导出当前文件投影：未编辑时与原文逐字节一致。
    pub fn export(&self) -> &str {
        &self.source
    }

    /// 就地编辑顶层块：规范化序列化后用源区间补丁写回，其余字节不变。
    /// 序列化失败/为空时拒绝并保持文档不变。
    ///
    /// 定位登记（审计 43·37）：GUI 生产编辑走 `edit` 模块的编辑事务
    /// （`finish_plan` → `resync_diff`），本入口生产零调用，保留为
    /// 往返保真测试（W0 语料的「编辑块 → 邻块字节不变」护栏）的唯一公共
    /// 入口与未来 CLI 块级编辑的公共面；`shift_range` 与 `sync.rs` 的重复
    /// 在合并两者时一并消除。
    pub fn edit_block<F>(&mut self, index: usize, edit: F) -> Result<(), ExportError>
    where
        F: FnOnce(&mut Block),
    {
        let Some(old) = self.blocks.get(index) else {
            return Err(ExportError::new(format!(
                "block index {index} out of range"
            )));
        };
        let old_range = old.source.clone();
        if old_range.start > old_range.end || old_range.end > self.source.len() {
            return Err(ExportError::new(format!(
                "block {index} source range {:?} invalid",
                old_range
            )));
        }
        let mut block = old.clone();
        edit(&mut block);
        let serialized = serialize_block(&block, self.eol)?;
        if serialized.trim().is_empty() {
            return Err(ExportError::new("serialized block is empty"));
        }
        let delta = serialized.len() as isize - (old_range.end - old_range.start) as isize;
        let new_end = old_range.start + serialized.len();
        let mut new_source = String::with_capacity(
            self.source.len() - (old_range.end - old_range.start) + serialized.len(),
        );
        new_source.push_str(&self.source[..old_range.start]);
        new_source.push_str(&serialized);
        new_source.push_str(&self.source[old_range.end..]);
        for later in &mut self.blocks[index + 1..] {
            later.source = shift_range(&later.source, delta, old_range.end);
        }
        block.source = old_range.start..new_end;
        block.origin_hash = semantic_hash(&block);
        self.blocks[index] = block;
        self.source = new_source;
        Ok(())
    }

    /// 用一个或多个新块替换顶层块（拆分/合并/类型转换的补丁入口）。
    /// 新块之间以文档默认块分隔（`eol + eol`）连接；首个新块沿用旧 BlockId，其余分配新 ID。
    pub fn replace_block(
        &mut self,
        index: usize,
        mut replacements: Vec<Block>,
    ) -> Result<(), ExportError> {
        if replacements.is_empty() {
            return Err(ExportError::new(
                "replace_block requires at least one block",
            ));
        }
        let Some(old) = self.blocks.get(index) else {
            return Err(ExportError::new(format!(
                "block index {index} out of range"
            )));
        };
        let old_range = old.source.clone();
        let old_id = old.id;
        if old_range.start > old_range.end || old_range.end > self.source.len() {
            return Err(ExportError::new(format!(
                "block {index} source range {:?} invalid",
                old_range
            )));
        }
        let separator = format!("{}{}", self.eol.as_str(), self.eol.as_str());
        let mut serialized_blocks = Vec::with_capacity(replacements.len());
        for block in &replacements {
            let text = serialize_block(block, self.eol)?;
            if text.trim().is_empty() {
                return Err(ExportError::new("serialized block is empty"));
            }
            serialized_blocks.push(text);
        }
        let fresh_ids: Vec<BlockId> = (1..replacements.len()).map(|_| self.alloc_id()).collect();
        let mut cursor = old_range.start;
        for (position, (block, text)) in replacements
            .iter_mut()
            .zip(serialized_blocks.iter())
            .enumerate()
        {
            if position > 0 {
                cursor += separator.len();
            }
            let len = text.len();
            block.source = cursor..cursor + len;
            block.id = match position {
                0 => old_id,
                other => fresh_ids[other - 1],
            };
            block.origin_hash = semantic_hash(block);
            cursor += len;
        }
        let new_text = serialized_blocks.join(&separator);
        let delta = new_text.len() as isize - (old_range.end - old_range.start) as isize;
        let mut new_source = String::with_capacity(
            self.source.len() - (old_range.end - old_range.start) + new_text.len(),
        );
        new_source.push_str(&self.source[..old_range.start]);
        new_source.push_str(&new_text);
        new_source.push_str(&self.source[old_range.end..]);
        for later in &mut self.blocks[index + 1..] {
            later.source = shift_range(&later.source, delta, old_range.end);
        }
        self.blocks.splice(index..index + 1, replacements);
        self.source = new_source;
        Ok(())
    }
}

fn shift_range(
    range: &std::ops::Range<usize>,
    delta: isize,
    boundary: usize,
) -> std::ops::Range<usize> {
    let shift = |value: usize| -> usize {
        if value < boundary {
            value
        } else if delta >= 0 {
            value + delta as usize
        } else {
            value.saturating_sub(delta.unsigned_abs())
        }
    };
    shift(range.start)..shift(range.end)
}

//! 富文档不变量检查（测试 / 随机编辑 fuzz 用；运行时热路径不调用）。
//!
//! 检查项：BlockId 唯一非零、顶层源范围有序不重叠、origin_hash 与语义哈希一致、
//! runs 连续覆盖且相邻同 marks（行内对象除外）已合并、行内对象仅单字符 `U+FFFC` 且不携带文本样式、
//! 代码块无 marks、表格列数一致、容器块自身文本为空。

use std::collections::HashSet;

use crate::document::model::*;

/// 校验整个文档的不变量；通过返回 `Ok(())`，否则返回首个违规描述。
pub fn check_invariants(doc: &RichDoc) -> Result<(), String> {
    let mut ids = HashSet::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        if block.source.start > block.source.end || block.source.end > doc.source.len() {
            return Err(format!(
                "块#{index} source 范围 {:?} 越出投影长度 {}",
                block.source,
                doc.source.len()
            ));
        }
        if index > 0 && doc.blocks[index - 1].source.end > block.source.start {
            return Err(format!(
                "块#{} 与块#{} 的顶层 source 范围重叠",
                index - 1,
                index
            ));
        }
        check_block(block, &mut ids, &format!("块#{index}"))?;
    }
    Ok(())
}

fn check_block(block: &Block, ids: &mut HashSet<BlockId>, path: &str) -> Result<(), String> {
    if block.id == 0 {
        return Err(format!("{path}: BlockId 为 0（保留给空文档占位）"));
    }
    if !ids.insert(block.id) {
        return Err(format!("{path}: BlockId {} 重复", block.id));
    }
    let actual = semantic_hash(block);
    if block.origin_hash != actual {
        return Err(format!(
            "{path}: origin_hash {} 与当前语义哈希 {} 不一致",
            block.origin_hash, actual
        ));
    }
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => {
            if let BlockKind::Heading { level } = &block.kind
                && !(1..=6).contains(level)
            {
                return Err(format!("{path}: 标题层级 {level} 越界"));
            }
            if !block.children.is_empty() {
                return Err(format!("{path}: 文本块不应有子块"));
            }
        }
        BlockKind::CodeBlock { .. } => {
            if !block.children.is_empty() {
                return Err(format!("{path}: 代码块不应有子块"));
            }
            if block.text.runs.iter().any(|run| !run.marks.is_plain()) {
                return Err(format!("{path}: 代码块文本不允许携带 marks"));
            }
        }
        BlockKind::Blockquote { .. }
        | BlockKind::ListItem { .. }
        | BlockKind::FootnoteDefinition { .. } => {
            if !block.text.is_empty() || !block.text.runs.is_empty() {
                return Err(format!("{path}: 容器块自身文本必须为空"));
            }
        }
        BlockKind::List { .. } => {
            if !block.text.is_empty() || !block.text.runs.is_empty() {
                return Err(format!("{path}: 列表容器自身文本必须为空"));
            }
            for (index, child) in block.children.iter().enumerate() {
                if !matches!(child.kind, BlockKind::ListItem { .. }) {
                    return Err(format!("{path}: 列表第 {index} 个子块不是 ListItem"));
                }
            }
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => {
            if !block.text.is_empty() || !block.text.runs.is_empty() || !block.children.is_empty() {
                return Err(format!("{path}: 表格块自身文本/子块必须为空"));
            }
            if header.is_empty() {
                return Err(format!("{path}: 表格缺少表头"));
            }
            if align.len() != header.len() {
                return Err(format!(
                    "{path}: 表格对齐列数 {} 与表头列数 {} 不一致",
                    align.len(),
                    header.len()
                ));
            }
            for (row_index, row) in rows.iter().enumerate() {
                if row.len() != header.len() {
                    return Err(format!(
                        "{path}: 表格第 {row_index} 行列数 {} 与表头 {} 不一致",
                        row.len(),
                        header.len()
                    ));
                }
            }
            for (cell_index, cell) in header.iter().enumerate() {
                check_rich_text(cell, &format!("{path}/表头[{cell_index}]"))?;
            }
            for (row_index, row) in rows.iter().enumerate() {
                for (col_index, cell) in row.iter().enumerate() {
                    check_rich_text(cell, &format!("{path}/行[{row_index}][{col_index}]"))?;
                }
            }
        }
        BlockKind::MathBlock { .. }
        | BlockKind::Image { .. }
        | BlockKind::HtmlBlock { .. }
        | BlockKind::ThematicBreak
        | BlockKind::Frontmatter { .. }
        | BlockKind::Definition { .. }
        | BlockKind::Raw { .. } => {
            if !block.text.is_empty() || !block.text.runs.is_empty() || !block.children.is_empty() {
                return Err(format!("{path}: 原样保留块不应带文本或子块"));
            }
        }
    }
    if block.kind.is_text_leaf() {
        check_rich_text(&block.text, path)?;
    }
    for (index, child) in block.children.iter().enumerate() {
        check_block(child, ids, &format!("{path}/{index}"))?;
    }
    Ok(())
}

fn check_rich_text(rt: &RichText, path: &str) -> Result<(), String> {
    if rt.text.is_empty() {
        if !rt.runs.is_empty() {
            return Err(format!("{path}: 空文本不应有 runs"));
        }
        return Ok(());
    }
    if rt.runs.is_empty() {
        return Err(format!("{path}: 非空文本缺少 runs"));
    }
    let mut cursor = 0usize;
    let mut previous: Option<&Marks> = None;
    for (index, run) in rt.runs.iter().enumerate() {
        if run.range.start != cursor {
            return Err(format!(
                "{path}: runs[{index}] 起点 {} 与上一 run 终点 {cursor} 不连续/重叠",
                run.range.start
            ));
        }
        if run.range.end <= run.range.start || run.range.end > rt.text.len() {
            return Err(format!("{path}: runs[{index}] 范围 {:?} 越界", run.range));
        }
        if !rt.text.is_char_boundary(run.range.start) || !rt.text.is_char_boundary(run.range.end) {
            return Err(format!(
                "{path}: runs[{index}] 范围 {:?} 不在字符边界",
                run.range
            ));
        }
        let slice = &rt.text[run.range.clone()];
        if let Some(object) = &run.marks.inline {
            if slice != "\u{FFFC}" {
                return Err(format!(
                    "{path}: runs[{index}] 带行内对象标记但文本不是单个 U+FFFC"
                ));
            }
            if run.marks.has_text_style() {
                return Err(format!(
                    "{path}: runs[{index}] 行内对象不允许携带文本样式位"
                ));
            }
            if !object.allows_link() && run.marks.link.is_some() {
                return Err(format!("{path}: runs[{index}] 换行对象不允许携带链接"));
            }
        } else if slice.contains(OBJECT_CHAR) {
            return Err(format!(
                "{path}: runs[{index}] 含裸 U+FFFC 字符但无行内对象标记"
            ));
        }
        // 行内对象各占一个 run（相邻同类型对象也保持独立），不参与同 marks 合并。
        if run.marks.inline.is_none() && previous.is_some_and(|marks| marks == &run.marks) {
            return Err(format!("{path}: runs[{index}] 与上一 run 样式相同但未合并"));
        }
        previous = Some(&run.marks);
        cursor = run.range.end;
    }
    if cursor != rt.text.len() {
        return Err(format!(
            "{path}: runs 覆盖率 {} 不等于文本长度 {}",
            cursor,
            rt.text.len()
        ));
    }
    Ok(())
}

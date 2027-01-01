//! `[TOC]` 块识别与文档大纲条目（`RichDoc` 纯逻辑；semantic / typeset / export 共用）。
//!
//! 按分层守卫，本模块不读 `parse` AST：标题文本取 `RichDoc` 块投影（去标记的显示文本）。

use std::hash::{Hash, Hasher};

use crate::document::model::{Block, BlockKind, RichDoc, RichText, block_plain_text};
use crate::heading::{TocEntry, toc_entries};

/// `[TOC]` 独占段落判定：纯文本、无样式、大小写不敏感、任意位置。
pub(crate) fn is_toc_text(text: &RichText) -> bool {
    let trimmed = text.text.trim();
    trimmed.eq_ignore_ascii_case("[toc]")
        && !trimmed.is_empty()
        && !text.runs.is_empty()
        && text.runs.iter().all(|run| run.marks.is_plain())
}

pub(crate) fn is_toc_block(block: &Block) -> bool {
    matches!(block.kind, BlockKind::Paragraph) && is_toc_text(&block.text)
}

/// 收集整篇文档标题（递归容器，块顺序）→ 目录条目（slug 与标题锚点同口径）。
pub(crate) fn doc_toc_entries(doc: &RichDoc) -> Vec<TocEntry> {
    let mut items: Vec<(u8, String)> = Vec::new();
    collect_headings(&doc.blocks, &mut items);
    toc_entries(items.iter().map(|(depth, text)| (*depth, text.as_str())))
}

fn collect_headings(blocks: &[Block], out: &mut Vec<(u8, String)>) {
    for block in blocks {
        if let BlockKind::Heading { level } = &block.kind {
            out.push((*level, block_plain_text(block)));
        }
        collect_headings(&block.children, out);
    }
}

/// 大纲签名（TOC 块级缓存键用）：标题层级/文本/slug 任一变化都会使 TOC 块失效。
pub(crate) fn doc_toc_signature(doc: &RichDoc) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for entry in doc_toc_entries(doc) {
        entry.depth.hash(&mut hasher);
        entry.text.hash(&mut hasher);
        entry.slug.hash(&mut hasher);
    }
    hasher.finish()
}

//! WikiLink 引用收集（Phase-30 M4）：从 `RichDoc` 提取普通文本中的 WikiLink，
//! 供 App/工作区批量解析结果表使用；不解析目标、不读文件系统。
//!
//! 与 L1 `semantic/inline_atoms.rs` 同口径：只在普通 `Text` run 内识别（跳过代码、
//! 行内对象、代码块、HTML 块与 frontmatter），表格单元格单独遍历。

use crate::document::model::{Block, BlockKind, RichDoc, RichText};
use crate::note_dialect::{DialectPiece, split_note_dialect, wiki_link_href};

/// 文档中的一条 WikiLink 引用；`href` 与布局/场景中 `HitRegion::Link.url` 同编码。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WikiLinkRef {
    pub href: String,
    pub target: String,
    pub anchor: Option<String>,
}

/// 按文档顺序收集全部 WikiLink 引用（含别名/锚点组合产生的同一 href）。
pub fn collect_wiki_links(doc: &RichDoc) -> Vec<WikiLinkRef> {
    let mut out = Vec::new();
    collect_blocks(&doc.blocks, &mut out);
    out
}

fn collect_blocks(blocks: &[Block], out: &mut Vec<WikiLinkRef>) {
    for block in blocks {
        match &block.kind {
            BlockKind::Table { header, rows, .. } => {
                for cell in header {
                    collect_text(cell, out);
                }
                for row in rows {
                    for cell in row {
                        collect_text(cell, out);
                    }
                }
            }
            // 这些块不经过 L1 普通 Text 行内通道（或不在界面上显示）。
            BlockKind::CodeBlock { .. }
            | BlockKind::HtmlBlock { .. }
            | BlockKind::MathBlock { .. }
            | BlockKind::Image { .. }
            | BlockKind::ThematicBreak
            | BlockKind::Frontmatter { .. }
            | BlockKind::Definition { .. }
            | BlockKind::Raw { .. } => {}
            _ => collect_text(&block.text, out),
        }
        collect_blocks(&block.children, out);
    }
}

fn collect_text(rich: &RichText, out: &mut Vec<WikiLinkRef>) {
    if rich.runs.is_empty() && !rich.text.is_empty() {
        collect_slice(&rich.text, None, out);
        return;
    }
    for run in &rich.runs {
        if run.marks.code || run.marks.inline.is_some() {
            continue;
        }
        let Some(slice) = rich.text.get(run.range.clone()) else {
            continue;
        };
        let prev = rich
            .text
            .get(..run.range.start.min(rich.text.len()))
            .and_then(|prefix| prefix.chars().next_back());
        collect_slice(slice, prev, out);
    }
}

fn collect_slice(slice: &str, prev: Option<char>, out: &mut Vec<WikiLinkRef>) {
    for piece in split_note_dialect(slice, prev) {
        if let DialectPiece::WikiLink { target, anchor, .. } = piece {
            out.push(WikiLinkRef {
                href: wiki_link_href(&target, anchor.as_deref()),
                target,
                anchor,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::import;

    #[test]
    fn collects_plain_text_and_table_cells_skipping_code_and_html() {
        let doc = import(
            "正文 [[头|别名]] 与 `[[代码]]`\n\n| A | B |\n|---|---|\n| [[单元格#节]] | x |\n\n```\n[[围栏]]\n```\n\n<div>[[HTML]]</div>\n",
        )
        .expect("import");
        let links = collect_wiki_links(&doc);
        let hrefs: Vec<&str> = links.iter().map(|link| link.href.as_str()).collect();
        assert_eq!(hrefs, vec!["[[头]]", "[[单元格#节]]"], "{links:?}");
        assert_eq!(links[0].target, "头");
        assert_eq!(links[1].anchor.as_deref(), Some("节"));
    }

    #[test]
    fn collects_anchors_only_links_and_nested_blocks() {
        let doc = import("- 项 [[#本地]]\n\n> 引 [[目标#锚]]\n").expect("import");
        let hrefs: Vec<String> = collect_wiki_links(&doc)
            .into_iter()
            .map(|link| link.href)
            .collect();
        assert_eq!(hrefs, vec!["[[#本地]]", "[[目标#锚]]"]);
    }
}

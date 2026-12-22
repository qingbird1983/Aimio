//! 解析源文档为翻译单元与顶层块范围（大纲映射、块范围、富文档模型）。

use std::ops::Range;

use aimio_markdown::document::{RichDoc, import_document};
use aimio_markdown::parse::{Document, Heading, outline};

use crate::unit::{TranslationUnit, split_units};

/// 一次后台解析的全部产物(文档本体供预览/翻译渲染)。
pub struct Parsed {
    pub doc: Document,
    /// 统一文档模型，Phase-12 起排版/编辑消费；解析失败为 None。
    pub rich: Option<RichDoc>,
    pub units: Vec<TranslationUnit>,
    pub outline: Vec<Heading>,
    /// 每个大纲标题所在的顶层块下标(与 `outline` 平行;目录跳转用)。
    pub outline_blocks: Vec<usize>,
    pub block_ranges: Vec<Range<usize>>,
}

/// 解析原文:文档本体、统一文档模型、翻译单元与顶层块范围;解析失败时返回空壳。
pub fn parse_units(source: &str) -> Parsed {
    match Document::parse(source) {
        Ok(doc) => {
            let rich = import_document(&doc, source).ok();
            let units = split_units(&doc);
            let outline = outline(&doc);
            let block_ranges: Vec<Range<usize>> =
                doc.blocks().iter().map(|block| block.range()).collect();
            let outline_blocks = outline
                .iter()
                .map(|heading| {
                    block_ranges
                        .iter()
                        .position(|range| {
                            range.start <= heading.range.start && heading.range.start < range.end
                        })
                        .unwrap_or(0)
                })
                .collect();
            Parsed {
                doc,
                rich,
                units,
                outline,
                outline_blocks,
                block_ranges,
            }
        }
        Err(_) => Parsed {
            doc: Document::parse("").expect("empty source parses"),
            rich: None,
            units: Vec::new(),
            outline: Vec::new(),
            outline_blocks: Vec::new(),
            block_ranges: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_units_maps_headings_to_top_level_blocks() {
        let parsed = parse_units("# 标题\n\n正文\n\n## 小节\n\n内容\n");
        assert_eq!(parsed.outline.len(), 2);
        assert_eq!(parsed.outline_blocks.len(), 2);
        assert!(parsed.rich.is_some());
        assert!(!parsed.units.is_empty());
        assert_eq!(parsed.block_ranges.len(), parsed.doc.blocks().len());
        assert!(
            parsed
                .outline_blocks
                .iter()
                .all(|&block| block < parsed.block_ranges.len())
        );
    }

    #[test]
    fn invalid_source_returns_empty_shell() {
        let parsed = parse_units("");
        assert!(parsed.units.is_empty());
        assert!(parsed.outline.is_empty());
        assert!(parsed.block_ranges.is_empty());
    }
}

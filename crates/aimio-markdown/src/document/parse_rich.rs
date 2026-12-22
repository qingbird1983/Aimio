//! 后端组合入口：Markdown 原文 → `RichDoc` + 脚注索引（Phase-18；app `translate_base::parse_row`
//! 的装配逻辑下沉，避免 UI 层重复组合 parse/import/footnote）。

use super::footnote::FootnoteIndex;
use crate::parse::{Document, ParseError};

use super::import_document;
use super::model::RichDoc;

/// 解析、导入并构建脚注索引；调用方只需消费结果。
pub fn parse_rich(source: &str) -> Result<(RichDoc, FootnoteIndex), ParseError> {
    let doc = Document::parse(source)?;
    let rich = import_document(&doc, source)?;
    let footnotes = FootnoteIndex::build(&doc);
    Ok((rich, footnotes))
}

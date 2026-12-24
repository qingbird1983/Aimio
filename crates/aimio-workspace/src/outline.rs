//! 大纲标题纯文本提取与译文标题映射（纯逻辑，不碰 UI）。

use aimio_markdown::parse::{Document, Heading, outline};
use aimio_translate::{TranslationCache, TranslationUnit, UnitKind};

/// 解析源 Markdown 提取大纲；解析失败返回空。
pub fn extract_outline(source: &str) -> Vec<Heading> {
    Document::parse(source)
        .map(|doc| outline(&doc))
        .unwrap_or_default()
}

/// 标题译文转纯文本:取第一行,去掉前导 `#`,再按行内 Markdown 解析去标记。
pub fn heading_plain(markdown: &str) -> Option<String> {
    let line = markdown.lines().find(|line| !line.trim().is_empty())?;
    let source = line.trim_start().trim_start_matches('#').trim();
    if source.is_empty() {
        return None;
    }
    extract_outline(&format!("# {source}"))
        .into_iter()
        .next()
        .map(|heading| heading.text)
        .filter(|text| !text.is_empty())
}

/// 重建标题纯文本缓存:每条大纲找命中译文的标题单元,译文按 [`heading_plain`] 转纯文本。
/// 无译文/无对应标题单元为 `None`（App 回落原文标题）。
pub fn plain_titles(
    outline: &[Heading],
    units: &[TranslationUnit],
    cache: &TranslationCache,
) -> Vec<Option<String>> {
    if outline.is_empty() || units.is_empty() || cache.is_empty() {
        return vec![None; outline.len()];
    }
    // 单元按范围起点索引：标题数 × 单元数的线性查找在长文档上可达数千万次比较（Q-211）。
    let mut by_start: std::collections::HashMap<usize, &TranslationUnit> =
        std::collections::HashMap::with_capacity(units.len());
    for unit in units {
        by_start.entry(unit.range().start).or_insert(unit);
    }
    outline
        .iter()
        .map(|heading| {
            let unit = by_start
                .get(&heading.range.start)
                .copied()
                .filter(|unit| unit.kind() == UnitKind::Heading && unit.range() == heading.range);
            unit.and_then(|unit| cache.get(unit.key()))
                .and_then(heading_plain)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_plain_strips_prefix_and_inline_markup() {
        assert_eq!(
            heading_plain("## 中文**标题**").as_deref(),
            Some("中文标题")
        );
        assert_eq!(heading_plain("###   "), None);
    }

    #[test]
    fn extract_outline_reads_headings_and_plain_titles_falls_back_to_none() {
        let outline = extract_outline("# 甲\n\n正文\n\n## 乙 **粗**\n");
        let texts: Vec<&str> = outline.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts, ["甲", "乙 粗"]);
        assert!(extract_outline("正文").is_empty());

        let units: Vec<TranslationUnit> = Vec::new();
        let cache = TranslationCache::new();
        let titles = plain_titles(&outline, &units, &cache);
        assert_eq!(titles.len(), outline.len());
        assert!(titles.iter().all(Option::is_none));
    }
}

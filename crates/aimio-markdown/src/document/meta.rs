//! 文档级只读元信息（Phase-12 W1 G1/G2/G4）：脚注编号/回链、引用定义表、图片元信息。
//!
//! 唯一解析口径：编辑展示、统一基座、阅读覆盖层都从这里读取，不再各自解析源码片段。

use std::collections::HashMap;

use crate::parse::{Document, NodeKind};

use crate::document::model::{Block, BlockKind, InlineObject, OBJECT_CHAR, RichDoc, RichText};

/// 文档级元信息（由 `RichDoc` 结构一次扫描得到）。
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct DocMeta {
    /// 脚注标识 → 编号（正文引用顺序优先，未引用定义按文档序补）。
    pub footnote_numbers: HashMap<String, u32>,
    /// 编号 → 正文引用次数（脚注定义 `↩` 回链数）。
    pub footnote_backlinks: HashMap<u32, usize>,
    /// 引用定义标识（规范化）→ URL。
    pub definitions: HashMap<String, String>,
}

/// 扫描文档构建元信息（不含脚注/定义的文档只做结构遍历，不解析源码）。
pub fn doc_meta(doc: &RichDoc) -> DocMeta {
    let mut meta = DocMeta::default();
    let mut next = 1u32;
    for block in &doc.blocks {
        collect_refs(block, &mut meta, &mut next);
    }
    for block in &doc.blocks {
        collect_defs(block, &mut meta.definitions);
    }
    for block in &doc.blocks {
        collect_footnote_defs(block, &mut meta.footnote_numbers, &mut next);
    }
    meta
}

fn collect_refs(block: &Block, meta: &mut DocMeta, next: &mut u32) {
    scan_text_refs(&block.text, meta, next);
    if let BlockKind::Table { header, rows, .. } = &block.kind {
        for cell in header.iter().chain(rows.iter().flatten()) {
            scan_text_refs(cell, meta, next);
        }
    }
    for child in &block.children {
        collect_refs(child, meta, next);
    }
}

fn scan_text_refs(text: &RichText, meta: &mut DocMeta, next: &mut u32) {
    for run in &text.runs {
        if let Some(InlineObject::FootnoteRef { identifier, .. }) = &run.marks.inline {
            let number = *meta
                .footnote_numbers
                .entry(identifier.clone())
                .or_insert_with(|| {
                    let number = *next;
                    *next += 1;
                    number
                });
            *meta.footnote_backlinks.entry(number).or_default() += 1;
        }
    }
}

fn collect_footnote_defs(block: &Block, numbers: &mut HashMap<String, u32>, next: &mut u32) {
    if let BlockKind::FootnoteDefinition { identifier, .. } = &block.kind {
        numbers.entry(identifier.clone()).or_insert_with(|| {
            let number = *next;
            *next += 1;
            number
        });
    }
    for child in &block.children {
        collect_footnote_defs(child, numbers, next);
    }
}

fn collect_defs(block: &Block, out: &mut HashMap<String, String>) {
    if let BlockKind::Definition { raw } = &block.kind {
        for line in raw.lines() {
            let line = line.trim_start();
            let Some(rest) = line.strip_prefix('[') else {
                continue;
            };
            let Some((label, after)) = rest.split_once("]:") else {
                continue;
            };
            let Some(url) = definition_url(after) else {
                continue;
            };
            out.entry(normalize_label(label)).or_insert(url);
        }
    }
    for child in &block.children {
        collect_defs(child, out);
    }
}

/// 引用式链接/图片定义标识规范化（折叠空白 + 小写）。
pub fn normalize_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// 定义行 `[label]: <url> "title"` 中 `]:` 之后的 URL 部分。
pub fn definition_url(after: &str) -> Option<String> {
    let after = after.trim();
    if let Some(inner) = after.strip_prefix('<') {
        return inner.split_once('>').map(|(url, _)| url.to_owned());
    }
    after
        .split_whitespace()
        .next()
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

/// Frontmatter 折叠摘要：`title:` 行优先，否则首行（与预览同口径）。
pub fn frontmatter_summary(raw: &str) -> String {
    raw.lines()
        .find(|line| line.trim_start().starts_with("title:"))
        .or_else(|| raw.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// Frontmatter 键值对展开：轻量 YAML 子集（手写、零新依赖），输出扁平
/// `(点分键, 标量)` 行，行序与原文一致。
///
/// 支持：嵌套映射（缩进层级，子键合并为 `author.name`）、块序列（`- item`
/// 逐行归属最近的映射键）、流式序列（`tags: [a, b]` 拆成多行）、引号值剥壳。
/// 不支持：多行字面量（`|`/`>`）、锚点、列表项内嵌映射（含 `:` 的列表项按
/// 标量原样输出）——frontmatter 常见形态（tags/aliases/author 等）覆盖内。
///
/// research 44·C1：展开卡此前按行 `split_once(':')`，无冒号的列表项整行
/// 丢弃、嵌套键缩进层级丢失。
pub fn frontmatter_entries(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // 键路径栈：`(缩进, 键)`，路径 = 栈中键的点分连接。
    let mut stack: Vec<(usize, String)> = Vec::new();
    let path = |stack: &[(usize, String)]| {
        stack
            .iter()
            .map(|(_, key)| key.as_str())
            .collect::<Vec<_>>()
            .join(".")
    };
    for line in raw.lines() {
        let text = line.trim_end();
        let trimmed = text.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = text.len() - trimmed.len();
        // 块序列项：归属最近映射键，不改栈（`tags:` 与 `- a` 同缩进也合法）。
        if let Some(item) = trimmed.strip_prefix('-') {
            let item = item.trim();
            let key_path = path(&stack);
            if !key_path.is_empty() && !item.is_empty() {
                out.push((key_path, strip_quotes(item)));
            }
            continue;
        }
        let Some((key, value)) = split_key(trimmed) else {
            continue;
        };
        // 归层：弹掉缩进 ≥ 当前行缩进的层，剩下的栈顶即父层，压入本键。
        while stack.last().is_some_and(|(i, _)| *i >= indent) {
            stack.pop();
        }
        stack.push((indent, key.to_owned()));
        let key_path = path(&stack);
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        // 流式序列 `[a, b]`：拆成多行；其余按标量（剥引号）。
        if value.starts_with('[') && value.ends_with(']') {
            for item in value[1..value.len() - 1].split(',') {
                let item = item.trim();
                if !item.is_empty() {
                    out.push((key_path.clone(), strip_quotes(item)));
                }
            }
        } else {
            out.push((key_path, strip_quotes(value)));
        }
    }
    out
}

/// 键值行拆分：首个 `:` 左键右值（键不可空）。
fn split_key(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let key = key.trim();
    (!key.is_empty()).then_some((key, value))
}

/// 剥对称引号（成对的 `'` / `"`）。
fn strip_quotes(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && matches!(
            (bytes[0], bytes[bytes.len() - 1]),
            (b'"', b'"') | (b'\'', b'\'')
        )
    {
        return value[1..value.len() - 1].to_owned();
    }
    value.to_owned()
}

/// 图片元信息（URL/替代文本/title；引用式图片按定义表解析）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageMeta {
    pub url: String,
    pub alt: String,
    pub title: Option<String>,
}

/// 独占图片源码块（`![alt](url "title")` / 引用图）→ 图片元信息；非单图返回 `None`。
pub fn image_source_meta(source: &str, defs: &HashMap<String, String>) -> Option<ImageMeta> {
    if source.trim().is_empty() {
        return None;
    }
    // 引用式图片单独解析时拿不到文档定义表：附带定义行让解析器还原为图片节点。
    let parsed_source;
    let input = if source.contains("][") && !defs.is_empty() {
        let mut text = source.to_owned();
        for (label, url) in defs {
            text.push_str(&format!("\n\n[{label}]: {url}"));
        }
        parsed_source = text;
        parsed_source.as_str()
    } else {
        source
    };
    let doc = Document::parse(input).ok()?;
    let content: Vec<_> = doc
        .blocks()
        .iter()
        .filter(|block| !matches!(block.kind(), NodeKind::Definition { .. }))
        .collect();
    if content.len() != 1 || !matches!(content[0].kind(), NodeKind::Paragraph) {
        return None;
    }
    let mut children = content[0].children().iter();
    let only = children.next()?;
    if children.next().is_some() {
        return None;
    }
    match only.kind() {
        NodeKind::Image { alt, url, title } => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
            title: title.clone(),
        }),
        NodeKind::ImageReference {
            identifier, alt, ..
        } => {
            let url = defs.get(&normalize_label(identifier))?.clone();
            Some(ImageMeta {
                url,
                alt: alt.clone(),
                title: None,
            })
        }
        _ => None,
    }
}

/// 行内图片对象（直接图或可解析引用图）→ 图片元信息。
pub fn image_object_meta(
    object: &InlineObject,
    defs: &HashMap<String, String>,
) -> Option<ImageMeta> {
    match object {
        InlineObject::Image { url, alt, title } => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
            title: title.clone(),
        }),
        InlineObject::ImageRef {
            identifier, alt, ..
        } => {
            let url = defs.get(&normalize_label(identifier))?.clone();
            Some(ImageMeta {
                url,
                alt: alt.clone(),
                title: None,
            })
        }
        _ => None,
    }
}

/// 整段仅一个行内图片对象（含链接包裹/引用图）→ 图片元信息。
/// 预期消费方：编辑页图片属性展示（尚未接入，当前仅本模块测试消费；保留勿删）。
pub fn image_meta(text: &RichText, defs: &HashMap<String, String>) -> Option<ImageMeta> {
    if !text.text.starts_with(OBJECT_CHAR) || text.text.chars().count() != 1 {
        return None;
    }
    let run = text.runs.iter().find(|run| {
        matches!(
            run.marks.inline,
            Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
        )
    })?;
    run.marks
        .inline
        .as_ref()
        .and_then(|object| image_object_meta(object, defs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::import::import;

    #[test]
    fn doc_meta_numbers_footnotes_and_collects_definitions() {
        let doc = import(
            "甲[^b] 乙[^a] 丙[^b]\n\n[d]: https://example.com/d \"D\"\n\n[^a]: A\n\n[^unused]: U\n\n[^b]: B\n",
        )
        .unwrap();
        let meta = doc_meta(&doc);
        assert_eq!(meta.footnote_numbers.get("b"), Some(&1));
        assert_eq!(meta.footnote_numbers.get("a"), Some(&2));
        assert_eq!(meta.footnote_numbers.get("unused"), Some(&3));
        assert_eq!(meta.footnote_backlinks.get(&1), Some(&2));
        assert_eq!(
            meta.definitions.get("d").map(String::as_str),
            Some("https://example.com/d")
        );
    }

    #[test]
    fn image_meta_reads_source_inline_and_reference_images() {
        let doc = import("![图](a.png \"标题\")\n\n[ref]: pic.png\n").unwrap();
        let meta = doc_meta(&doc);
        let from_source = image_source_meta("![图](a.png \"标题\")", &meta.definitions).unwrap();
        assert_eq!(from_source.url, "a.png");
        assert_eq!(from_source.alt, "图");
        assert_eq!(from_source.title.as_deref(), Some("标题"));
        let inline = RichText {
            text: OBJECT_CHAR.to_string(),
            runs: vec![crate::document::Run {
                range: 0..OBJECT_CHAR.len_utf8(),
                marks: crate::document::Marks {
                    inline: Some(InlineObject::Image {
                        url: "a.png".into(),
                        alt: "图".into(),
                        title: Some("标题".into()),
                    }),
                    ..Default::default()
                },
            }],
        };
        assert_eq!(image_meta(&inline, &meta.definitions), Some(from_source));
        let definition = image_source_meta("[ref]: pic.png\n", &meta.definitions);
        assert!(definition.is_none());
        let ref_image = image_source_meta("![alt][ref]", &meta.definitions).unwrap();
        assert_eq!(ref_image.url, "pic.png");
        assert_eq!(ref_image.alt, "alt");
        assert!(image_source_meta("正文", &meta.definitions).is_none());
    }

    #[test]
    fn frontmatter_entries_flatten_nested_and_lists() {
        // research 44·C1：嵌套映射与列表此前逐行 split_once(':') 被拍平丢失。
        let raw = "\
title: 自测文档
# 注释行
tags:
  - markdown
  - aimio
author:
  name: 某某
  url: https://example.com
aliases: [笔记, \"自测\", ]
counts:
- 1
- 2
quoted: 'hello world'
empty:
";
        assert_eq!(
            frontmatter_entries(raw),
            vec![
                ("title".to_owned(), "自测文档".to_owned()),
                ("tags".to_owned(), "markdown".to_owned()),
                ("tags".to_owned(), "aimio".to_owned()),
                ("author.name".to_owned(), "某某".to_owned()),
                ("author.url".to_owned(), "https://example.com".to_owned()),
                ("aliases".to_owned(), "笔记".to_owned()),
                ("aliases".to_owned(), "自测".to_owned()),
                ("counts".to_owned(), "1".to_owned()),
                ("counts".to_owned(), "2".to_owned()),
                ("quoted".to_owned(), "hello world".to_owned()),
            ]
        );
    }

    #[test]
    fn frontmatter_entries_survives_scalars_and_deeper_nesting() {
        // 标量键后跟更深缩进的子键；同层键替换路径末段。
        let raw = "a:\n  b: 1\n  c:\n    d: 2\ne: 3\n";
        assert_eq!(
            frontmatter_entries(raw),
            vec![
                ("a.b".to_owned(), "1".to_owned()),
                ("a.c.d".to_owned(), "2".to_owned()),
                ("e".to_owned(), "3".to_owned()),
            ]
        );
    }
}

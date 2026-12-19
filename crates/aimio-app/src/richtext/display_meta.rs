//! 展示项元信息：脚注编号/回链次数、引用定义 URL、callout 头与 frontmatter 摘要。

use std::collections::HashMap;

use aimio_md::{Document, NodeKind};
use aimio_richtext::{Block, BlockKind, InlineObject, OBJECT_CHAR, RichDoc, RichText};

use crate::preview::callout::{default_title, parse_callout_head};
use crate::preview::document_theme::CalloutKind;

#[derive(Default)]
pub(crate) struct DocMeta {
    /// 脚注标识 → 编号（引用顺序优先，未引用定义按文档序补）。
    pub(crate) footnote_numbers: HashMap<String, u32>,
    /// 编号 → 引用次数（脚注定义 `↩` 回链）。
    pub(crate) footnote_backlinks: HashMap<u32, usize>,
    /// 引用定义标识（规范化）→ URL。
    pub(crate) definitions: HashMap<String, String>,
}

pub(crate) fn doc_meta(doc: &RichDoc) -> DocMeta {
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

pub(crate) fn normalize_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn definition_url(after: &str) -> Option<String> {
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

/// 独占段落图片（与预览块级图片同口径：整段仅一个 Image/可解析的 ImageRef 对象）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ImageMeta {
    pub(crate) url: String,
    pub(crate) alt: String,
}

/// 解析独占图片源码块为预览所需的图片元信息：仅接受整段恰好一张图片（含可解析引用图），
/// 其余（编辑中/无效源码）无预览。
pub(crate) fn image_source_meta(source: &str, defs: &HashMap<String, String>) -> Option<ImageMeta> {
    if source.trim().is_empty() {
        return None;
    }
    let doc = Document::parse(source).ok()?;
    let blocks = doc.blocks();
    if blocks.len() != 1 || !matches!(blocks[0].kind(), NodeKind::Paragraph) {
        return None;
    }
    let mut children = blocks[0].children().iter();
    let only = children.next()?;
    if children.next().is_some() {
        return None;
    }
    match only.kind() {
        NodeKind::Image { alt, url, .. } => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
        }),
        NodeKind::ImageReference {
            identifier, alt, ..
        } => {
            let url = defs.get(&normalize_label(identifier))?.clone();
            Some(ImageMeta {
                url,
                alt: alt.clone(),
            })
        }
        _ => None,
    }
}

/// 整段仅一个行内图片对象（或可解析定义的引用图）时返回图片元信息。
pub(crate) fn image_meta(text: &RichText, defs: &HashMap<String, String>) -> Option<ImageMeta> {
    if !text.text.starts_with(OBJECT_CHAR) || text.text.chars().count() != 1 {
        return None;
    }
    let run = text.runs.iter().find(|run| {
        matches!(
            run.marks.inline,
            Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
        )
    })?;
    match &run.marks.inline {
        Some(InlineObject::Image { url, alt, .. }) => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
        }),
        Some(InlineObject::ImageRef {
            identifier, alt, ..
        }) => {
            let url = defs.get(&normalize_label(identifier))?.clone();
            Some(ImageMeta {
                url,
                alt: alt.clone(),
            })
        }
        _ => None,
    }
}

/// callout 头行（`[!NOTE] 可选标题`）→ 类型与显示标题（缺省类型名走 i18n）。
pub(crate) fn callout_meta(raw: &str) -> (CalloutKind, String) {
    match parse_callout_head(raw) {
        Some((kind, title)) => (
            kind,
            title.unwrap_or_else(|| default_title(kind).to_owned()),
        ),
        None => (CalloutKind::Note, raw.trim().to_owned()),
    }
}

/// frontmatter 折叠摘要：`title:` 行优先，否则首行（与预览 `render_frontmatter` 同口径）。
pub(crate) fn frontmatter_summary(raw: &str) -> String {
    raw.lines()
        .find(|line| line.trim_start().starts_with("title:"))
        .or_else(|| raw.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned()
}

//! 编辑页 HTML 块文本链接（Phase-22 统一链接浮层）：在 `BlockKind::HtmlBlock.raw` 中按出现
//! 顺序定位第 N 个带 href 的 `<a>`，读取/改写链接名称与地址、移除链接；仅标签级扫描，零 UI。

use std::ops::Range;

use crate::document::RichEditor;
use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_pos};
use crate::document::image_link_html as html;
use crate::document::link::{LinkContext, LinkContextMode};
use crate::document::model::*;

#[derive(Clone)]
struct Anchor {
    open_start: usize,
    open_end: usize,
    close: Option<(usize, usize)>,
    href: String,
    title: Option<String>,
}

/// 按 raw 出现顺序扫描带 href 的 `<a>`（无 href 的 `<a>` 也参与嵌套配对；注释跳过）。
fn anchors(raw: &str) -> Vec<Anchor> {
    let mut out: Vec<Anchor> = Vec::new();
    let mut stack: Vec<Option<usize>> = Vec::new();
    let mut i = 0usize;
    while i < raw.len() {
        let Some(rel) = raw[i..].find('<') else {
            break;
        };
        let start = i + rel;
        if raw[start..].starts_with("<!--") {
            let Some(end) = raw[start + 4..].find("-->") else {
                break;
            };
            i = start + 4 + end + 3;
            continue;
        }
        let Some(end) = html::tag_end(raw, start) else {
            break;
        };
        let (name, closing) = html::tag_name(raw, start, end);
        match name.as_str() {
            "a" if !closing => {
                let href = html::attr_value(raw, start, end, "href")
                    .map(|value| html::decode_entities(&value))
                    .map(|value| value.trim().to_owned())
                    .filter(|value| !value.is_empty());
                if let Some(href) = href {
                    let title = html::attr_value(raw, start, end, "title")
                        .map(|value| html::decode_entities(&value));
                    let index = out.len();
                    out.push(Anchor {
                        open_start: start,
                        open_end: end,
                        close: None,
                        href,
                        title,
                    });
                    stack.push(Some(index));
                } else if !html::self_closing(raw, start, end) {
                    stack.push(None);
                }
            }
            "a" => {
                if let Some(Some(index)) = stack.pop() {
                    out[index].close = Some((start, end));
                }
            }
            _ => {}
        }
        i = end;
    }
    out
}

/// `<a>` 内纯文本（剥标签 + 实体解码 + 空白归一；编辑面板“链接名称”）。
fn anchor_text(raw: &str, anchor: &Anchor) -> String {
    let Some((close_start, _)) = anchor.close else {
        return String::new();
    };
    let inner = raw.get(anchor.open_end..close_start).unwrap_or("");
    let mut plain = String::new();
    let mut i = 0usize;
    while i < inner.len() {
        match inner[i..].find('<') {
            Some(rel) => {
                plain.push_str(&inner[i..i + rel]);
                let tag_start = i + rel;
                match html::tag_end(inner, tag_start) {
                    Some(end) => i = end,
                    None => {
                        i = inner.len();
                    }
                }
            }
            None => {
                plain.push_str(&inner[i..]);
                i = inner.len();
            }
        }
    }
    html::decode_entities(&plain)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn html_raw(doc: &RichDoc, block: BlockId) -> Result<&str, EditError> {
    match &doc
        .find_block(block)
        .ok_or_else(|| EditError::InvalidPosition("html link target missing".into()))?
        .kind
    {
        BlockKind::HtmlBlock { raw } => Ok(raw.as_str()),
        _ => Err(EditError::Unsupported("html link target missing".into())),
    }
}

fn target(raw: &str, ordinal: u32) -> Result<Anchor, EditError> {
    anchors(raw)
        .into_iter()
        .nth(ordinal as usize)
        .ok_or_else(|| EditError::Unsupported("html text link missing".into()))
}

fn invalid_field(value: &str) -> bool {
    value.contains('\n') || value.contains('\r')
}

fn raw_plan(doc: &RichDoc, block: BlockId, next: String) -> Result<EditPlan, EditError> {
    let mut work = doc.clone();
    let target_block = work
        .find_block_mut(block)
        .ok_or_else(|| EditError::InvalidPosition("html link target missing".into()))?;
    let BlockKind::HtmlBlock { raw } = &mut target_block.kind else {
        return Err(EditError::Unsupported("html link target missing".into()));
    };
    *raw = next;
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            block,
            path: PlacePath::Text,
            offset: 0,
        }),
    )
}

/// 读取行内 RawHtml `<a href>` 包裹 Markdown 文本的链接上下文（`pos` 为链接文字内模型位置）。
pub fn inline_html_link_context(doc: &RichDoc, pos: &DocPos) -> Result<LinkContext, EditError> {
    validate_pos(doc, pos)?;
    let (text, url, title) = crate::document::image_link_runs::inline_text_context(doc, pos)?
        .ok_or_else(|| EditError::Unsupported("inline html link missing".into()))?;
    Ok(LinkContext {
        mode: LinkContextMode::EditExisting,
        text,
        url,
        title: title.unwrap_or_default(),
        ref_target: None,
    })
}

fn check_inline_fields(name: &str, url: &str) -> Result<(), EditError> {
    if name.is_empty() || url.is_empty() {
        return Err(EditError::InvalidText(
            "inline html link name and url are required".into(),
        ));
    }
    if invalid_field(name) || invalid_field(url) {
        return Err(EditError::InvalidText(
            "inline html link contains invalid characters".into(),
        ));
    }
    Ok(())
}

/// 写回行内 RawHtml 文本链接的名称与地址（保 title；一步撤销）。
pub fn set_inline_html_link(
    doc: &RichDoc,
    pos: &DocPos,
    name: &str,
    url: &str,
) -> Result<EditPlan, EditError> {
    let name = name.trim();
    let url = url.trim();
    check_inline_fields(name, url)?;
    validate_pos(doc, pos)?;
    let mut work = doc.clone();
    let offset = crate::document::image_link_runs::set_inline_text_link(&mut work, pos, name, url)?;
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            offset,
            ..pos.clone()
        }),
    )
}

/// 移除行内 RawHtml 文本链接的外层 `<a>` 标签，保留链接文字（一步撤销）。
pub fn remove_inline_html_link(doc: &RichDoc, pos: &DocPos) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    let mut work = doc.clone();
    let offset = crate::document::image_link_runs::remove_inline_text_link(&mut work, pos)?;
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            offset,
            ..pos.clone()
        }),
    )
}

/// 读取第 `ordinal` 个 HTML 文本链接的（名称、地址、title）；面板与写回共用同一 ordinal。
pub fn html_text_link_context(
    doc: &RichDoc,
    block: BlockId,
    ordinal: u32,
) -> Result<LinkContext, EditError> {
    let raw = html_raw(doc, block)?;
    let anchor = target(raw, ordinal)?;
    Ok(LinkContext {
        mode: LinkContextMode::EditExisting,
        text: anchor_text(raw, &anchor),
        url: anchor.href.clone(),
        title: anchor.title.clone().unwrap_or_default(),
        ref_target: None,
    })
}

/// 改写第 `ordinal` 个 HTML 文本链接的名称与地址（保留 title；一步撤销）。
pub fn set_html_text_link(
    doc: &RichDoc,
    block: BlockId,
    ordinal: u32,
    name: &str,
    url: &str,
) -> Result<EditPlan, EditError> {
    let name = name.trim();
    let url = url.trim();
    if name.is_empty() || url.is_empty() {
        return Err(EditError::InvalidText(
            "html link name and url are required".into(),
        ));
    }
    if invalid_field(name) || invalid_field(url) {
        return Err(EditError::InvalidText(
            "html link contains invalid characters".into(),
        ));
    }
    let raw = html_raw(doc, block)?;
    let anchor = target(raw, ordinal)?;
    let Some((close_start, _)) = anchor.close else {
        return Err(EditError::Unsupported(
            "html text link close tag missing".into(),
        ));
    };
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    html::set_attr_edits(
        raw,
        anchor.open_start,
        anchor.open_end,
        "href",
        url,
        &mut edits,
    );
    if anchor_text(raw, &anchor) != name {
        edits.push((anchor.open_end..close_start, escape_text(name)));
    }
    raw_plan(doc, block, html::apply_edits(raw, edits))
}

/// 移除第 `ordinal` 个 HTML 文本链接的外层 `<a>` 标签，保留链接文字与内部标记。
pub fn remove_html_text_link(
    doc: &RichDoc,
    block: BlockId,
    ordinal: u32,
) -> Result<EditPlan, EditError> {
    let raw = html_raw(doc, block)?;
    let anchor = target(raw, ordinal)?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    edits.push((anchor.open_start..anchor.open_end, String::new()));
    if let Some((close_start, close_end)) = anchor.close {
        edits.push((close_start..close_end, String::new()));
    }
    raw_plan(doc, block, html::apply_edits(raw, edits))
}

impl RichEditor {
    /// 写回 HTML 块内第 `ordinal` 个文本链接的名称与地址（一步撤销）。
    pub fn set_html_text_link(
        &mut self,
        block: BlockId,
        ordinal: u32,
        name: &str,
        url: &str,
    ) -> Result<(), EditError> {
        let plan = set_html_text_link(&self.doc, block, ordinal, name, url)?;
        self.apply(plan);
        Ok(())
    }

    /// 移除 HTML 块内第 `ordinal` 个文本链接的外层 `<a>`（一步撤销）。
    pub fn remove_html_text_link(&mut self, block: BlockId, ordinal: u32) -> Result<(), EditError> {
        let plan = remove_html_text_link(&self.doc, block, ordinal)?;
        self.apply(plan);
        Ok(())
    }

    /// 写回行内 RawHtml 文本链接的名称与地址（一步撤销）。
    pub fn set_inline_html_link(
        &mut self,
        pos: &DocPos,
        name: &str,
        url: &str,
    ) -> Result<(), EditError> {
        let plan = set_inline_html_link(&self.doc, pos, name, url)?;
        self.apply(plan);
        Ok(())
    }

    /// 移除行内 RawHtml 文本链接的外层 `<a>` 标签（一步撤销）。
    pub fn remove_inline_html_link(&mut self, pos: &DocPos) -> Result<(), EditError> {
        let plan = remove_inline_html_link(&self.doc, pos)?;
        self.apply(plan);
        Ok(())
    }
}

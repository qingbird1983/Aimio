//! HTML 片段 → 语义中间块（迁自 app `preview/html/build.rs` 的纯解析，零 UI/cpui）。
//!
//! 与原版的语义差异（M1 归一需要）：块对齐保留 `Option`（未显式指定不强行 Left）、
//! 标题不带粗体样式位（字重归 L2）、图片/link 保留 `title` 与链接目标、`<table>` 单元格对齐保留 `Option`。

use super::attrs::{element_align, find_descendant, image_attrs};
use super::parse::{self, Element, Node};
use super::table::parse_html_table;
use crate::semantic::image::ImageSizing;
use crate::semantic::source::{SourcePiece, append_source_pieces, push_source_piece_raw};
use crate::semantic::{Align, LinkTarget};

pub use super::table::HtmlTable;

#[derive(Clone, Default)]
pub(crate) struct InlineStyle {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    pub(crate) kbd: bool,
    pub(crate) sub: bool,
    pub(crate) sup: bool,
    /// 下划线（`<u>`/`<ins>`；Q-241·T4）。
    pub(crate) underline: bool,
    pub(crate) link: Option<String>,
    pub(crate) link_title: Option<String>,
    /// raw 中第几个有 href 的 `<a>` 开标签（与 `image_link_html` 文本锚点序一致）。
    pub(crate) link_anchor: Option<u32>,
    /// 行内 `style="color:…"` 的字面色（`0xRRGGBB`，research 44·C2）。
    pub(crate) color: Option<u32>,
    pub(crate) align: Option<Align>,
}

#[derive(Clone)]
pub struct Piece {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub kbd: bool,
    pub sub: bool,
    pub sup: bool,
    /// 下划线（`<u>`/`<ins>`；Q-241·T4）。
    pub underline: bool,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub link_anchor: Option<u32>,
    /// 行内 `style="color:…"` 的字面色（`0xRRGGBB`）。
    pub color: Option<u32>,
    /// 展示文字 → HTML raw 的源片段（空白折叠后仍逐字映射；分隔空格为空 = 合成）。
    pub source: Vec<SourcePiece>,
}

#[derive(Clone)]
pub struct ImageSpec {
    pub src: String,
    pub alt: String,
    pub title: Option<String>,
    pub width: Option<ImageSizing>,
    pub link: Option<LinkTarget>,
    pub align: Option<Align>,
}

#[derive(Clone)]
pub enum Block {
    Rich {
        pieces: Vec<Piece>,
        align: Option<Align>,
    },
    Heading {
        level: u8,
        pieces: Vec<Piece>,
        align: Option<Align>,
    },
    Image(ImageSpec),
    Divider,
    Break,
    /// HTML `<table>`：解析为行列，交统一表格语义。
    Table(HtmlTable),
}

pub fn blocks_of(value: &str, dark: bool) -> Vec<Block> {
    let nodes = parse::parse(value);
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut anchors = 0u32;
    collect(
        &nodes,
        &mut blocks,
        &mut runs,
        &InlineStyle::default(),
        dark,
        &mut anchors,
    );
    flush_runs(&mut blocks, &mut runs, &InlineStyle::default());
    blocks
}

pub(super) fn collect(
    nodes: &[Node],
    blocks: &mut Vec<Block>,
    runs: &mut Vec<Piece>,
    style: &InlineStyle,
    dark: bool,
    anchors: &mut u32,
) {
    for node in nodes {
        match node {
            Node::Text(text) => push_text(&text.text, &text.source, runs, style),
            Node::Element(element) => collect_element(element, blocks, runs, style, dark, anchors),
        }
    }
}

fn collect_element(
    element: &Element,
    blocks: &mut Vec<Block>,
    runs: &mut Vec<Piece>,
    style: &InlineStyle,
    dark: bool,
    anchors: &mut u32,
) {
    let name = element.name.as_str();
    match name {
        "script" | "style" | "template" | "noscript" | "head" | "title" => {}
        "br" => {
            flush_runs(blocks, runs, style);
            blocks.push(Block::Break);
        }
        "hr" => {
            flush_runs(blocks, runs, style);
            blocks.push(Block::Divider);
        }
        "img" => {
            flush_runs(blocks, runs, style);
            if let Some(image) = image_spec(element, style) {
                blocks.push(image);
            }
        }
        "picture" => {
            flush_runs(blocks, runs, style);
            if let Some(image) = picture_spec(element, dark, style) {
                blocks.push(image);
            }
        }
        "source" => {}
        "strong" | "b" => {
            let mut next = style.clone();
            next.bold = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "em" | "i" => {
            let mut next = style.clone();
            next.italic = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "code" | "samp" | "tt" => {
            let mut next = style.clone();
            next.code = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "kbd" => {
            let mut next = style.clone();
            next.kbd = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "sub" => {
            let mut next = style.clone();
            next.sub = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "sup" => {
            let mut next = style.clone();
            next.sup = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        // 下划线（Q-241·T4）：`<u>` 与 `<ins>`（ins 语义为插入，视觉同为下划线）。
        "u" | "ins" => {
            let mut next = style.clone();
            next.underline = true;
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "a" => {
            let mut next = style.clone();
            if let Some(href) = element
                .attr("href")
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                next.link = Some(href.to_owned());
                next.link_title = element.attr("title").map(str::to_owned);
                next.link_anchor = Some(*anchors);
                *anchors += 1;
            }
            // 链接内可含图片：继续递归，img 分支会 flush 并生成带链接目标的图片块。
            collect(&element.children, blocks, runs, &next, dark, anchors);
        }
        "table" => {
            flush_runs(blocks, runs, style);
            if let Some(table) = parse_html_table(element, style, dark, anchors) {
                blocks.push(Block::Table(table));
            }
        }
        "div" | "p" | "section" | "article" | "header" | "footer" | "main" | "center"
        | "details" | "summary" | "aside" | "nav" | "figure" | "figcaption" | "blockquote"
        | "dl" | "dt" | "dd" | "ul" | "ol" | "li" | "thead" | "tbody" | "tr" | "td" | "th"
        | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            flush_runs(blocks, runs, style);
            let mut next = style.clone();
            if let Some(align) = element_align(element) {
                next.align = Some(align);
            }
            if name == "summary" {
                next.bold = true;
            }
            if matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                let level = name[1..].parse::<u8>().unwrap_or(1);
                let mut heading_blocks = Vec::new();
                let mut heading_runs = Vec::new();
                collect(
                    &element.children,
                    &mut heading_blocks,
                    &mut heading_runs,
                    &next,
                    dark,
                    anchors,
                );
                flush_runs(&mut heading_blocks, &mut heading_runs, &next);
                if heading_blocks
                    .iter()
                    .all(|block| matches!(block, Block::Rich { .. }))
                {
                    let mut pieces = Vec::new();
                    for block in heading_blocks {
                        if let Block::Rich {
                            pieces: mut inner, ..
                        } = block
                        {
                            pieces.append(&mut inner);
                        }
                    }
                    if !pieces.is_empty() {
                        blocks.push(Block::Heading {
                            level,
                            pieces,
                            align: next.align,
                        });
                    }
                } else {
                    // 标题里夹了图片等非行内块：退化为普通块序列，内容不丢。
                    blocks.extend(heading_blocks);
                }
            } else {
                collect(&element.children, blocks, runs, &next, dark, anchors);
                flush_runs(blocks, runs, &next);
            }
        }
        // 行内容器（span 等）与未知标签：保留文字内容，透传样式；
        // `style="color:…"` 的字面色并入下一层（research 44·C2）。
        _ => {
            let mut next = style.clone();
            if let Some(color) = super::attrs::style_color(element) {
                next.color = Some(color);
            }
            collect(&element.children, blocks, runs, &next, dark, anchors)
        }
    }
}

/// 展示字符起点 → (raw 起点, raw 字节长度)；等长片段按字符 1:1，实体片段整字取 raw_len。
fn raw_offset_at(source: &[SourcePiece], pos: usize, ch_len: usize) -> Option<(usize, usize)> {
    let mut start = 0usize;
    for piece in source {
        let end = start + piece.len;
        if pos >= start && pos < end {
            let offset = piece.offset?;
            if piece.len == piece.raw_len {
                return Some((offset + (pos - start), ch_len));
            }
            return Some((offset, piece.raw_len));
        }
        start = end;
    }
    None
}

fn push_text(text: &str, source: &[SourcePiece], runs: &mut Vec<Piece>, style: &InlineStyle) {
    let mut flat = String::new();
    let mut flat_source: Vec<SourcePiece> = Vec::new();
    let mut last_space = false;
    for (byte, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if last_space {
                continue;
            }
            flat.push(' ');
            let span = raw_offset_at(source, byte, 1);
            push_source_piece_raw(
                &mut flat_source,
                1,
                span.map_or(1, |(_, raw_len)| raw_len),
                span.map(|(offset, _)| offset),
            );
            last_space = true;
        } else {
            flat.push(ch);
            let span = raw_offset_at(source, byte, ch.len_utf8());
            push_source_piece_raw(
                &mut flat_source,
                ch.len_utf8(),
                span.map_or(ch.len_utf8(), |(_, raw_len)| raw_len),
                span.map(|(offset, _)| offset),
            );
            last_space = false;
        }
    }
    if flat.is_empty() || (runs.is_empty() && flat.trim().is_empty()) {
        return;
    }
    if let Some(last) = runs.last_mut()
        && last.bold == style.bold
        && last.italic == style.italic
        && last.code == style.code
        && last.kbd == style.kbd
        && last.sub == style.sub
        && last.sup == style.sup
        && last.underline == style.underline
        && last.link == style.link
        && last.link_title == style.link_title
        && last.link_anchor == style.link_anchor
        && last.color == style.color
    {
        // 合成字符（如 `<br>` 产生的空格）先补 None 占位，保持 text 与 source 等长，
        // 否则整段映射退化为 Synthetic、后续真实文字也不可落光标。
        let covered: usize = last.source.iter().map(|part| part.len).sum();
        if last.text.len() > covered {
            let missing = last.text.len() - covered;
            push_source_piece_raw(&mut last.source, missing, missing, None);
        }
        last.text.push_str(&flat);
        append_source_pieces(&mut last.source, &flat_source);
        return;
    }
    runs.push(Piece {
        text: flat,
        bold: style.bold,
        italic: style.italic,
        code: style.code,
        kbd: style.kbd,
        sub: style.sub,
        sup: style.sup,
        underline: style.underline,
        link: style.link.clone(),
        link_title: style.link_title.clone(),
        link_anchor: style.link_anchor,
        color: style.color,
        source: flat_source,
    });
}

pub(super) fn flush_runs(blocks: &mut Vec<Block>, runs: &mut Vec<Piece>, style: &InlineStyle) {
    if runs.is_empty() {
        return;
    }
    let mut pieces = std::mem::take(runs);
    if let Some(last) = pieces.last_mut() {
        let trimmed = last.text.trim_end().to_owned();
        let removed = last.text.len() - trimmed.len();
        last.text = trimmed;
        let mut left = removed;
        while left > 0 {
            let Some(tail) = last.source.last_mut() else {
                break;
            };
            if tail.len <= left {
                left -= tail.len;
                last.source.pop();
            } else {
                tail.len -= left;
                if tail.raw_len == tail.len + left {
                    tail.raw_len -= left;
                }
                left = 0;
            }
        }
        if last.text.is_empty() {
            pieces.pop();
        }
    }
    if pieces.iter().any(|piece| !piece.text.trim().is_empty()) {
        blocks.push(Block::Rich {
            pieces,
            align: style.align,
        });
    }
}

fn image_spec(element: &Element, style: &InlineStyle) -> Option<Block> {
    let data = image_attrs(element)?;
    Some(Block::Image(ImageSpec {
        src: data.src,
        alt: data.alt,
        title: data.title,
        width: data.width,
        link: style.link.clone().map(|url| LinkTarget::Url {
            url,
            title: style.link_title.clone(),
        }),
        align: style.align,
    }))
}

fn picture_spec(picture: &Element, dark: bool, style: &InlineStyle) -> Option<Block> {
    let img = find_descendant(picture, "img")?;
    let mut block = image_spec(img, style)?;
    if dark
        && let Some(source) = find_descendant(picture, "source")
        && source
            .attr("media")
            .is_some_and(|media| media.to_ascii_lowercase().contains("dark"))
        && let Some(srcset) = source.attr("srcset")
        && let Some(first) = srcset
            .split(',')
            .next()
            .and_then(|item| item.split_whitespace().next())
        && !first.is_empty()
        && let Block::Image(image) = &mut block
    {
        image.src = first.to_owned();
    }
    Some(block)
}

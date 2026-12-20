//! HTML 片段 → 块/行内片段的组装（类型、collect、img/picture/width 解析、对齐传播）。

use super::parse::{self, Element, Node};

/// 块级对齐（`align` 属性 / `text-align` 内联样式 / `<center>`）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Default)]
pub(crate) struct InlineStyle {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    /// HTML 行内样式：`<kbd>` 键帽 / `<sub>` 下标 / `<sup>` 上标。
    pub(crate) kbd: bool,
    pub(crate) sub: bool,
    pub(crate) sup: bool,
    pub(crate) link: Option<String>,
    /// 块级对齐：`None` = 未显式指定（文本左对齐、图片默认居中）。
    pub(crate) align: Option<Align>,
}

#[derive(Clone)]
pub(crate) struct Piece {
    pub(crate) text: String,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    pub(crate) kbd: bool,
    pub(crate) sub: bool,
    pub(crate) sup: bool,
    pub(crate) link: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum WidthSpec {
    Px(f32),
    Pct(f32),
}

#[derive(Clone)]
pub(crate) struct ImageSpec {
    pub(crate) src: String,
    pub(crate) alt: String,
    pub(crate) width: Option<WidthSpec>,
    pub(crate) align: Align,
}

#[derive(Clone)]
pub(crate) enum Block {
    Rich {
        pieces: Vec<Piece>,
        align: Align,
    },
    Heading {
        level: u8,
        pieces: Vec<Piece>,
        align: Align,
    },
    Image(ImageSpec),
    Divider,
    Break,
    /// HTML `<table>`（W4）：解析为行列，交自研表格布局渲染。
    Table(HtmlTable),
}

#[derive(Clone)]
pub(crate) struct HtmlTable {
    pub(crate) rows: Vec<HtmlTableRow>,
}

#[derive(Clone)]
pub(crate) struct HtmlTableRow {
    pub(crate) header: bool,
    pub(crate) cells: Vec<HtmlTableCell>,
}

#[derive(Clone)]
pub(crate) struct HtmlTableCell {
    pub(crate) pieces: Vec<Piece>,
    /// 单元格内图片（`<img>` / `<picture>` / 链接包裹图片），渲染在文字块之前。
    pub(crate) images: Vec<ImageSpec>,
    /// 单元格显式 `width` 属性（`<th width="220">` 等，用作列宽下限）。
    pub(crate) width: Option<WidthSpec>,
    pub(crate) align: Align,
}

pub(crate) fn blocks_of(value: &str, dark: bool) -> Vec<Block> {
    let nodes = parse::parse(value);
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    collect(
        &nodes,
        &mut blocks,
        &mut runs,
        &InlineStyle::default(),
        dark,
    );
    flush_runs(&mut blocks, &mut runs, &InlineStyle::default());
    blocks
}

fn collect(
    nodes: &[Node],
    blocks: &mut Vec<Block>,
    runs: &mut Vec<Piece>,
    style: &InlineStyle,
    dark: bool,
) {
    for node in nodes {
        match node {
            Node::Text(text) => push_text(text, runs, style),
            Node::Element(element) => collect_element(element, blocks, runs, style, dark),
        }
    }
}

fn collect_element(
    element: &Element,
    blocks: &mut Vec<Block>,
    runs: &mut Vec<Piece>,
    style: &InlineStyle,
    dark: bool,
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
            if let Some(image) = image_spec(element, style.align) {
                blocks.push(image);
            }
        }
        "picture" => {
            flush_runs(blocks, runs, style);
            if let Some(image) = picture_spec(element, dark, style.align) {
                blocks.push(image);
            }
        }
        "source" => {}
        "strong" | "b" => {
            let mut next = style.clone();
            next.bold = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "em" | "i" => {
            let mut next = style.clone();
            next.italic = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "code" | "samp" | "tt" => {
            let mut next = style.clone();
            next.code = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "kbd" => {
            let mut next = style.clone();
            next.kbd = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "sub" => {
            let mut next = style.clone();
            next.sub = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "sup" => {
            let mut next = style.clone();
            next.sup = true;
            collect(&element.children, blocks, runs, &next, dark);
        }
        "a" => {
            let mut next = style.clone();
            if let Some(href) = element
                .attr("href")
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                next.link = Some(href.to_owned());
            }
            // 链接内可含图片：继续递归，img 分支会 flush 并生成图片块（不处理链接点击）。
            collect(&element.children, blocks, runs, &next, dark);
        }
        "table" => {
            flush_runs(blocks, runs, style);
            if let Some(table) = parse_html_table(element, style, dark) {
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
            if matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "summary") {
                next.bold = true;
            }
            if matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                let level = name[1..].parse::<u8>().unwrap_or(1);
                let align = next.align.unwrap_or(Align::Left);
                let mut heading_blocks = Vec::new();
                let mut heading_runs = Vec::new();
                collect(
                    &element.children,
                    &mut heading_blocks,
                    &mut heading_runs,
                    &next,
                    dark,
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
                            align,
                        });
                    }
                } else {
                    // 标题里夹了图片等非行内块：退化为普通块序列，内容不丢。
                    blocks.extend(heading_blocks);
                }
            } else {
                collect(&element.children, blocks, runs, &next, dark);
                flush_runs(blocks, runs, &next);
            }
        }
        // 行内容器（span 等）与未知标签：保留文字内容，透传样式。
        _ => collect(&element.children, blocks, runs, style, dark),
    }
}

/// 解析 `<table>` 为行列（表头：`<thead>` 内整行或整行都是 `<th>`）；不处理 colspan/rowspan。
fn parse_html_table(table: &Element, style: &InlineStyle, dark: bool) -> Option<HtmlTable> {
    let mut rows = Vec::new();
    collect_table_rows(&table.children, false, style, dark, &mut rows);
    (!rows.is_empty()).then_some(HtmlTable { rows })
}

fn collect_table_rows(
    nodes: &[Node],
    in_thead: bool,
    style: &InlineStyle,
    dark: bool,
    rows: &mut Vec<HtmlTableRow>,
) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        match element.name.as_str() {
            "thead" => collect_table_rows(&element.children, true, style, dark, rows),
            "tbody" | "tfoot" => collect_table_rows(&element.children, false, style, dark, rows),
            "tr" => {
                let mut cells = Vec::new();
                let mut all_th = true;
                for child in &element.children {
                    let Node::Element(cell) = child else {
                        continue;
                    };
                    if !matches!(cell.name.as_str(), "td" | "th") {
                        continue;
                    }
                    if cell.name != "th" {
                        all_th = false;
                    }
                    let align = element_align(cell).unwrap_or(Align::Left);
                    let (pieces, images) = cell_pieces(cell, style, dark);
                    cells.push(HtmlTableCell {
                        pieces,
                        images,
                        width: width_attr(cell),
                        align,
                    });
                }
                if !cells.is_empty() {
                    rows.push(HtmlTableRow {
                        header: in_thead || all_th,
                        cells,
                    });
                }
            }
            _ => {}
        }
    }
}

fn cell_pieces(cell: &Element, style: &InlineStyle, dark: bool) -> (Vec<Piece>, Vec<ImageSpec>) {
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut next = style.clone();
    if let Some(align) = element_align(cell) {
        next.align = Some(align);
    }
    collect(&cell.children, &mut blocks, &mut runs, &next, dark);
    flush_runs(&mut blocks, &mut runs, &next);
    let mut pieces = Vec::new();
    let mut images = Vec::new();
    let push_space = |pieces: &mut Vec<Piece>| {
        if !pieces.is_empty() {
            pieces.push(Piece {
                text: " ".to_owned(),
                bold: false,
                italic: false,
                code: false,
                kbd: false,
                sub: false,
                sup: false,
                link: None,
            });
        }
    };
    for block in blocks {
        match block {
            Block::Rich { pieces: mut p, .. } | Block::Heading { pieces: mut p, .. } => {
                if p.is_empty() {
                    continue;
                }
                push_space(&mut pieces);
                pieces.append(&mut p);
            }
            Block::Image(image) => images.push(image),
            Block::Break => {
                // 图片后的首部换行不产生前导空格（图文按块上下排）。
                if !pieces.is_empty() || images.is_empty() {
                    push_space(&mut pieces);
                }
            }
            Block::Divider | Block::Table(_) => {}
        }
    }
    (pieces, images)
}

/// 容器的块级对齐：`<center>` 固定居中；否则看 `align` 属性或内联 `text-align`。
pub(crate) fn element_align(element: &Element) -> Option<Align> {
    if element.name == "center" {
        return Some(Align::Center);
    }
    if let Some(align) = element.attr("align").and_then(parse_align) {
        return Some(align);
    }
    let style = element.attr("style")?;
    for declaration in style.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("text-align") {
            return parse_align(value);
        }
    }
    None
}

fn parse_align(raw: &str) -> Option<Align> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        "left" | "justify" => Some(Align::Left),
        _ => None,
    }
}

fn push_text(text: &str, runs: &mut Vec<Piece>, style: &InlineStyle) {
    let mut flat = String::new();
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_space {
                flat.push(' ');
                last_space = true;
            }
        } else {
            flat.push(ch);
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
        && last.link == style.link
    {
        last.text.push_str(&flat);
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
        link: style.link.clone(),
    });
}

fn flush_runs(blocks: &mut Vec<Block>, runs: &mut Vec<Piece>, style: &InlineStyle) {
    if runs.is_empty() {
        return;
    }
    let mut pieces = std::mem::take(runs);
    if let Some(last) = pieces.last_mut() {
        let trimmed = last.text.trim_end().to_owned();
        last.text = trimmed;
        if last.text.is_empty() {
            pieces.pop();
        }
    }
    if pieces.iter().any(|piece| !piece.text.trim().is_empty()) {
        blocks.push(Block::Rich {
            pieces,
            align: style.align.unwrap_or(Align::Left),
        });
    }
}

fn image_spec(element: &Element, align: Option<Align>) -> Option<Block> {
    let src = element
        .attr("src")
        .map(str::trim)
        .filter(|v| !v.is_empty())?;
    let alt = element.attr("alt").unwrap_or("").to_owned();
    let width = width_attr(element);
    Some(Block::Image(ImageSpec {
        src: src.to_owned(),
        alt,
        width,
        align: align.unwrap_or(Align::Center),
    }))
}

fn picture_spec(picture: &Element, dark: bool, align: Option<Align>) -> Option<Block> {
    let img = find_descendant(picture, "img")?;
    let mut block = image_spec(img, align)?;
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

fn find_descendant<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    for child in &element.children {
        if let Node::Element(el) = child {
            if el.name == name {
                return Some(el);
            }
            if let Some(found) = find_descendant(el, name) {
                return Some(found);
            }
        }
    }
    None
}

fn width_attr(element: &Element) -> Option<WidthSpec> {
    if let Some(raw) = element.attr("width")
        && let Some(spec) = parse_width(raw)
    {
        return Some(spec);
    }
    let style = element.attr("style")?;
    for declaration in style.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("width")
            && let Some(spec) = parse_width(value)
        {
            return Some(spec);
        }
    }
    None
}

fn parse_width(raw: &str) -> Option<WidthSpec> {
    let value = raw.trim().trim_end_matches("!important").trim();
    if let Some(percent) = value.strip_suffix('%').or_else(|| value.strip_suffix("％")) {
        let percent = percent.trim().parse::<f32>().ok()?;
        if !percent.is_finite() || percent <= 0.0 {
            return None;
        }
        return Some(WidthSpec::Pct((percent / 100.0).min(1.0)));
    }
    let number = value
        .strip_suffix("px")
        .or_else(|| value.strip_suffix("PX"))
        .unwrap_or(value)
        .trim();
    let px = number.parse::<f32>().ok()?;
    if !px.is_finite() || px <= 0.0 {
        return None;
    }
    Some(WidthSpec::Px(px.min(4096.0)))
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod build_tests;

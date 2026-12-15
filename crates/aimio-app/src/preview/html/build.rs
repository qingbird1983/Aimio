//! HTML 片段 → 块/行内片段的组装（类型、collect、img/picture/width 解析）。

use super::parse::{self, Element, Node};

#[derive(Clone, Default)]
pub(super) struct InlineStyle {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) code: bool,
    pub(super) link: Option<String>,
}

#[derive(Clone)]
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) code: bool,
    pub(super) link: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum WidthSpec {
    Px(f32),
    Pct(f32),
}

#[derive(Clone)]
pub(super) struct ImageSpec {
    pub(super) src: String,
    pub(super) alt: String,
    pub(super) width: Option<WidthSpec>,
}

pub(super) enum Block {
    Rich(Vec<Piece>),
    Image(ImageSpec),
    Divider,
    Break,
}

pub(super) fn blocks_of(value: &str, dark: bool) -> Vec<Block> {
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
    flush_runs(&mut blocks, &mut runs);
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
            flush_runs(blocks, runs);
            blocks.push(Block::Break);
        }
        "hr" => {
            flush_runs(blocks, runs);
            blocks.push(Block::Divider);
        }
        "img" => {
            flush_runs(blocks, runs);
            if let Some(image) = image_spec(element) {
                blocks.push(image);
            }
        }
        "picture" => {
            flush_runs(blocks, runs);
            if let Some(image) = picture_spec(element, dark) {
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
        "code" | "kbd" | "samp" | "tt" => {
            let mut next = style.clone();
            next.code = true;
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
        "div" | "p" | "section" | "article" | "header" | "footer" | "main" | "center"
        | "details" | "summary" | "aside" | "nav" | "figure" | "figcaption" | "blockquote"
        | "dl" | "dt" | "dd" | "ul" | "ol" | "li" | "table" | "thead" | "tbody" | "tr" | "td"
        | "th" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            flush_runs(blocks, runs);
            let mut next = style.clone();
            if matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "summary") {
                next.bold = true;
            }
            collect(&element.children, blocks, runs, &next, dark);
            flush_runs(blocks, runs);
        }
        // 行内容器与未知标签：保留文字内容，透传样式。
        _ => collect(&element.children, blocks, runs, style, dark),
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
        link: style.link.clone(),
    });
}

fn flush_runs(blocks: &mut Vec<Block>, runs: &mut Vec<Piece>) {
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
        blocks.push(Block::Rich(pieces));
    }
}

fn image_spec(element: &Element) -> Option<Block> {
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
    }))
}

fn picture_spec(picture: &Element, dark: bool) -> Option<Block> {
    let img = find_descendant(picture, "img")?;
    let mut block = image_spec(img)?;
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
    if let Some(percent) = value.strip_suffix('%') {
        let fraction = percent.trim().parse::<f32>().ok()? / 100.0;
        return (fraction > 0.0).then_some(WidthSpec::Pct(fraction.min(1.0)));
    }
    let px = value
        .trim_end_matches("px")
        .trim_end_matches("PX")
        .trim()
        .parse::<f32>()
        .ok()?;
    (px > 0.0).then_some(WidthSpec::Px(px.min(4096.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks_for(value: &str, dark: bool) -> Vec<Block> {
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
        flush_runs(&mut blocks, &mut runs);
        blocks
    }

    #[test]
    fn block_images_and_picture_dark_source_are_extracted() {
        let blocks = blocks_for(
            r#"<div align="center"><img src="a.png" alt="A" width="50%"></div>"#,
            false,
        );
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            Block::Image(image) => {
                assert_eq!(image.src, "a.png");
                assert_eq!(image.alt, "A");
                assert!(matches!(image.width, Some(WidthSpec::Pct(p)) if (p - 0.5).abs() < 1e-6));
            }
            _ => panic!("expected image"),
        }

        let picture = r#"<picture>
            <source media="(prefers-color-scheme: dark)" srcset="https://x/dark.png 2x" />
            <source media="(prefers-color-scheme: light)" srcset="https://x/light.png" />
            <img alt="Chart" src="https://x/light.png" />
        </picture>"#;
        let dark = blocks_for(picture, true);
        let light = blocks_for(picture, false);
        let src_of = |blocks: &[Block]| match blocks.first() {
            Some(Block::Image(image)) => image.src.clone(),
            _ => String::new(),
        };
        assert_eq!(src_of(&dark), "https://x/dark.png");
        assert_eq!(src_of(&light), "https://x/light.png");
    }

    #[test]
    fn empty_container_renders_nothing_and_unknown_tags_keep_text() {
        assert!(blocks_for(r#"<div align="center">"#, false).is_empty());
        assert!(blocks_for("</div>", false).is_empty());
        let blocks = blocks_for("<p>hello <weird>world</weird></p>", false);
        match blocks.first() {
            Some(Block::Rich(pieces)) => {
                let text: String = pieces.iter().map(|piece| piece.text.as_str()).collect();
                assert_eq!(text.trim(), "hello world");
            }
            _ => panic!("expected rich text"),
        }
    }
}

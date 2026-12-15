//! HTML 片段 → 块/行内片段的组装（类型、collect、img/picture/width 解析、对齐传播）。

use super::parse::{self, Element, Node};

/// 块级对齐（`align` 属性 / `text-align` 内联样式 / `<center>`）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Default)]
pub(super) struct InlineStyle {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) code: bool,
    pub(super) link: Option<String>,
    /// 块级对齐：`None` = 未显式指定（文本左对齐、图片默认居中）。
    pub(super) align: Option<Align>,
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
    pub(super) align: Align,
}

pub(super) enum Block {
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

/// 容器的块级对齐：`<center>` 固定居中；否则看 `align` 属性或内联 `text-align`。
fn element_align(element: &Element) -> Option<Align> {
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
        flush_runs(&mut blocks, &mut runs, &InlineStyle::default());
        blocks
    }

    fn rich_text(blocks: &[Block]) -> String {
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Rich { pieces, .. } | Block::Heading { pieces, .. } => Some(
                    pieces
                        .iter()
                        .map(|piece| piece.text.as_str())
                        .collect::<String>(),
                ),
                _ => None,
            })
            .collect()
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
                assert_eq!(image.align, Align::Center);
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
        // 无显式对齐的图片默认居中。
        match &light[0] {
            Block::Image(image) => assert_eq!(image.align, Align::Center),
            _ => panic!("expected image"),
        }
    }

    #[test]
    fn align_propagates_nested_overrides_and_inline_style() {
        let blocks = blocks_for(
            r#"<div align="center"><p align="right">右</p><p>中</p><p style="text-align:right">右二</p></div><p style="text-align: center">样式居中</p><center>居中标签</center>"#,
            false,
        );
        let rich: Vec<(String, Align)> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Rich { pieces, align } => Some((
                    pieces.iter().map(|p| p.text.as_str()).collect::<String>(),
                    *align,
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            rich,
            vec![
                ("右".to_owned(), Align::Right),
                ("中".to_owned(), Align::Center),
                ("右二".to_owned(), Align::Right),
                ("样式居中".to_owned(), Align::Center),
                ("居中标签".to_owned(), Align::Center),
            ]
        );

        // 图片继承容器对齐；内层 <p align=left> 覆盖外层 center。
        let images = blocks_for(
            r#"<div align="center"><img src="a.png"><p align="left"><img src="b.png"></p></div><img src="c.png">"#,
            false,
        );
        let aligns: Vec<Align> = images
            .iter()
            .filter_map(|block| match block {
                Block::Image(image) => Some(image.align),
                _ => None,
            })
            .collect();
        assert_eq!(aligns, vec![Align::Center, Align::Left, Align::Center]);
    }

    #[test]
    fn headings_details_and_unknown_tags_keep_content() {
        let blocks = blocks_for(
            "<h2>标题 <em>强调</em></h2><details><summary>摘要</summary><p>展开正文</p></details>",
            false,
        );
        match &blocks[0] {
            Block::Heading {
                level,
                pieces,
                align,
            } => {
                assert_eq!(*level, 2);
                assert_eq!(*align, Align::Left);
                let text: String = pieces.iter().map(|p| p.text.as_str()).collect();
                assert_eq!(text, "标题 强调");
                assert!(pieces.iter().any(|p| p.italic));
            }
            _ => panic!("expected heading"),
        }
        assert!(rich_text(&blocks).contains("摘要"));
        assert!(rich_text(&blocks).contains("展开正文"));

        assert!(blocks_for(r#"<div align="center">"#, false).is_empty());
        assert!(blocks_for("</div>", false).is_empty());
        let unknown = blocks_for("<p>hello <weird>world</weird></p>", false);
        assert_eq!(rich_text(&unknown).trim(), "hello world");
    }

    #[test]
    fn width_bounds_reject_invalid_values() {
        assert!(parse_width("NaN").is_none());
        assert!(parse_width("inf").is_none());
        assert!(parse_width("0").is_none());
        assert!(parse_width("-20").is_none());
        assert!(parse_width("0%").is_none());
        assert!(parse_width("-5%").is_none());
        assert!(parse_width("NaNpx").is_none());
        assert!(parse_width("abc").is_none());
        assert!(matches!(parse_width("120px"), Some(WidthSpec::Px(px)) if px == 120.0));
        assert!(matches!(parse_width("120px !important"), Some(WidthSpec::Px(px)) if px == 120.0));
        assert!(matches!(parse_width("99999"), Some(WidthSpec::Px(px)) if px == 4096.0));
        assert!(matches!(parse_width("150%"), Some(WidthSpec::Pct(p)) if (p - 1.0).abs() < 1e-6));
        let image = r#"<img src="a.png" width="NaN" style="width: 0px" alt="坏宽度">"#;
        match &blocks_for(image, false)[0] {
            Block::Image(image) => assert!(image.width.is_none()),
            _ => panic!("expected image"),
        }
    }
}

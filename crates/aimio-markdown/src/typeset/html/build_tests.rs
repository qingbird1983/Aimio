//! build.rs 的单元测试（拆出守单文件 600 行）。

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

#[test]
fn html_table_cells_keep_images_widths_and_text() {
    let source = r#"<table><tr>
        <td width="33%" align="center"><img src="a.png" width="180" alt="A"><br><b>标题</b></td>
        <td><a href="https://x"><picture><source media="(prefers-color-scheme: dark)" srcset="dark.png"><img src="light.png" alt="B"></picture></a></td>
    </tr></table>"#;
    let blocks = blocks_for(source, false);
    let Block::Table(table) = &blocks[0] else {
        panic!("expected table");
    };
    let cell = &table.rows[0].cells[0];
    assert_eq!(cell.images.len(), 1);
    assert_eq!(cell.images[0].src, "a.png");
    assert!(matches!(cell.images[0].width, Some(WidthSpec::Px(px)) if px == 180.0));
    assert!(matches!(cell.width, Some(WidthSpec::Pct(p)) if (p - 0.33).abs() < 1e-6));
    assert_eq!(cell.align, Align::Center);
    let text: String = cell.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(text, "标题");
    let other = &table.rows[0].cells[1];
    assert_eq!(other.images.len(), 1);
    assert_eq!(other.images[0].src, "light.png");
    assert!(other.pieces.is_empty(), "image-only cell keeps no alt text");
    let dark = blocks_for(source, true);
    let Block::Table(dark_table) = &dark[0] else {
        panic!("expected dark table");
    };
    assert_eq!(dark_table.rows[0].cells[1].images[0].src, "dark.png");
}

/// 缩略下 HTML 百分比宽度不再叠加字号缩放（cpui README 的 49% 双截图曾被缩得很小）。
#[test]
fn html_image_width_scales_px_once_but_percent_not_twice() {
    let z = 0.2;
    let available = 120.0;
    assert!(
        (crate::typeset::image::html_image_width(super::WidthSpec::Pct(0.49), available, z) - 58.8)
            .abs()
            < 1e-4
    );
    assert!(
        (crate::typeset::image::html_image_width(super::WidthSpec::Px(72.0), available, z) - 14.4)
            .abs()
            < 1e-4
    );
}

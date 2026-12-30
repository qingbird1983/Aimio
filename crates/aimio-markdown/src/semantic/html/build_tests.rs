//! HTML 语义构树单元测试（原 `typeset/html/build_tests.rs` 适配 L1 类型）。

use super::attrs::parse_width;
use super::*;
use crate::semantic::Align;
use crate::semantic::image::ImageSizing;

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
    let blocks = blocks_of(
        r#"<div align="center"><img src="a.png" alt="A" width="50%"></div>"#,
        false,
    );
    assert_eq!(blocks.len(), 1);
    match &blocks[0] {
        Block::Image(image) => {
            assert_eq!(image.src, "a.png");
            assert_eq!(image.alt, "A");
            assert_eq!(image.align, Some(Align::Center));
            assert!(matches!(image.width, Some(ImageSizing::Percent(p)) if (p - 0.5).abs() < 1e-6));
        }
        _ => panic!("expected image"),
    }

    let picture = r#"<picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://x/dark.png 2x" />
        <source media="(prefers-color-scheme: light)" srcset="https://x/light.png" />
        <img alt="Chart" src="https://x/light.png" />
    </picture>"#;
    let dark = blocks_of(picture, true);
    let light = blocks_of(picture, false);
    let src_of = |blocks: &[Block]| match blocks.first() {
        Some(Block::Image(image)) => image.src.clone(),
        _ => String::new(),
    };
    assert_eq!(src_of(&dark), "https://x/dark.png");
    assert_eq!(src_of(&light), "https://x/light.png");
    // 无显式对齐的图片不强行指定（旧预览按居中渲染）。
    match &light[0] {
        Block::Image(image) => assert_eq!(image.align, None),
        _ => panic!("expected image"),
    }
}

#[test]
fn align_propagates_nested_overrides_and_inline_style() {
    let blocks = blocks_of(
        r#"<div align="center"><p align="right">右</p><p>中</p><p style="text-align:right">右二</p></div><p style="text-align: center">样式居中</p><center>居中标签</center>"#,
        false,
    );
    let rich: Vec<(String, Option<Align>)> = blocks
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
            ("右".to_owned(), Some(Align::Right)),
            ("中".to_owned(), Some(Align::Center)),
            ("右二".to_owned(), Some(Align::Right)),
            ("样式居中".to_owned(), Some(Align::Center)),
            ("居中标签".to_owned(), Some(Align::Center)),
        ]
    );

    // 图片继承容器对齐；内层 <p align=left> 覆盖外层 center。
    let images = blocks_of(
        r#"<div align="center"><img src="a.png"><p align="left"><img src="b.png"></p></div><img src="c.png">"#,
        false,
    );
    let aligns: Vec<Option<Align>> = images
        .iter()
        .filter_map(|block| match block {
            Block::Image(image) => Some(image.align),
            _ => None,
        })
        .collect();
    assert_eq!(aligns, vec![Some(Align::Center), Some(Align::Left), None]);
}

#[test]
fn headings_details_and_unknown_tags_keep_content() {
    let blocks = blocks_of(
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
            assert_eq!(*align, None);
            let text: String = pieces.iter().map(|p| p.text.as_str()).collect();
            assert_eq!(text, "标题 强调");
            assert!(pieces.iter().any(|p| p.italic));
        }
        _ => panic!("expected heading"),
    }
    assert!(rich_text(&blocks).contains("摘要"));
    assert!(rich_text(&blocks).contains("展开正文"));

    assert!(blocks_of(r#"<div align="center">"#, false).is_empty());
    assert!(blocks_of("</div>", false).is_empty());
    let unknown = blocks_of("<p>hello <weird>world</weird></p>", false);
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
    assert!(matches!(parse_width("120px"), Some(ImageSizing::Px(px)) if px == 120.0));
    assert!(matches!(parse_width("120px !important"), Some(ImageSizing::Px(px)) if px == 120.0));
    assert!(matches!(parse_width("99999"), Some(ImageSizing::Px(px)) if px == 4096.0));
    assert!(matches!(parse_width("150%"), Some(ImageSizing::Percent(p)) if (p - 1.0).abs() < 1e-6));
    let image = r#"<img src="a.png" width="NaN" style="width: 0px" alt="坏宽度">"#;
    match &blocks_of(image, false)[0] {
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
    let blocks = blocks_of(source, false);
    let Block::Table(table) = &blocks[0] else {
        panic!("expected table");
    };
    let cell = &table.rows[0].cells[0];
    assert_eq!(cell.images.len(), 1);
    assert_eq!(cell.images[0].src, "a.png");
    assert!(matches!(cell.images[0].width, Some(ImageSizing::Px(px)) if px == 180.0));
    assert!(matches!(cell.width, Some(ImageSizing::Percent(p)) if (p - 0.33).abs() < 1e-6));
    assert_eq!(cell.align, Some(Align::Center));
    let text: String = cell.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(text, "标题");
    let other = &table.rows[0].cells[1];
    assert_eq!(other.images.len(), 1);
    assert_eq!(other.images[0].src, "light.png");
    assert!(other.images[0].link.is_some());
    assert!(other.pieces.is_empty(), "image-only cell keeps no alt text");
    let dark = blocks_of(source, true);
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
        (crate::typeset::image::image_sizing_width(ImageSizing::Percent(0.49), available, z)
            .unwrap()
            - 58.8)
            .abs()
            < 1e-4
    );
    assert!(
        (crate::typeset::image::image_sizing_width(ImageSizing::Px(72.0), available, z).unwrap()
            - 14.4)
            .abs()
            < 1e-4
    );
}

#[test]
fn span_style_color_becomes_piece_color() {
    // research 44·C2：`style="color:…"` 此前在通配透传臂被丢弃。
    let blocks = blocks_of(
        r#"<span style="color:#ff8800">橙色</span> 与 <span style="color:red">红</span>"#,
        false,
    );
    let Block::Rich { pieces, .. } = &blocks[0] else {
        panic!("expected rich block");
    };
    assert_eq!(pieces.len(), 3);
    assert_eq!(pieces[0].text, "橙色");
    assert_eq!(pieces[0].color, Some(0xff8800));
    assert_eq!(pieces[1].text, " 与 ");
    assert_eq!(pieces[1].color, None);
    assert_eq!(pieces[2].text, "红");
    assert_eq!(pieces[2].color, Some(0xff0000));
}

#[test]
fn style_color_accepts_hex_rgb_and_named_values() {
    let color_of = |html: &str| {
        let blocks = blocks_of(html, false);
        let Block::Rich { pieces, .. } = &blocks[0] else {
            panic!("expected rich block");
        };
        pieces[0].color
    };
    assert_eq!(
        color_of(r#"<span style="color: #abc">x</span>"#),
        Some(0xaabbcc)
    );
    assert_eq!(
        color_of(r#"<span style="color: rgb(12, 34, 56)">x</span>"#),
        Some(0x0c2238)
    );
    assert_eq!(
        color_of(r#"<span style="color: Purple">x</span>"#),
        Some(0x800080)
    );
    // 不认识的值保持默认色。
    assert_eq!(
        color_of(r#"<span style="color: currentColor">x</span>"#),
        None
    );
    assert_eq!(
        color_of(r#"<span style="color: hsl(0, 1, 1)">x</span>"#),
        None
    );
    // 嵌套 span：内层颜色覆盖外层。
    let nested = blocks_of(
        r#"<span style="color:red">外<span style="color:blue">内</span></span>"#,
        false,
    );
    let Block::Rich { pieces, .. } = &nested[0] else {
        panic!("expected rich block");
    };
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].color, Some(0xff0000));
    assert_eq!(pieces[1].color, Some(0x0000ff));
}

#[test]
fn u_and_ins_tags_become_piece_underline() {
    // Q-241·T4：`<u>`/`<ins>` 产出下划线样式片，混排文本保持无下划线。
    let blocks = blocks_of(r#"<u>下划线</u> 普通 <ins>插入</ins>"#, false);
    let Block::Rich { pieces, .. } = &blocks[0] else {
        panic!("expected rich block");
    };
    assert_eq!(pieces.len(), 3);
    assert_eq!(pieces[0].text, "下划线");
    assert!(pieces[0].underline, "<u> content is underlined");
    assert_eq!(pieces[1].text, " 普通 ");
    assert!(!pieces[1].underline);
    assert_eq!(pieces[2].text, "插入");
    assert!(pieces[2].underline, "<ins> content is underlined");
}

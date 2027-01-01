//! Phase-12 M3 媒体/图片统一策略测试（02 §4/§5）：
//! 分类轴归一、等价写法几何一致性、唯一段落图片流、统一占位/无障碍名、
//! 表格单元图片与 `Scene.media_requests` 输出（仅经端口，零 app/cpui）。

use std::path::PathBuf;

use aimio_markdown::document::{import, meta::doc_meta};
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::RasterCodec;
use aimio_markdown::scene::{A11yRole, Color, Rect};
use aimio_markdown::semantic::image::*;
use aimio_markdown::semantic::{
    BlockFamily, ImageNode, ImagePresentation, LayoutFamily, normalize, normalize_layout,
};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LaidDoc, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle,
    SourceDisplay, UiState, image,
};

mod common;

// 固定宽度测量（ASCII 0.6em、非 ASCII 1.2em）与 key 回显本地化桩来自共享模块；
// 本文件用真实核心图片管线 + 临时目录夹具 + 固定尺寸位图解码桩（记录口径改由
// 布局几何与像素尺寸断言）。
use common::{KeyLocalizer, MockTextWide as MockText};

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

/// 确定性位图解码桩：字节含 `bad` 失败，含 `dark` 给 100×200，含 `light` 给 400×100，
/// 其余 200×100；本地图片夹具目录下按 URL 文件名写入带 PNG 魔数的假文件。
struct MockMedia {
    dir: PathBuf,
}

impl MockMedia {
    fn new() -> Self {
        Self { dir: media_dir() }
    }
}

fn media_dir() -> PathBuf {
    use std::sync::OnceLock;
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("aimio-m3-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create media dir");
        let mut names = vec![
            "ok.png",
            "ok2.png",
            "ok-a.png",
            "ok-c.png",
            "ok-x.png",
            "ok-y.png",
            "light.png",
            "dark.png",
        ];
        names.push("bad.png");
        for name in names {
            let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
            bytes.extend_from_slice(format!("marker {name}").as_bytes());
            std::fs::write(dir.join(name), bytes).expect("write fixture image");
        }
        dir
    })
    .clone()
}

impl RasterCodec for MockMedia {
    fn decode(&self, bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|part| part == needle);
        if contains(b"bad") {
            return Err("bad image".to_owned());
        }
        let (width, height) = if contains(b"dark") {
            (100, 200)
        } else if contains(b"light") {
            (400, 100)
        } else {
            (200, 100)
        };
        RasterImage::from_rgba(width, height, vec![255u8; (width * height * 4) as usize])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

fn style(dark: bool) -> RenderStyle {
    RenderStyle::new(dark, 16, 1.625, Color::hex(0x1f2329))
}

fn env<'a>(
    style: &'a RenderStyle,
    media: &'a MockMedia,
    width: f32,
    scale_factor: f32,
) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec: media,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions::default(),
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: Some(media.dir.as_path()),
        scale_factor,
    }
}

fn layout(markdown: &str, dark: bool, width: f32, media: &MockMedia) -> LaidDoc {
    let doc = import(markdown).expect("import");
    let style = style(dark);
    LayoutCache::default().layout(
        &doc,
        &env(&style, media, width, 1.0),
        None,
        &UiState::default(),
    )
}

fn images(laid: &LaidDoc) -> Vec<(Rect, String)> {
    laid.blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .filter_map(|item| match item {
            Item::Image { rect, alt, .. } => Some((*rect, alt.clone())),
            _ => None,
        })
        .collect()
}

fn visible_images(markdown: &str) -> Vec<ImageNode> {
    let doc = import(markdown).expect("import");
    let meta = doc_meta(&doc);
    normalize(&doc, &meta)
        .blocks
        .into_iter()
        .flat_map(|block| {
            let mut out = Vec::new();
            if let BlockFamily::ImageBlock(image) = block.family {
                out.push(image);
            }
            for node in block.inlines {
                if let aimio_markdown::semantic::InlineNode::Image(image) = node {
                    out.push(image);
                }
            }
            out
        })
        .collect()
}

#[test]
fn image_semantics_cover_origin_format_sizing_and_picture_dark() {
    let doc = import(
        "![rel](pics/a.png)\n\n![abs](C:\\pics\\b.png)\n\n![data](data:image/png;base64,AAAA)\n\n![svg](https://example.com/a.svg)\n\n![gif](anim.gif)\n\n<a href=\"https://go.example\"><img src=\"https://example.com/x.png\" alt=\"x\"></a>",
    )
    .expect("import");
    let meta = doc_meta(&doc);
    let semantic = normalize(&doc, &meta);
    let images: Vec<&ImageNode> = semantic
        .blocks
        .iter()
        .filter_map(|block| match &block.family {
            BlockFamily::ImageBlock(image) => Some(image),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 6);
    assert_eq!(images[0].origin, ImageOrigin::LocalRelative);
    assert_eq!(images[0].format, ImageFormat::Bitmap);
    assert_eq!(images[1].origin, ImageOrigin::LocalAbsolute);
    assert_eq!(images[2].origin, ImageOrigin::DataUrl);
    assert_eq!(images[2].format, ImageFormat::Bitmap);
    assert_eq!(images[3].origin, ImageOrigin::Remote);
    assert_eq!(images[3].format, ImageFormat::Svg);
    assert_eq!(images[4].format, ImageFormat::Gif);
    assert_eq!(images[5].origin, ImageOrigin::Remote);
    assert!(matches!(
        &images[5].link,
        Some(aimio_markdown::semantic::LinkTarget::Url { url, .. }) if url == "https://go.example"
    ));
    assert!(
        images
            .iter()
            .all(|image| image.state == MediaState::Pending)
    );

    let sized = visible_images(
        "<img src=\"pic.png\" alt=\"p\" width=\"50%\">\n\n<img src=\"pic.png\" alt=\"s\" style=\"width: 120px\">",
    );
    assert_eq!(sized[0].sizing, ImageSizing::Percent(0.5));
    assert_eq!(sized[1].sizing, ImageSizing::Px(120.0));

    let picture = import(
        "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"dark.png\">\n<img src=\"light.png\" alt=\"P\">\n</picture>\n",
    )
    .expect("import");
    let meta = doc_meta(&picture);
    let source_of = |dark: bool| -> String {
        let groups = normalize_layout(&picture, &meta, dark);
        match &groups[0].blocks[0].family {
            LayoutFamily::ImageBlock(image) => image.source.clone(),
            other => panic!("expected image block: {other:?}"),
        }
    };
    assert_eq!(source_of(false), "light.png");
    assert_eq!(source_of(true), "dark.png");
}

#[test]
fn markdown_and_html_image_spellings_share_layout_geometry() {
    let media = MockMedia::new();
    let block_md = layout(&format!("![alt]({DATA_PNG})\n"), false, 400.0, &media);
    let block_html = layout(
        &format!("<img src=\"{DATA_PNG}\" alt=\"alt\">\n"),
        false,
        400.0,
        &media,
    );
    let md_images = images(&block_md);
    let html_images = images(&block_html);
    assert_eq!(md_images.len(), 1);
    assert_eq!(html_images.len(), 1);
    assert_eq!(md_images[0].0, html_images[0].0);
    // 语义等价：块图尺寸/位置一致；Markdown 独立块图保留 alt 题注，HTML `<img>` 无题注（旧路径口径）。

    let media = MockMedia::new();
    let inline_md = layout(&format!("前 ![a]({DATA_PNG}) 后\n"), false, 400.0, &media);
    let inline_html = layout(
        &format!("前 <img src=\"{DATA_PNG}\" alt=\"a\"> 后\n"),
        false,
        400.0,
        &media,
    );
    let linked = layout(
        &format!("前 [![a]({DATA_PNG})](https://example.com/go) 后\n"),
        false,
        400.0,
        &media,
    );
    for other in [&inline_html, &linked] {
        assert_eq!(images(&inline_md), images(other));
        assert!((inline_md.blocks[0].height - other.blocks[0].height).abs() < 0.01);
        assert!((inline_md.blocks[0].height - 0.0).abs() > 0.0);
    }

    let picture_md = "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"dark.png\">\n<img src=\"light.png\" alt=\"P\">\n</picture>\n";
    let light = layout(picture_md, false, 400.0, &media);
    let dark = layout(picture_md, true, 400.0, &media);
    assert_eq!(images(&light)[0].0.width, 400.0);
    assert_eq!(images(&light)[0].0.height, 100.0);
    assert_eq!(images(&dark)[0].0.width, 100.0);
    assert_eq!(images(&dark)[0].0.height, 200.0);
}

#[test]
fn obsidian_image_embed_px_width_controls_layout_geometry() {
    let media = MockMedia::new();
    let embedded = layout("![[ok.png|120]]\n", false, 800.0, &media);
    let natural = layout("![[ok.png]]\n", false, 800.0, &media);
    let embedded_images = images(&embedded);
    let natural_images = images(&natural);
    assert_eq!(embedded_images.len(), 1);
    assert!((embedded_images[0].0.width - 120.0).abs() < 0.01);
    assert!((embedded_images[0].0.height - 60.0).abs() < 0.01);
    assert_eq!(natural_images[0].0.width, 200.0);
    assert_eq!(natural_images[0].0.height, 100.0);
}

#[test]
fn paragraph_mixed_images_share_single_wrapping_flow() {
    let media = MockMedia::new();
    let markdown = "前 ![a](ok-a.png) ![b](missing-b.png) ![c](ok-c.png) 后\n\n![x](ok-x.png) ![y](ok-y.png)\n";
    let wide = layout(markdown, false, 700.0, &media);
    let wide_images = images(&wide);
    assert_eq!(wide_images.len(), 4);
    // 第一段 a/c 两图与中间缺图占位同处一行（同 y），非图可见文字段与图片段分成独立两段。
    assert_eq!(wide_images[0].0.y, wide_images[1].0.y);
    assert!(wide_images[0].0.x < wide_images[1].0.x);
    // 第二段 2 图同一行；无显式 align 时跟随文档默认左对齐（不硬编码居中）。
    assert_ne!(wide_images[0].0.y, wide_images[2].0.y);
    assert_eq!(wide_images[2].0.y, wide_images[3].0.y);
    assert!(
        wide_images[2].0.x.abs() < 1.0,
        "paragraph image flow follows document default alignment: x={}",
        wide_images[2].0.x
    );

    // 缺图仍占同一流中的一个原子槽位（紧凑占位文字 + A11yImage），不产生空行。
    let placeholder_text = wide
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .any(|item| matches!(item, Item::Text { text, .. } if text == "b"));
    assert!(placeholder_text, "missing badge keeps compact label slot");
    let placeholder_a11y = wide.blocks.iter().any(|block| {
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::A11yImage { label, .. } if label == "b"))
    });
    assert!(placeholder_a11y);

    // 窄列宽：连续图片按行宽折行（不同行 y 不同）。
    let narrow = layout(markdown, false, 260.0, &media);
    let narrow_images = images(&narrow);
    assert_eq!(narrow_images.len(), 4);
    assert_ne!(narrow_images[0].0.y, narrow_images[1].0.y);
    assert_ne!(narrow_images[2].0.y, narrow_images[3].0.y);
}

#[test]
fn block_placeholder_and_empty_alt_a11y_names_are_unified() {
    let media = MockMedia::new();
    let laid = layout(
        "![](missing.png)\n\n![](bad.png)\n\n![有题注](ok.png)\n\n前 ![ok](ok.png) ![](ok2.png) 后\n",
        false,
        420.0,
        &media,
    );
    let items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    // 块级占位卡片：文案 `{alt 或 图片}({url})` + 失败原因；空 alt 回退源 URL 作无障碍名。
    assert!(
        items.iter().any(|item| {
            matches!(item, Item::A11yImage { label, .. } if label == "missing.png")
        })
    );
    assert!(
        items.iter().any(|item| {
            matches!(item, Item::Text { text, .. } if text.contains("missing.png"))
        })
    );
    assert!(items.iter().any(|item| {
        matches!(item, Item::Text { text, .. } if text.contains("bad.png") || text.contains("图片"))
    }));
    assert!(items.iter().any(|item| {
        matches!(item, Item::Text { text, .. } if text.contains("preview-image-load-failed"))
    }));
    // 行内空 alt 加载成功：无障碍名回退源 URL 而非空串。
    assert!(images(&laid).iter().any(|(_, alt)| alt == "ok2.png"));
    assert!(images(&laid).iter().any(|(_, alt)| alt == "有题注"));
    // 兜底：alt 与源均空时回退固定名 `image`。
    let empty = ImageNode::pending(
        "",
        "",
        None,
        ImagePresentation::Block,
        ImageSizing::Natural,
        None,
    );
    assert_eq!(image::image_a11y_name(&empty), "image");

    let total = laid.total_height.max(1.0);
    let scene =
        aimio_markdown::scene::build(&laid, (0.0, total), &UiState::default(), &KeyLocalizer);
    let names: Vec<String> = scene
        .a11y
        .iter()
        .filter(|node| node.role == A11yRole::Image)
        .map(|node| node.name.clone())
        .collect();
    assert!(names.iter().any(|name| name == "missing.png"));
    assert!(names.iter().any(|name| name == "bad.png"));
    assert!(names.iter().any(|name| name == "ok2.png"));
    assert!(names.iter().all(|name| !name.is_empty()));
}

#[test]
fn table_cell_images_use_declared_sizing_and_unified_table() {
    let media = MockMedia::new();
    let html = layout(
        "<table><tr><th>图</th><th>说明</th></tr><tr><td><img src=\"ok.png\" width=\"120\" alt=\"cell\"></td><td>文字</td></tr></table>\n",
        false,
        520.0,
        &media,
    );
    let html_images = images(&html);
    assert_eq!(html_images.len(), 1);
    assert_eq!(html_images[0].1, "cell");
    assert!((html_images[0].0.width - 120.0).abs() < 0.5);
    assert!((html_images[0].0.height - 60.0).abs() < 0.5);
    // 表格单元按显示宽解码（200×100 × 120/200 → 120×60 像素）。
    let cell_pixels = html
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .find_map(|item| match item {
            Item::Image {
                content: aimio_markdown::media::image::ImageContent::Bitmap(raster),
                ..
            } => Some(raster.pixel_size()),
            _ => None,
        })
        .expect("cell bitmap");
    assert_eq!(cell_pixels, (120, 60));

    let media = MockMedia::new();
    let gfm = layout(
        "| 图 | 说明 |\n| --- | --- |\n| ![cell](ok.png) | 文字 |\n",
        false,
        520.0,
        &media,
    );
    let gfm_images = images(&gfm);
    assert_eq!(gfm_images.len(), 1);
    assert_eq!(gfm_images[0].1, "cell");
    assert!(gfm_images[0].0.width > 1.0 && gfm_images[0].0.height > 1.0);
}

#[test]
fn pending_media_requests_surface_in_scene_with_max_target_width() {
    let media = MockMedia::new();
    let markdown = "![远端](https://example.com/remote.png)\n\n<table><tr><td><img src=\"https://example.com/remote.png\" width=\"120\"></td><td>文</td></tr></table>\n";
    let doc = import(markdown).expect("import");
    let style = style(false);
    let laid = LayoutCache::default().layout(
        &doc,
        &env(&style, &media, 600.0, 1.0),
        None,
        &UiState::default(),
    );
    let scene = aimio_markdown::scene::build(
        &laid,
        (0.0, laid.total_height.max(1.0)),
        &UiState::default(),
        &KeyLocalizer,
    );
    let remote: Vec<_> = scene
        .media_requests
        .iter()
        .filter(|request| request.source == "https://example.com/remote.png")
        .collect();
    assert_eq!(remote.len(), 1, "同一源合并为一条媒体需求");
    assert_eq!(remote[0].origin, ImageOrigin::Remote);
    assert_eq!(remote[0].format, ImageFormat::Bitmap);
    assert_eq!(remote[0].target_px_width, Some(600.0));

    // 缩放因子影响期望像素宽（加载请求与场景需求同口径）。
    let media = MockMedia::new();
    let scaled = import("![高清](https://example.com/remote2.png)\n").expect("import");
    let laid = LayoutCache::default().layout(
        &scaled,
        &env(&style, &media, 400.0, 2.0),
        None,
        &UiState::default(),
    );
    let scene = aimio_markdown::scene::build(
        &laid,
        (0.0, laid.total_height.max(1.0)),
        &UiState::default(),
        &KeyLocalizer,
    );
    assert!(scene.media_requests.iter().any(|request| {
        request.source == "https://example.com/remote2.png"
            && request.target_px_width == Some(800.0)
    }));
}

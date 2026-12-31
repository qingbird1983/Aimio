//! Phase-18 无头管线集成测试（零 cpui/aimio-app）：`import`/`document`/`semantic` 投影 →
//! `typeset`（核心公式/Mermaid/图片引擎 + 缓存）→ `scene` → `query`。
//!
//! 覆盖：公式（块/行内）、Mermaid 各图、本地图/SVG/GIF、data URL、远程桩、脚注、表格、
//! 编辑态源块（源码 + 预览同显）以及光标/选区/大纲/命中查询。

use std::path::PathBuf;
use std::rc::Rc;

use aimio_markdown::document::meta::doc_meta;
use aimio_markdown::document::{DocPos, PlacePath, import};
use aimio_markdown::media::image::{ImageContent, RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec, TextEngine};
use aimio_markdown::query;
use aimio_markdown::scene::{Color, DrawOp, Point, SceneAsset};
use aimio_markdown::semantic::normalize;
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";
const DATA_GIF: &str =
    "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
const DATA_SVG: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyMCIgaGVpZ2h0PSIxMCI+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjUiIGZpbGw9InJlZCIvPjwvc3ZnPg==";
const REMOTE: &str = "https://example.com/pic.png";

struct PipelineText;

impl TextEngine for PipelineText {
    fn measure(&self, text: &str, font: &aimio_markdown::scene::FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(
        &self,
        font: &aimio_markdown::scene::FontSpec,
    ) -> aimio_markdown::scene::FontMetrics {
        aimio_markdown::scene::FontMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: 0.0,
            x_height: font.size * 0.5,
            cap_height: font.size * 0.7,
            cell: font.size * 0.6,
        }
    }
}

/// 固定 40×20 位图字节解码桩（仅用于无头测试，不依赖任何 UI/系统解码器）。
struct PipelineCodec;

impl RasterCodec for PipelineCodec {
    fn decode(&self, _bytes: &[u8], format: RasterFormat) -> Result<RasterImage, String> {
        assert!(matches!(format, RasterFormat::Png));
        RasterImage::from_rgba(40, 20, vec![255u8; 40 * 20 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct PipelineLocalizer;

impl Localizer for PipelineLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }

    fn text_with(&self, key: &str, arg: &str) -> String {
        format!("[{key}:{arg}]")
    }
}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aimio-headless-pipeline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(b"local fixture");
    std::fs::write(dir.join("local.png"), bytes).expect("write local fixture");
    dir
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

#[test]
fn headless_pipeline_covers_media_blocks_scene_and_query() {
    let dir = temp_dir();
    let markdown = format!(
        "# Title\n\n\
         段落含行内公式 $x^2$、[链接](https://example.com) 与脚注[^a]。\n\n\
         [^a]: 脚注正文\n\n\
         | A | B |\n| --- | --- |\n| 1 | 2 |\n\n\
         ![png]({DATA_PNG})\n\n\
         ![svg]({DATA_SVG})\n\n\
         ![gif]({DATA_GIF})\n\n\
         ![local](local.png)\n\n\
         ![remote]({REMOTE})\n\n\
         $$\nE = mc^2\n$$\n\n\
         ```mermaid\ngraph TD\nA-->B\n```\n\n\
         ```mermaid\nsequenceDiagram\nAlice->>Bob: Hi\n```\n\n\
         ```mermaid\nclassDiagram\nclass Animal\n```\n\n\
         ```mermaid\nstateDiagram-v2\n[*] --> Idle\n```\n\n\
         ```mermaid\nerDiagram\nA ||--o{{ B : has\n```\n\n\
         ```mermaid\npie title T\n\"A\" : 1\n```\n"
    );
    let doc = import(&markdown).expect("import");
    // semantic 投影：确认 normalize 与核心媒体分类可独立运行（零 UI）。
    let projected = normalize(&doc, &doc_meta(&doc));
    assert!(!projected.blocks.is_empty());

    let style = style();
    let text = PipelineText;
    let codec = PipelineCodec;
    let localizer = PipelineLocalizer;
    let mut cache = LayoutCache::default();
    let ui = UiState::default();
    let options = DisplayOptions::default();
    let env = LayoutEnv {
        style: &style,
        text: &text,
        codec: &codec,
        localizer: &localizer,
        width: 720.0,
        options,
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: Some(dir.as_path()),
        scale_factor: 1.0,
    };
    let laid = cache.layout(&doc, &env, None, &ui);
    let items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    assert!(items.iter().any(|item| matches!(item, Item::Math { .. })));
    assert!(
        items
            .iter()
            .filter(|item| matches!(item, Item::Mermaid { .. }))
            .count()
            >= 6,
        "all Mermaid diagram kinds lay out"
    );
    assert!(
        items
            .iter()
            .filter(|item| matches!(item, Item::Image { .. }))
            .count()
            >= 4,
        "png/svg/gif/local images load"
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("脚注正文")),
        "footnote definition laid out"
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.media_requests.iter().any(|req| req.source == REMOTE)),
        "remote image demand recorded"
    );
    assert!(
        items
            .iter()
            .filter(|item| matches!(item, Item::Text { .. }))
            .count()
            > 10,
        "table/text items laid out"
    );

    let scene =
        aimio_markdown::scene::build(&laid, (0.0, laid.total_height.max(1.0)), &ui, &localizer);
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Math(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Diagram(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Image(_))));
    let has_svg_asset = scene
        .assets
        .iter()
        .any(|asset| matches!(asset, SceneAsset::Raster(raster) if raster.size() == (20.0, 10.0)));
    assert!(
        has_svg_asset,
        "SVG decoded into a raster scene asset (logical 20x10)"
    );
    assert!(scene.media_requests.iter().any(|req| req.source == REMOTE));

    // 远程桩：注入解码结果后重排，远程图片由占位变为真实资产。
    let remote_content = ImageContent::Bitmap(
        RasterImage::from_rgba(32, 16, vec![200u8; 32 * 16 * 4]).expect("remote raster"),
    );
    assert!(cache.set_remote_image(REMOTE.to_owned(), Rc::new(remote_content)));
    let laid = cache.layout(&doc, &env, None, &ui);
    let scene =
        aimio_markdown::scene::build(&laid, (0.0, laid.total_height.max(1.0)), &ui, &localizer);
    assert!(
        laid.blocks
            .iter()
            .flat_map(|block| block.items.iter())
            .filter(|item| matches!(item, Item::Image { .. }))
            .count()
            >= 5,
        "injected remote image renders"
    );

    // query：光标/选区矩形/大纲/命中区（全程核心无头）。
    let first_id = doc.blocks[0].id;
    let caret = DocPos {
        block: first_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret_rect(&laid, &text, &caret).is_some());
    let last = doc.blocks.last().expect("last block");
    let rects = query::text_selection_rects(
        &laid,
        &text,
        (first_id, 0),
        (last.id, last.text.text.len()),
        None,
    );
    assert!(!rects.is_empty());
    assert!(!query::outline_tops(&laid, &doc).is_empty());
    let link_hit = scene
        .hits
        .iter()
        .find(|hit| matches!(hit.payload, aimio_markdown::scene::HitPayload::Link { .. }))
        .expect("link hit");
    let point = Point::new(
        link_hit.rect.x + link_hit.rect.width * 0.5,
        link_hit.rect.y + link_hit.rect.height * 0.5,
    );
    assert!(query::hit_region_at(&scene, point).is_some());
}

#[test]
fn headless_pipeline_editing_shows_source_and_preview() {
    let markdown = "$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let text = PipelineText;
    let codec = PipelineCodec;
    let localizer = PipelineLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        codec: &codec,
        localizer: &localizer,
        width: 480.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    // Phase-22：编辑态默认折叠源码，只显示渲染结果。
    let folded = LayoutCache::default().layout(&doc, &env, None, &UiState::default());
    let items: Vec<&Item> = folded
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    // Mermaid 归代码家族卡片：有卡片外框（源码卡仍默认折叠，无源码文本）。
    assert!(items.iter().any(|item| matches!(item, Item::Border { .. })));
    assert!(items.iter().any(|item| matches!(item, Item::Math { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(folded.blocks.iter().all(|block| block.text.is_empty()));

    // 共享显示状态展开 Mermaid 源码：统一块级源码卡显示整块源码；未展开的公式无源码文本。
    let mermaid = doc.blocks.iter().find(|block| {
        matches!(
            &block.kind,
            aimio_markdown::document::BlockKind::CodeBlock { lang: Some(lang) }
                if lang.eq_ignore_ascii_case("mermaid")
        )
    });
    let open_display = SourceDisplay {
        expanded: mermaid.map(|block| block.id),
        ..Default::default()
    };
    let open_env = LayoutEnv {
        display: &open_display,
        ..env
    };
    let laid = LayoutCache::default().layout(&doc, &open_env, None, &UiState::default());
    let items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    assert!(items.iter().any(|item| matches!(item, Item::Border { .. })));
    assert!(items.iter().any(|item| matches!(item, Item::Math { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(
        !laid
            .blocks
            .iter()
            .any(|block| block.text.contains("E = mc^2")),
        "math block edits in popup, no source card text"
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("graph TD"))
    );
    let math_id = doc.blocks[0].id;
    let math_display = SourceDisplay {
        expanded: Some(math_id),
        ..Default::default()
    };
    let math_env = LayoutEnv {
        display: &math_display,
        ..env
    };
    let math_open = LayoutCache::default().layout(&doc, &math_env, None, &UiState::default());
    let math_block = math_open
        .blocks
        .iter()
        .find(|block| block.id == math_id)
        .expect("math block");
    assert!(
        math_block.text.contains("E = mc^2"),
        "unified source card shows math block source"
    );
    assert!(math_block.source_card.is_some());
}

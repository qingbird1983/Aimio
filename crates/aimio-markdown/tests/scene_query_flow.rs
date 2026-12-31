//! Phase-12 M2c 核心 L4 独立测试：`typeset → scene → query` 全链路仅经端口
//! （`TextEngine`/`MediaProvider`/`Localizer`），验证 `DrawOp`/`HitRegion`/`A11yNode`、
//! 媒体资产表与命中/选区/词叶/锚点/交互块查询，不依赖 app/cpui。

use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath, import};
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::query;
use aimio_markdown::scene::{A11yRole, Color, DrawOp, HitPayload, Point, Scene, SceneAsset};
use aimio_markdown::typeset::{
    DisplayOptions, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay, UiState,
};

mod common;

// 固定宽度测量（ASCII 0.6em、非 ASCII 1.2em）来自共享桩；本文件用固定尺寸位图解码桩
// 与扩展 Localizer。
use common::MockTextWide as MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

/// 固定 200×100 位图解码桩。
struct SizedCodec;

impl RasterCodec for SizedCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 100, vec![255u8; 200 * 100 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

/// 固定 200×4000 高图解码桩（高图流块 rect 级剔除）。
struct TallCodec;

impl RasterCodec for TallCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 4000, vec![255u8; 200 * 4000 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }

    fn text_with(&self, key: &str, arg: &str) -> String {
        format!("[{key}:{arg}]")
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn env<'a>(style: &'a RenderStyle, codec: &'a dyn RasterCodec, width: f32) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions::default(),
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    }
}

const SCENE_MARKDOWN: &str = "# Title\n\nParagraph with [link](https://example.com) and $a^2$.\n\n- [x] done task\n\n```rust\nfn main() {}\n```\n\n> [!NOTE]\n> note body\n\n```mermaid\ngraph TD\nA-->B\n```\n\n![alt text](pic.png)\n\n| a | b | c | d | e | f |\n| - | - | - | - | - | - |\n| 1 | 2 | 3 | 4 | 5 | 6 |\n";

#[test]
fn scene_exposes_draw_ops_hits_a11y_and_media_assets() {
    let markdown = SCENE_MARKDOWN.replace("pic.png", DATA_PNG);
    let doc = import(&markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let code_id = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .expect("code block id")
        .id;
    let ui = UiState {
        block_hover: Some(code_id),
        ..Default::default()
    };
    let laid = LayoutCache::default().layout(&doc, &env(&style, &codec, 520.0), None, &ui);
    let scene = aimio_markdown::scene::build(&laid, (0.0, 10_000.0), &ui, &KeyLocalizer);

    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Text(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Rect(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Icon(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Vector(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Math(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Diagram(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Image(_))));

    // 类型化媒体资产：DrawOp 只带 AssetId，Scene.assets 表按枚举区分数学/图表/图片。
    let mut has_image = false;
    let mut has_math = false;
    let mut has_diagram = false;
    for op in &scene.ops {
        match op {
            DrawOp::Image(op) => {
                assert!(matches!(scene.asset(op.asset), Some(SceneAsset::Raster(_))));
                has_image = true;
            }
            DrawOp::Math(op) => {
                assert!(matches!(scene.asset(op.asset), Some(SceneAsset::Vector(_))));
                has_math = true;
            }
            DrawOp::Diagram(op) => {
                assert!(matches!(scene.asset(op.asset), Some(SceneAsset::Vector(_))));
                has_diagram = true;
            }
            _ => {}
        }
    }
    assert!(has_image && has_math && has_diagram);
    assert!(!scene.assets.is_empty());

    // 命中区：链接 / 任务 / 代码胶囊 / 图片 / 横向滚动区。
    assert!(scene.hits.iter().any(|hit| matches!(
        hit.payload,
        HitPayload::Link { ref url, .. } if url == "https://example.com"
    )));
    assert!(scene.hits.iter().any(|hit| matches!(
        hit.payload,
        HitPayload::Task { ref start, .. } if start.is_some()
    )));
    assert!(scene.hits.iter().any(|hit| matches!(
        hit.payload,
        HitPayload::Action {
            kind: aimio_markdown::scene::ActionKind::CodeCopy,
            ..
        }
    )));
    assert!(
        scene
            .hits
            .iter()
            .any(|hit| matches!(hit.payload, HitPayload::ImageLightbox { .. }))
    );
    assert!(
        scene
            .hits
            .iter()
            .any(|hit| matches!(hit.payload, HitPayload::ScrollRegion { .. }))
    );

    // 无障碍节点：叶 Label、公式/图表/图片 Image、交互项 Link/Checkbox/Button。
    assert!(scene.a11y.iter().any(|node| node.role == A11yRole::Label));
    assert!(scene.a11y.iter().any(|node| node.role == A11yRole::Image));
    let link_node = scene
        .a11y
        .iter()
        .find(|node| node.role == A11yRole::Link)
        .expect("link a11y");
    assert_eq!(link_node.name, "link");
    let task_node = scene
        .a11y
        .iter()
        .find(|node| node.role == A11yRole::Checkbox)
        .expect("task a11y");
    assert_eq!(task_node.name, "[preview-task-toggle:done task]");
    let action_node = scene
        .a11y
        .iter()
        .find(|node| node.role == A11yRole::Button)
        .expect("action a11y");
    assert!(!action_node.name.is_empty());
    assert!(action_node.name.starts_with("[preview-"));

    // 交互命中通过 a11y 索引关联对应无障碍节点。
    let link_hit = scene
        .hits
        .iter()
        .find(|hit| matches!(hit.payload, HitPayload::Link { .. }))
        .expect("link hit");
    let link_a11y = scene.a11y[link_hit.a11y.expect("link a11y index")].clone();
    assert_eq!(link_a11y.role, A11yRole::Link);
    assert_eq!(link_a11y.rect, link_hit.rect);
    let point = Point::new(
        link_hit.rect.x + link_hit.rect.width * 0.5,
        link_hit.rect.y + link_hit.rect.height * 0.5,
    );
    let hit = query::hit_region_at(&scene, point).expect("hit_region_at");
    assert!(query::hit_is_control(hit));
    assert!(query::block_at(&laid, point).is_some());

    // 同一场景再构建稳定（资产与节点顺序确定）。
    let again = aimio_markdown::scene::build(&laid, (0.0, 10_000.0), &ui, &KeyLocalizer);
    assert_eq!(scene.ops, again.ops);
    assert_eq!(scene.hits, again.hits);
    assert_eq!(scene.a11y, again.a11y);
    let _: Scene = again;
}

#[test]
fn query_maps_caret_selection_model_word_and_leaf_ranges() {
    let mut doc = import("Hello **world**\n\nAlpha line one\nAlpha line two\n\n- [x] done task\n")
        .expect("import");
    doc.blocks[1].text =
        aimio_markdown::document::RichText::plain("Alpha line one\nAlpha line two");
    let style = style();
    let codec = SizedCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 360.0), None, &UiState::default());
    let title = doc.blocks[0].id;
    let start = query::caret_rect(
        &laid,
        &MockText,
        &DocPos {
            block: title,
            path: PlacePath::Text,
            offset: 0,
        },
    )
    .expect("caret start");
    let mid = query::caret_rect(
        &laid,
        &MockText,
        &DocPos {
            block: title,
            path: PlacePath::Text,
            offset: 6,
        },
    )
    .expect("caret mid");
    assert!(mid.x > start.x);
    let hit = query::hit_test(
        &laid,
        &MockText,
        Point::new(mid.x + 1.0, mid.y + mid.height * 0.5),
    )
    .expect("hit");
    assert_eq!(hit.block, 0);
    let model = hit.model.expect("model");
    assert_eq!(model.block, title);
    assert_eq!(model.offset, 6);

    let selection = DocSelection::new(
        DocPos {
            block: title,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: title,
            path: PlacePath::Text,
            offset: 6,
        },
    );
    let rects = query::selection_rects(&laid, &MockText, &selection);
    assert!(!rects.is_empty());
    let text_rects = query::text_selection_rects(&laid, &MockText, (title, 0), (title, 6), None);
    assert_eq!(text_rects, rects);
    let copied = query::selection_text(&laid, &doc, (title, 0), (title, 6));
    assert_eq!(copied, "Hello ");
    assert_eq!(query::block_text(&laid, 0), Some("Hello world"));

    assert_eq!(query::word_range("hello_world x", 3), 0..11);
    assert_eq!(query::word_range("a  b", 1), 0..1);
    let block_id = doc.blocks[0].id;
    let leaf = &laid.blocks[0].leaves[0];
    let at = leaf.range.start;
    let (_, word_start, word_end) =
        query::word_range_hit(&laid, (block_id, at)).expect("word range hit");
    assert!(word_start <= at && at <= word_end);
    let (_, leaf_start, leaf_end) =
        query::leaf_range_hit(&laid, (block_id, at)).expect("leaf range hit");
    assert_eq!((leaf_start, leaf_end), (leaf.range.start, leaf.range.end));
}

#[test]
fn query_outline_jump_and_interactive_block() {
    let markdown =
        "# H1\n\nPlain paragraph text\n\n## H2\n\n```rust\nfn main() {}\n```\n\nTail paragraph\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let rich = doc;
    let mut cache = LayoutCache::default();
    let laid = cache.layout(
        &rich,
        &env(&style, &codec, 480.0),
        None,
        &UiState::default(),
    );

    let tops = query::outline_tops(&laid, &rich);
    assert_eq!(tops.len(), 2, "two headings: {tops:?}");
    let h2_source = rich
        .blocks
        .iter()
        .position(|block| matches!(block.kind, BlockKind::Heading { level: 2 }))
        .expect("h2");
    let h2 = tops
        .iter()
        .find(|(source, _)| *source == h2_source)
        .copied()
        .expect("h2 outline top");
    let geo = query::jump_geometry(&laid, h2_source).expect("jump geometry");
    assert_eq!(geo.top, h2.1);
    assert!(geo.rendered);

    // 窗口化排版：远离视口的目标为估算占位（rendered=false），但仍给出顶部位置。
    let far_markdown = {
        let mut text = String::new();
        for index in 0..80 {
            text.push_str(&format!("Paragraph {index} with enough words to wrap.\n\n"));
        }
        text.push_str("```rust\nfn tail() {}\n```\n");
        text
    };
    let far = import(&far_markdown).expect("import far");
    let target = far
        .blocks
        .iter()
        .position(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .expect("tail code block");
    let far_laid = cache.layout(
        &far,
        &env(&style, &codec, 320.0),
        Some((0.0, 200.0)),
        &UiState::default(),
    );
    let far_geo = query::jump_geometry(&far_laid, target).expect("far jump geometry");
    assert!(!far_geo.rendered);
    assert!(far_geo.top > 0.0);

    // 交互块悬停：仅代码/表格块返回。
    let code_index = laid
        .sources
        .iter()
        .position(|&source| matches!(rich.blocks[source].kind, BlockKind::CodeBlock { .. }))
        .expect("code block");
    let code_top = laid.tops[code_index];
    let code_id = laid.blocks[code_index].id;
    let point = Point::new(20.0, code_top + laid.blocks[code_index].height * 0.5);
    assert_eq!(
        query::interactive_block_at(&laid, &rich, point, 480.0),
        Some(code_id)
    );
    assert_eq!(
        query::interactive_block_at(&laid, &rich, Point::new(-1.0, code_top), 480.0),
        None
    );
    assert_eq!(
        query::interactive_block_at(&laid, &rich, Point::new(20.0, 2.0), 480.0),
        None
    );
}

/// 审计 27·4：全选/跨屏选区矩形按视口过滤下推——视口外行不再逐行测量，
/// 只保留视口内行（含行盒与视口相交的容差边界）。
#[test]
fn text_selection_rects_skip_out_of_viewport_measurement() {
    let mut markdown = String::new();
    for index in 0..60 {
        markdown.push_str(&format!("Paragraph {index} selectable text.\n\n"));
    }
    let doc = import(&markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let first = doc.blocks[0].id;
    let last = doc.blocks[59].id;
    let last_len = laid.blocks[59].text.len();
    let all = query::text_selection_rects(&laid, &MockText, (first, 0), (last, last_len), None);
    let windowed = query::text_selection_rects(
        &laid,
        &MockText,
        (first, 0),
        (last, last_len),
        Some((0.0, 300.0)),
    );
    assert!(
        all.len() > windowed.len(),
        "viewport filter drops off-screen lines: all={} windowed={}",
        all.len(),
        windowed.len()
    );
    assert!(!windowed.is_empty());
    assert!(
        windowed
            .iter()
            .all(|r| r.y + r.height >= 0.0 && r.y <= 300.0)
    );
}

/// 审计 27·9：高图片流块内视口外的图片不再逐帧入队 `DrawOp::Image`，
/// 无障碍与命中区域保留全部图片（与 Math/Mermaid 剔除口径一致）。
#[test]
fn image_draw_ops_are_rect_culled_to_viewport() {
    let images = format!(
        "<img src=\"{0}\"><img src=\"{0}\"><img src=\"{0}\"><img src=\"{0}\">\n",
        DATA_PNG
    );
    let doc = import(&images).expect("import");
    let style = style();
    let codec = TallCodec;
    // 200px 宽 × 4000px 高的图两两排流 → 块高约 8000px
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 520.0), None, &UiState::default());
    assert!(
        laid.blocks[0].height > 4000.0,
        "tall image flow block: {}",
        laid.blocks[0].height
    );
    let scene =
        aimio_markdown::scene::build(&laid, (0.0, 400.0), &UiState::default(), &KeyLocalizer);

    let draws = scene
        .ops
        .iter()
        .filter(|op| matches!(op, DrawOp::Image(_)))
        .count();
    assert!(
        (1..4).contains(&draws),
        "only the visible row is drawn: {draws}"
    );
    let a11y_images = scene
        .a11y
        .iter()
        .filter(|node| node.role == A11yRole::Image)
        .count();
    assert_eq!(a11y_images, 4, "a11y keeps every image");
    let lightbox_hits = scene
        .hits
        .iter()
        .filter(|hit| matches!(hit.payload, HitPayload::ImageLightbox { .. }))
        .count();
    assert_eq!(lightbox_hits, 4, "hit regions keep every image");
}

/// 审计 45·3：窗口化排版下全选范围覆盖整篇模型（含离屏估算占位块），
/// 滚动回收后选区仍能复制出模型文本。
#[test]
fn windowed_full_select_and_reclaimed_selection_keep_model_text() {
    let mut markdown = String::new();
    for index in 0..80 {
        markdown.push_str(&format!("Paragraph {index} unique words.\n\n"));
    }
    let doc = import(&markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let mut cache = LayoutCache::default();
    let env = env(&style, &codec, 400.0);
    let laid = cache.layout(&doc, &env, Some((0.0, 700.0)), &UiState::default());
    assert!(
        laid.estimated.iter().filter(|&&value| value).count() > 0,
        "offscreen blocks are estimated placeholders"
    );
    let (anchor, caret) = query::document_range_hit(&laid, &doc).expect("full range");
    assert_eq!(anchor.0, doc.blocks[0].id);
    assert_eq!(caret.0, doc.blocks.last().unwrap().id);
    let text = query::selection_text(&laid, &doc, anchor, caret);
    assert!(text.contains("Paragraph 0 unique words."));
    assert!(
        text.contains("Paragraph 79 unique words."),
        "tail block must be included in full select"
    );
    let expected = doc
        .blocks
        .iter()
        .map(|block| block.text.text.len())
        .sum::<usize>()
        + doc.blocks.len()
        - 1;
    assert_eq!(text.len(), expected, "full select covers every block");

    // 选中首块后滚动到底部：首块被回收为估算占位，选区文本仍来自模型回退。
    let first = doc.blocks[0].id;
    let first_len = doc.blocks[0].text.text.len();
    let laid_bottom = cache.layout(&doc, &env, Some((2000.0, 2700.0)), &UiState::default());
    assert!(
        laid_bottom.estimated[0],
        "first block reclaimed as placeholder after scrolling away"
    );
    let text_after = query::selection_text(&laid_bottom, &doc, (first, 0), (first, first_len));
    assert_eq!(text_after, "Paragraph 0 unique words.");
}

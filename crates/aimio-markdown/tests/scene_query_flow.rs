//! Phase-12 M2c 核心 L4 独立测试：`typeset → scene → query` 全链路仅经端口
//! （`TextEngine`/`MediaProvider`/`Localizer`），验证 `DrawOp`/`HitRegion`/`A11yNode`、
//! 媒体资产表与命中/选区/词叶/锚点/交互块查询，不依赖 app/cpui。

use std::rc::Rc;

use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath, import};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::query;
use aimio_markdown::scene::{
    A11yRole, Color, DrawOp, FontMetrics, FontSpec, HitPayload, Point, Scene,
};
use aimio_markdown::typeset::{DisplayOptions, LayoutCache, LayoutEnv, RenderStyle, UiState};

/// 固定宽度测量：ASCII 0.6em、非 ASCII 1.2em。
struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        FontMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: 0.0,
            x_height: font.size * 0.5,
            cap_height: font.size * 0.7,
            cell: font.size * 0.6,
        }
    }
}

const IMAGE_MARKER: u32 = 11;
const MATH_MARKER: u32 = 22;
const DIAGRAM_MARKER: u32 = 33;

struct MockMedia;

impl MediaProvider for MockMedia {
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        (!request.url.is_empty()).then(|| ImageAsset {
            handle: MediaHandle::new(Rc::new(IMAGE_MARKER)),
            width: 200.0,
            height: 100.0,
        })
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        Some(MathAsset {
            handle: MediaHandle::new(Rc::new(MATH_MARKER)),
            width: 24.0,
            ascent: 12.0,
            descent: 4.0,
        })
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Ok(DiagramAsset {
            handle: MediaHandle::new(Rc::new(DIAGRAM_MARKER)),
            width: 80.0,
            height: 40.0,
        })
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

fn env<'a>(style: &'a RenderStyle, media: &'a impl MediaProvider, width: f32) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        media,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions::default(),
        base_path: None,
        scale_factor: 1.0,
    }
}

const SCENE_MARKDOWN: &str = "# Title\n\nParagraph with [link](https://example.com) and $a^2$.\n\n- [x] done task\n\n```rust\nfn main() {}\n```\n\n> [!NOTE]\n> note body\n\n```mermaid\ngraph TD\nA-->B\n```\n\n![alt text](pic.png)\n\n| a | b | c | d | e | f |\n| - | - | - | - | - | - |\n| 1 | 2 | 3 | 4 | 5 | 6 |\n";

#[test]
fn scene_exposes_draw_ops_hits_a11y_and_media_assets() {
    let doc = import(SCENE_MARKDOWN).expect("import");
    let style = style();
    let media = MockMedia;
    let code_id = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .expect("code block id")
        .id;
    let mut ui = UiState::default();
    ui.block_mut(code_id).hovered = true;
    let laid = LayoutCache::default().layout(&doc, &env(&style, &media, 520.0), None, &ui);
    let scene = aimio_markdown::scene::build(&laid, (0.0, 10_000.0), &ui, &KeyLocalizer);

    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Text(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Rect(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Icon(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Vector(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Math(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Diagram(_))));
    assert!(scene.ops.iter().any(|op| matches!(op, DrawOp::Image(_))));

    // 媒体资产：DrawOp 只带 AssetId，Scene.assets 表可还原不透明句柄。
    let mut markers = Vec::new();
    for op in &scene.ops {
        match op {
            DrawOp::Image(op) => {
                let value = scene
                    .asset(op.asset)
                    .and_then(|handle| handle.downcast::<u32>())
                    .expect("image asset");
                markers.push(*value);
            }
            DrawOp::Math(op) => {
                let value = scene
                    .asset(op.asset)
                    .and_then(|handle| handle.downcast::<u32>())
                    .expect("math asset");
                markers.push(*value);
            }
            DrawOp::Diagram(op) => {
                let value = scene
                    .asset(op.asset)
                    .and_then(|handle| handle.downcast::<u32>())
                    .expect("diagram asset");
                markers.push(*value);
            }
            _ => {}
        }
    }
    assert!(markers.contains(&IMAGE_MARKER));
    assert!(markers.contains(&MATH_MARKER));
    assert!(markers.contains(&DIAGRAM_MARKER));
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
    assert_eq!(scene, again);
    let _: Scene = again;
}

#[test]
fn query_maps_caret_selection_model_word_and_leaf_ranges() {
    let mut doc = import("Hello **world**\n\nAlpha line one\nAlpha line two\n\n- [x] done task\n")
        .expect("import");
    doc.blocks[1].text =
        aimio_markdown::document::RichText::plain("Alpha line one\nAlpha line two");
    let style = style();
    let media = MockMedia;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &media, 360.0), None, &UiState::default());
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
    let copied = query::selection_text(&laid, (title, 0), (title, 6));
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
    let media = MockMedia;
    let rich = doc;
    let mut cache = LayoutCache::default();
    let laid = cache.layout(
        &rich,
        &env(&style, &media, 480.0),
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
        &env(&style, &media, 320.0),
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
    let media = MockMedia;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &media, 400.0), None, &UiState::default());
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

/// 高图媒体（200×4000）：构造数千 px 高的图片流块验证 rect 级剔除。
struct TallMedia;

impl MediaProvider for TallMedia {
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        (!request.url.is_empty()).then(|| ImageAsset {
            handle: MediaHandle::new(Rc::new(IMAGE_MARKER)),
            width: 200.0,
            height: 4000.0,
        })
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        None
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Err("diagrams disabled".into())
    }
}

/// 审计 27·9：高图片流块内视口外的图片不再逐帧入队 `DrawOp::Image`，
/// 无障碍与命中区域保留全部图片（与 Math/Mermaid 剔除口径一致）。
#[test]
fn image_draw_ops_are_rect_culled_to_viewport() {
    let doc =
        import("<img src=\"a.png\"><img src=\"b.png\"><img src=\"c.png\"><img src=\"d.png\">\n")
            .expect("import");
    let style = style();
    let media = TallMedia;
    // 200px 宽 × 4000px 高的图两两排流 → 块高约 8000px
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &media, 520.0), None, &UiState::default());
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

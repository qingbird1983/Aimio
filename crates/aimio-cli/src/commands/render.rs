//! `layout` / `scene`：无头确定性排版与场景摘要（不依赖 UI/字体系统）。

use std::collections::BTreeMap;
use std::path::Path;

use aimio_markdown::document::{RichDoc, import};
use aimio_markdown::render::reading::{
    READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_MAX, READING_FONT_SIZE_MIN,
    READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN,
    READING_PARAGRAPH_SPACING_DEFAULT, READING_PARAGRAPH_SPACING_MAX,
    READING_PARAGRAPH_SPACING_MIN,
};
use aimio_markdown::scene::{A11yNode, A11yRole, DrawOp, HitPayload, Scene};
use aimio_markdown::semantic::image::{ImageFormat, ImageOrigin, MediaRequest};
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutEnv, MarkVisibility, MarkerTransient, RenderStyle,
    SourceDisplay, UiState, layout_doc,
};
use serde_json::{Value, json};

use super::{Response, json_f32, map_parse_error, read_input};
use crate::args::ParsedArgs;
use crate::error::CliError;
use crate::metrics::{FixedMetrics, HeadlessCodec, MetricsConfig, PlainLocalizer};

const DEFAULT_WIDTH: f32 = 800.0;

struct RenderOptions {
    width: f32,
    font_size: u8,
    line_height: f32,
    paragraph_spacing: f32,
    dark: bool,
    editing: bool,
    metrics: MetricsConfig,
}

fn parse_positive_f32(name: &str, raw: &str) -> Result<f32, CliError> {
    let value: f32 = raw
        .parse()
        .map_err(|_| CliError::invalid_argument(format!("{name} must be a number, got `{raw}`")))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(CliError::invalid_argument(format!(
            "{name} must be a finite positive number"
        )));
    }
    Ok(value)
}

/// 非负浮点（`--paragraph-spacing` 允许 0：与核心常量/配置范围 0..=24 对齐；审计 45 附录）。
fn parse_non_negative_f32(name: &str, raw: &str) -> Result<f32, CliError> {
    let value: f32 = raw
        .parse()
        .map_err(|_| CliError::invalid_argument(format!("{name} must be a number, got `{raw}`")))?;
    if !value.is_finite() || value < 0.0 {
        return Err(CliError::invalid_argument(format!(
            "{name} must be a finite non-negative number"
        )));
    }
    Ok(value)
}

fn render_options(args: &ParsedArgs) -> Result<RenderOptions, CliError> {
    let width = match args.value("--width") {
        Some(raw) => parse_positive_f32("--width", raw)?,
        None => DEFAULT_WIDTH,
    };
    let font_size = match args.value("--font-size") {
        Some(raw) => {
            let value: u8 = raw.parse().map_err(|_| {
                CliError::invalid_argument(format!("--font-size must be an integer, got `{raw}`"))
            })?;
            if !(READING_FONT_SIZE_MIN..=READING_FONT_SIZE_MAX).contains(&value) {
                return Err(CliError::invalid_argument(format!(
                    "--font-size must be within {READING_FONT_SIZE_MIN}..={READING_FONT_SIZE_MAX}"
                )));
            }
            value
        }
        None => READING_FONT_SIZE_DEFAULT,
    };
    let line_height = match args.value("--line-height") {
        Some(raw) => {
            let value = parse_positive_f32("--line-height", raw)?;
            if !(READING_LINE_HEIGHT_MIN..=READING_LINE_HEIGHT_MAX).contains(&value) {
                return Err(CliError::invalid_argument(format!(
                    "--line-height must be within {READING_LINE_HEIGHT_MIN}..={READING_LINE_HEIGHT_MAX}"
                )));
            }
            value
        }
        None => READING_LINE_HEIGHT_DEFAULT,
    };
    let paragraph_spacing = match args.value("--paragraph-spacing") {
        Some(raw) => {
            let value = parse_non_negative_f32("--paragraph-spacing", raw)?;
            if !(READING_PARAGRAPH_SPACING_MIN..=READING_PARAGRAPH_SPACING_MAX).contains(&value) {
                return Err(CliError::invalid_argument(format!(
                    "--paragraph-spacing must be within {READING_PARAGRAPH_SPACING_MIN}..={READING_PARAGRAPH_SPACING_MAX}"
                )));
            }
            value
        }
        None => READING_PARAGRAPH_SPACING_DEFAULT,
    };
    let metrics = match args.value("--metrics") {
        Some(raw) => MetricsConfig::from_arg(raw)?,
        None => MetricsConfig::default(),
    };
    Ok(RenderOptions {
        width,
        font_size,
        line_height,
        paragraph_spacing,
        dark: args.has("--dark"),
        editing: args.has("--editing"),
        metrics,
    })
}

fn with_layout<T>(
    args: &ParsedArgs,
    handler: impl FnOnce(&LaidDoc, &RenderOptions, &PlainLocalizer) -> Result<T, CliError>,
) -> Result<T, CliError> {
    let input = args.require_input()?;
    let source = read_input(input)?;
    let doc: RichDoc = import(&source).map_err(map_parse_error)?;
    let options = render_options(args)?;
    let metrics = FixedMetrics::new(options.metrics.clone());
    let codec = HeadlessCodec;
    let localizer = PlainLocalizer;
    let foreground = aimio_markdown::render::colors::colors(options.dark).text;
    let style = RenderStyle::new_with_paragraph_spacing(
        options.dark,
        options.font_size,
        options.line_height,
        options.paragraph_spacing,
        foreground,
    );
    let display = DisplayOptions {
        mark_visibility: MarkVisibility::default(),
        editing: options.editing,
        ..DisplayOptions::default()
    };
    let base_path_buf = if input == "-" {
        None
    } else {
        Path::new(input).parent().map(Path::to_path_buf)
    };
    let env = LayoutEnv {
        style: &style,
        text: &metrics,
        codec: &codec,
        localizer: &localizer,
        width: options.width,
        options: display,
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: base_path_buf.as_deref(),
        scale_factor: 1.0,
    };
    let ui = UiState::default();
    let laid = layout_doc(&doc, &env, None, &ui);
    handler(&laid, &options, &localizer)
}

fn origin_name(origin: ImageOrigin) -> &'static str {
    match origin {
        ImageOrigin::LocalRelative => "local_relative",
        ImageOrigin::LocalAbsolute => "local_absolute",
        ImageOrigin::DataUrl => "data_url",
        ImageOrigin::Remote => "remote",
        ImageOrigin::Unresolved => "unresolved",
    }
}

fn format_name(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Bitmap => "bitmap",
        ImageFormat::Svg => "svg",
        ImageFormat::Gif => "gif",
        ImageFormat::Unknown => "unknown",
    }
}

fn media_request_json(request: &MediaRequest) -> Value {
    json!({
        "source": request.source,
        "origin": origin_name(request.origin),
        "format": format_name(request.format),
        "target_px_width": request.target_px_width.map(json_f32)
    })
}

fn collect_media_requests(laid: &LaidDoc) -> Vec<Value> {
    laid.blocks
        .iter()
        .flat_map(|block| block.media_requests.iter())
        .map(media_request_json)
        .collect()
}

pub fn layout_command(args: &ParsedArgs) -> Result<Response, CliError> {
    with_layout(args, |laid, options, _localizer| {
        let blocks: Vec<Value> = laid
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| {
                json!({
                    "id": block.id,
                    "source_index": laid.sources.get(index).copied(),
                    "top": json_f32(laid.tops.get(index).copied().unwrap_or(0.0)),
                    "height": json_f32(block.height),
                    "item_count": block.items.len(),
                    "line_count": block.lines.len(),
                    "span_count": block.spans.len(),
                    "leaf_count": block.leaves.len(),
                    "estimated": laid.estimated.get(index).copied().unwrap_or(false),
                    "media_requests": block.media_requests.iter().map(media_request_json).collect::<Vec<_>>()
                })
            })
            .collect();
        let data = json!({
            "width": json_f32(options.width),
            "font_size": options.font_size,
            "line_height": json_f32(options.line_height),
            "paragraph_spacing": json_f32(options.paragraph_spacing),
            "dark": options.dark,
            "editing": options.editing,
            "block_count": laid.blocks.len(),
            "total_height": json_f32(laid.total_height),
            "blocks": blocks,
            "media_requests": collect_media_requests(laid)
        });
        Ok(Response::json(data))
    })
}

fn parse_viewport(raw: Option<&str>, total_height: f32) -> Result<(f32, f32), CliError> {
    let Some(raw) = raw else {
        return Ok((0.0, total_height.max(1.0)));
    };
    let Some((top_raw, bottom_raw)) = raw.split_once(',') else {
        return Err(CliError::invalid_argument(
            "--viewport must be `<top>,<bottom>`",
        ));
    };
    let top: f32 = top_raw
        .trim()
        .parse()
        .map_err(|_| CliError::invalid_argument(format!("invalid --viewport top `{top_raw}`")))?;
    let bottom: f32 = bottom_raw.trim().parse().map_err(|_| {
        CliError::invalid_argument(format!("invalid --viewport bottom `{bottom_raw}`"))
    })?;
    if !top.is_finite() || !bottom.is_finite() || bottom < top {
        return Err(CliError::invalid_argument(
            "--viewport requires finite values with top <= bottom",
        ));
    }
    Ok((top, bottom))
}

fn count_ops(ops: &[DrawOp], kinds: &mut BTreeMap<&'static str, usize>) -> usize {
    let mut total = 0usize;
    for op in ops {
        total += 1;
        let kind = match op {
            DrawOp::Text(_) => "text",
            DrawOp::Rect(_) => "rect",
            DrawOp::Circle(_) => "circle",
            DrawOp::Vector(_) => "vector",
            DrawOp::Icon(_) => "icon",
            DrawOp::Image(_) => "image",
            DrawOp::Math(_) => "math",
            DrawOp::Diagram(_) => "diagram",
            DrawOp::Clip { ops, .. } => {
                *kinds.entry("clip").or_insert(0) += 1;
                total += count_ops(ops, kinds);
                continue;
            }
        };
        *kinds.entry(kind).or_insert(0) += 1;
    }
    total
}

fn count_a11y(nodes: &[A11yNode], roles: &mut BTreeMap<&'static str, usize>) -> usize {
    let mut total = 0usize;
    for node in nodes {
        total += 1;
        let role = match node.role {
            A11yRole::Label => "label",
            A11yRole::Heading => "heading",
            A11yRole::Image => "image",
            A11yRole::Button => "button",
            A11yRole::Link => "link",
            A11yRole::Checkbox => "checkbox",
            A11yRole::List => "list",
            A11yRole::ListItem => "list_item",
            A11yRole::Table => "table",
            A11yRole::Cell => "cell",
            A11yRole::Code => "code",
        };
        *roles.entry(role).or_insert(0) += 1;
        total += count_a11y(&node.children, roles);
    }
    total
}

fn hit_kind(payload: &HitPayload) -> &'static str {
    match payload {
        HitPayload::Link { .. } => "link",
        HitPayload::Footnote { .. } => "footnote",
        HitPayload::Task { .. } => "task",
        HitPayload::ImageLightbox { .. } => "image_lightbox",
        HitPayload::InlineObject { .. } => "inline_object",
        HitPayload::Action { .. } => "action",
        HitPayload::ScrollRegion { .. } => "scroll_region",
        HitPayload::MediaRetry { .. } => "media_retry",
        HitPayload::ImageLinkOpen { .. } => "image_link_open",
    }
}

fn zeroed<K: Ord + Clone>(keys: &[K]) -> BTreeMap<K, usize> {
    keys.iter().cloned().map(|key| (key, 0usize)).collect()
}

fn scene_summary(scene: &Scene, viewport: (f32, f32), laid: &LaidDoc) -> Value {
    let mut op_kinds = zeroed(&[
        "text", "rect", "circle", "vector", "icon", "image", "math", "diagram", "clip",
    ]);
    let op_total = count_ops(&scene.ops, &mut op_kinds);
    let mut hit_kinds = zeroed(&[
        "link",
        "footnote",
        "task",
        "image_lightbox",
        "inline_object",
        "action",
        "scroll_region",
        "media_retry",
        "image_link_open",
    ]);
    for hit in &scene.hits {
        *hit_kinds.entry(hit_kind(&hit.payload)).or_insert(0) += 1;
    }
    let mut roles = zeroed(&[
        "label",
        "heading",
        "image",
        "button",
        "link",
        "checkbox",
        "list",
        "list_item",
        "table",
        "cell",
        "code",
    ]);
    let a11y_total = count_a11y(&scene.a11y, &mut roles);
    let media_requests: Vec<Value> = scene
        .media_requests
        .iter()
        .map(media_request_json)
        .collect();
    json!({
        "viewport": {
            "top": json_f32(viewport.0),
            "bottom": json_f32(viewport.1)
        },
        "layout": {
            "block_count": laid.blocks.len(),
            "total_height": json_f32(laid.total_height)
        },
        "ops": {
            "count": op_total,
            "kinds": op_kinds
        },
        "hits": {
            "count": scene.hits.len(),
            "kinds": hit_kinds
        },
        "a11y": {
            "count": a11y_total,
            "roles": roles
        },
        "media_requests": media_requests,
        "media_request_count": scene.media_requests.len(),
        "assets_count": scene.assets.len()
    })
}

pub fn scene_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let viewport_raw = args.value("--viewport").map(str::to_owned);
    with_layout(args, |laid, _options, localizer| {
        let viewport = parse_viewport(viewport_raw.as_deref(), laid.total_height)?;
        let ui = UiState::default();
        let scene = aimio_markdown::scene::build(laid, viewport, &ui, localizer);
        Ok(Response::json(scene_summary(&scene, viewport, laid)))
    })
}

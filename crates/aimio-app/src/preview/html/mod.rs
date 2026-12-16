//! HTML 环节：白名单子集（Phase-3；图片先行）：块级/行内渲染 + `img`/`picture` 图片。
//!
//! 手写扫描器（`parse`）不执行脚本/CSS，注释与未知标签的样式丢弃、未知标签保留文字。
//! 图片复用 `md_image`（本地/data/远程与 SVG/GIF 子集）；`picture` 按暗色主题选 `source`。

mod align;
mod build;
mod parse;

pub(crate) use align::track_align;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;

use aimio_md::{Document, Node as MdNode, NodeKind};
use cpui::{Align as TextAlign, RichTextUi, Ui};

use self::build::{Align, Block, HtmlTable, ImageSpec, Piece, WidthSpec, blocks_of};
use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_image;
use crate::preview::md_inline;
use crate::preview::md_view::{LinkClick, click_link};

/// 段落中是否含 HTML `<img>`/`<picture>` 或图片节点（决定是否走混排渲染）。
const HTML_CACHE_LIMIT: usize = 64;

/// 按「片段内容 + 亮暗」缓存 `blocks_of` 结果：可见 HTML 块每帧不再重复解析。
#[derive(Default)]
pub(crate) struct HtmlCache {
    entries: HashMap<u64, Rc<Vec<Block>>>,
}

impl HtmlCache {
    fn blocks(&mut self, value: &str, dark: bool) -> Rc<Vec<Block>> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut hasher);
        dark.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(cached) = self.entries.get(&key) {
            return Rc::clone(cached);
        }
        let blocks = Rc::new(blocks_of(value, dark));
        if self.entries.len() >= HTML_CACHE_LIMIT {
            self.entries.clear();
        }
        self.entries.insert(key, Rc::clone(&blocks));
        blocks
    }
}

/// 判断段落是否含 HTML `<img>`/`<picture>` 图片节点（决定是否走混排渲染）。
pub(crate) fn node_has_image(doc: &Document, node: &MdNode, cache: &mut HtmlCache) -> bool {
    node.children().iter().any(|child| match child.kind() {
        NodeKind::Html { value } => cache
            .blocks(value, false)
            .iter()
            .any(|block| matches!(block, Block::Image(_))),
        NodeKind::Image { .. } => true,
        NodeKind::ImageReference { identifier, .. } => doc.link_definition(identifier).is_some(),
        NodeKind::Link { .. } => child.children().iter().any(|inner| {
            matches!(inner.kind(), NodeKind::Image { .. })
                || matches!(inner.kind(), NodeKind::ImageReference { identifier, .. }
                    if doc.link_definition(identifier).is_some())
        }),
        _ => node_has_image(doc, child, cache),
    })
}

/// 渲染 HTML 块（顶层 `NodeKind::Html`）：图片/文本/标题/分割线与简单对齐。
pub(crate) fn render_block(
    ui: &mut Ui<'_>,
    base: &Path,
    value: &str,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) {
    let blocks = code.session.html.blocks(value, colors.is_dark);
    if blocks.is_empty() {
        // 空壳标签（如单独一行的 `<div align="center">` / `</div>`）：不占可见高度。
        return;
    }
    ui.column()
        .w_fill()
        .gap(6.0 * colors.typo.body.size / 16.)
        .children(|ui| {
            render_blocks(ui, base, &blocks, colors, links, code);
        });
}

/// HTML 混排段落：Markdown 行内文本与内联 `<img>`/图片节点按原顺序堆叠渲染。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_paragraph(
    ui: &mut Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &MdNode,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) {
    enum Part {
        Inline(usize, usize),
        Blocks(Vec<Block>),
        Images(Vec<ImageSpec>),
    }
    let children = node.children();
    let mut parts: Vec<Part> = Vec::new();
    let mut start = 0;
    let push_inline = |parts: &mut Vec<Part>, from: usize, to: usize, cache: &mut HtmlCache| {
        if from >= to {
            return;
        }
        if children[from..to].iter().any(|child| match child.kind() {
            NodeKind::Text { value } => !value.trim().is_empty(),
            NodeKind::Break => false,
            NodeKind::Html { value } => !cache.blocks(value, colors.is_dark).is_empty(),
            _ => true,
        }) {
            parts.push(Part::Inline(from, to));
        }
    };
    let mut pending: Vec<ImageSpec> = Vec::new();
    let flush_pending = |parts: &mut Vec<Part>, pending: &mut Vec<ImageSpec>| {
        if !pending.is_empty() {
            parts.push(Part::Images(std::mem::take(pending)));
        }
    };
    for (index, child) in children.iter().enumerate() {
        match child.kind() {
            NodeKind::Html { value } => {
                let blocks = code.session.html.blocks(value, colors.is_dark);
                if blocks.iter().any(|block| matches!(block, Block::Image(_))) {
                    push_inline(&mut parts, start, index, &mut code.session.html);
                    let mut rest = Vec::new();
                    for block in blocks.iter() {
                        match block {
                            Block::Image(image) if rest.is_empty() => pending.push(image.clone()),
                            other => {
                                if !pending.is_empty() {
                                    flush_pending(&mut parts, &mut pending);
                                }
                                rest.push(other.clone());
                            }
                        }
                    }
                    if !rest.is_empty() {
                        flush_pending(&mut parts, &mut pending);
                        parts.push(Part::Blocks(rest));
                    }
                    start = index + 1;
                }
            }
            NodeKind::Image { alt, url, .. } => {
                push_inline(&mut parts, start, index, &mut code.session.html);
                pending.push(ImageSpec {
                    src: url.clone(),
                    alt: alt.clone(),
                    width: None,
                    align: Align::Center,
                });
                start = index + 1;
            }
            NodeKind::ImageReference {
                identifier, alt, ..
            } => {
                if let Some(definition) = doc.link_definition(identifier) {
                    push_inline(&mut parts, start, index, &mut code.session.html);
                    pending.push(ImageSpec {
                        src: definition.url.clone(),
                        alt: alt.clone(),
                        width: None,
                        align: Align::Center,
                    });
                    start = index + 1;
                }
            }
            NodeKind::Link { .. } => {
                if let [inner] = child.children()
                    && let Some((url, alt)) = md_inline::image_source(doc, inner)
                {
                    push_inline(&mut parts, start, index, &mut code.session.html);
                    pending.push(ImageSpec {
                        src: url,
                        alt,
                        width: None,
                        align: Align::Center,
                    });
                    start = index + 1;
                }
            }
            _ => {
                if !pending.is_empty() {
                    let blank = match child.kind() {
                        NodeKind::Text { value } => value.trim().is_empty(),
                        NodeKind::Break => true,
                        _ => false,
                    };
                    if blank {
                        // 图片之间的软换行/空白不打断同一行流式排布。
                        start = index + 1;
                    } else {
                        flush_pending(&mut parts, &mut pending);
                    }
                }
            }
        }
    }
    push_inline(&mut parts, start, children.len(), &mut code.session.html);
    flush_pending(&mut parts, &mut pending);
    ui.column()
        .w_fill()
        .gap(6.0 * colors.typo.body.size / 16.)
        .children(|ui| {
            for part in parts {
                match part {
                    Part::Inline(from, to) => {
                        let element = ui
                            .rich_text::<String>(|t| {
                                md_inline::render_children(
                                    t,
                                    doc,
                                    &children[from..to],
                                    colors,
                                    &code.footnotes,
                                );
                            })
                            .line_height(colors.typo.body.line_height)
                            .text_size(colors.typo.body.size);
                        if !colors.still
                            && let Some(url) = element.selectable().clicked_key()
                        {
                            click_link(&url, links);
                        }
                    }
                    Part::Blocks(blocks) => {
                        render_blocks(ui, base, &blocks, colors, links, code);
                    }
                    Part::Images(images) => {
                        render_images(ui, base, &images, colors, code);
                    }
                }
            }
        });
}

fn render_blocks(
    ui: &mut Ui<'_>,
    base: &Path,
    blocks: &[Block],
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) {
    let mut images: Vec<ImageSpec> = Vec::new();
    for block in blocks {
        match block {
            Block::Image(image) => {
                if images
                    .last()
                    .is_some_and(|previous| previous.align != image.align)
                {
                    render_images(ui, base, &std::mem::take(&mut images), colors, code);
                }
                images.push(image.clone());
            }
            other => {
                if !images.is_empty() {
                    render_images(ui, base, &std::mem::take(&mut images), colors, code);
                }
                match other {
                    Block::Rich { pieces, align } => render_rich(ui, pieces, *align, colors, links),
                    Block::Heading {
                        level,
                        pieces,
                        align,
                    } => render_heading(ui, *level, pieces, *align, colors, links),
                    Block::Divider => {
                        let z = colors.typo.body.size / 16.;
                        ui.column().w_fill().h(25. * z).children(|ui| {
                            ui.column().w_fill().h(1.0).mt(12.5 * z).bg(colors.divider);
                        });
                    }
                    Block::Break => {
                        ui.column().w_fill().h(4.0 * colors.typo.body.size / 16.);
                    }
                    Block::Table(table) => render_html_table(ui, table, colors, links),
                    Block::Image(_) => unreachable!(),
                }
            }
        }
    }
    if !images.is_empty() {
        render_images(ui, base, &images, colors, code);
    }
}

/// 连续同对齐的图片排成可换行的水平流（徽章行等）；默认居中。
fn render_images(
    ui: &mut Ui<'_>,
    base: &Path,
    images: &[ImageSpec],
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    let mut index = 0;
    while index < images.len() {
        let align = images[index].align;
        let mut end = index + 1;
        while end < images.len() && images[end].align == align {
            end += 1;
        }
        let flow = match align {
            Align::Center => ui.flow().w_fill().justify_center(),
            Align::Right => ui.flow().w_fill().justify_end(),
            Align::Left => ui.flow().w_fill().justify_start(),
        };
        flow.items_center()
            .gap(8.0 * colors.typo.body.size / 16.)
            .children(|ui| {
                for image in &images[index..end] {
                    render_image(ui, base, image, colors, code);
                }
            });
        index = end;
    }
}

/// HTML 图片宽度：`Px` 是正文 CSS px，随缩略布局比 `still_z` 缩；`Pct` 已基于当前可用列宽。
fn image_width(spec: WidthSpec, available: f32, still_z: f32) -> f32 {
    match spec {
        WidthSpec::Px(px) => px * still_z,
        WidthSpec::Pct(fraction) => available * fraction,
    }
}

fn render_image(
    ui: &mut Ui<'_>,
    base: &Path,
    image: &ImageSpec,
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    // 缩略下 `Px` 随布局比 z 缩；`Pct` 已按当前可用列宽求值，不能再乘 z。
    let z = if colors.still {
        colors.typo.body.size / 16.
    } else {
        1.
    };
    let width = image
        .width
        .map(|spec| image_width(spec, ui.available_width(), z));
    md_image::render_html_image(
        ui,
        base,
        &image.src,
        &image.alt,
        width,
        colors,
        &mut *code.remote,
        &mut *code.lightbox,
        &mut code.session.gifs,
    );
}

/// 段落内联 HTML 片段 → rich_text runs（`kbd`/链接/粗斜体等；图片降级为链接文字）。
pub(crate) fn inline_runs(t: &mut RichTextUi<'_, '_, String>, value: &str, colors: &ReadingStyle) {
    for block in blocks_of(value, colors.is_dark) {
        match block {
            Block::Rich { pieces, .. } | Block::Heading { pieces, .. } => {
                for piece in &pieces {
                    push_piece(t, piece, colors);
                }
            }
            Block::Image(image) => {
                let label = if image.alt.is_empty() {
                    format!("🖼 {}", image.src)
                } else {
                    format!("🖼 {}", image.alt)
                };
                let _ = t.link(label, image.src);
            }
            Block::Break | Block::Divider => {
                t.text(" ");
            }
            Block::Table(table) => {
                let text: String = table
                    .rows
                    .iter()
                    .flat_map(|row| row.cells.iter())
                    .flat_map(|cell| cell.pieces.iter())
                    .map(|piece| piece.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                t.text(text);
            }
        }
    }
}

/// HTML `<table>` → 自研表格布局（复用 `table::layout_widths/total_width` 与同一套视觉 token）。
fn render_html_table(
    ui: &mut Ui<'_>,
    table: &HtmlTable,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
) {
    let spec = &colors.typo.table;
    let columns = table
        .rows
        .iter()
        .map(|row| row.cells.len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return;
    }
    let mut max_chars = vec![0usize; columns];
    for row in &table.rows {
        for (column, cell) in row.cells.iter().enumerate() {
            let chars: usize = cell
                .pieces
                .iter()
                .map(|piece| piece.text.chars().count())
                .sum();
            max_chars[column] = max_chars[column].max(chars);
        }
    }
    let available = ui.available_width().max(1.0);
    let (widths, scroll) = crate::preview::table::layout_widths(
        &max_chars,
        available,
        spec.max_auto_columns,
        spec.min_col_width,
        spec.border,
    );
    let total = crate::preview::table::total_width(&widths, spec.border);
    let rows = &table.rows;
    let mut content = |ui: &mut Ui<'_>| {
        ui.column().w(total).rounded(spec.radius).children(|ui| {
            for (row_index, row) in rows.iter().enumerate() {
                let mut row_style = ui.row().w(total).min_h(spec.min_row_height).items_stretch();
                if row_index == 0 {
                    row_style = row_style.rounded_t(spec.radius);
                }
                if row.header {
                    row_style = row_style.bg(colors.table_header);
                }
                row_style.children(|ui| {
                    for (column, &width) in widths.iter().enumerate() {
                        if column > 0 {
                            ui.column()
                                .w(spec.border)
                                .bg(colors.table_line)
                                .children(|_| {});
                        }
                        let cell = row.cells.get(column);
                        ui.column()
                            .w(width)
                            .px(spec.pad_x)
                            .py(spec.pad_y)
                            .justify_center()
                            .children(|ui| {
                                let Some(cell) = cell else {
                                    return;
                                };
                                let align = text_align(cell.align);
                                let element = ui
                                    .rich_text::<String>(|t| {
                                        for piece in &cell.pieces {
                                            push_piece(t, piece, colors);
                                        }
                                    })
                                    .w_fill()
                                    .line_height(spec.line_height)
                                    .text_size(spec.size)
                                    .text_align(align);
                                if !colors.still
                                    && let Some(url) = element.selectable().clicked_key()
                                {
                                    click_link(&url, links);
                                }
                            });
                    }
                });
                if row_index + 1 < rows.len() {
                    ui.column()
                        .w(total)
                        .h(spec.border)
                        .bg(colors.table_line)
                        .children(|_| {});
                }
            }
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .right(0.)
                .bottom(0.)
                .rounded(spec.radius)
                .border(spec.border, colors.table_line)
                .children(|_| {});
        });
    };
    if scroll {
        ui.scroll().flex_row().w_fill().children(&mut content);
    } else {
        ui.column().w_fill().children(&mut content);
    }
}

fn text_align(align: Align) -> TextAlign {
    match align {
        Align::Left => TextAlign::Start,
        Align::Center => TextAlign::Center,
        Align::Right => TextAlign::End,
    }
}

fn render_rich(
    ui: &mut Ui<'_>,
    pieces: &[Piece],
    align: Align,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
) {
    let element = ui
        .rich_text::<String>(|t| {
            for piece in pieces {
                push_piece(t, piece, colors);
            }
        })
        .w_fill()
        .line_height(colors.typo.body.line_height)
        .text_size(colors.typo.body.size)
        .text_align(text_align(align));
    if !colors.still
        && let Some(url) = element.selectable().clicked_key()
    {
        click_link(&url, links);
    }
}

fn render_heading(
    ui: &mut Ui<'_>,
    level: u8,
    pieces: &[Piece],
    align: Align,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
) {
    let spec = colors.typo.heading(level);
    let element = ui
        .rich_text::<String>(|t| {
            for piece in pieces {
                push_piece(t, piece, colors);
            }
        })
        .w_fill()
        .line_height(spec.line_height)
        .text_size(spec.size)
        .text_align(text_align(align));
    if !colors.still
        && let Some(url) = element.selectable().clicked_key()
    {
        click_link(&url, links);
    }
}

fn push_piece(t: &mut RichTextUi<'_, '_, String>, piece: &Piece, colors: &ReadingStyle) {
    let z = colors.typo.body.size / 16.;
    let run = if piece.kbd {
        t.text(piece.text.clone())
            .text_color(colors.inline_text)
            .font_scale(0.84)
            .font_weight(cpui::FontWeight(500))
            .bg(colors.code_header_fill)
            .bg_radius(4.5 * z)
            .pad_x(3.5 * z)
            .border(colors.code_border, 1.0)
    } else if let Some(url) = &piece.link {
        t.link(piece.text.clone(), url.clone())
    } else if piece.code {
        t.code(piece.text.clone())
    } else {
        t.text(piece.text.clone()).text_color(colors.text)
    };
    let run = if piece.bold { run.font_bold() } else { run };
    let run = if piece.italic { run.italic() } else { run };
    let _ = if piece.sub {
        run.font_scale(0.72).baseline_shift(0.18)
    } else if piece.sup {
        run.font_scale(0.72).baseline_shift(-0.35)
    } else {
        run
    };
}

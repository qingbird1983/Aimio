//! 宫格卡片矢量缩略渲染（Phase-7）：与正文 `render_document` 共用块渲染函数与
//! 间距口径，但不回填高度表（缩略容器 `overflow_hidden` 下响应矩形恒 0，见 P-029）：
//! 按缩放后正文宽度估算行数，仅声明页首约 1.35 屏顶层块；跳过文首 H1（卡片已用
//! 文件名作标题，避免两层重复）。

use std::path::Path;

use aimio_md::{Document, Node, NodeKind};

use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_extra::block_spacing;
use crate::preview::md_view::render_block_inner;

pub(crate) fn render_thumbnail(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
    content_width: f32,
    view_h: f32,
) {
    let blocks = doc.blocks();
    let skip = skip_leading_title(blocks);
    let chars_per_line = (content_width / (colors.typo.body.size * 0.92)).max(8.);
    let limit = view_h * 1.35 + 8.;
    let mut links = None;
    let mut align_stack: Vec<(String, Option<cpui::Align>)> = Vec::new();
    let mut current_align = cpui::Align::Start;
    let mut y: f32 = 0.;
    let mut previous_after: f32 = 0.;
    let mut first = true;
    ui.column().w_fill().children(|ui| {
        for (index, block) in blocks.iter().enumerate() {
            if skip == Some(index) || matches!(block.kind(), NodeKind::Definition { .. }) {
                continue;
            }
            if y >= limit && !first {
                break;
            }
            let (before, after) = block_spacing(block, index, &colors.typo);
            let gap = if first {
                0.
            } else {
                previous_after.max(before)
            };
            first = false;
            if let NodeKind::Html { value } = block.kind() {
                current_align = crate::preview::html::track_align(value, &mut align_stack);
            }
            let mut block_style = *colors;
            block_style.block_align = current_align;
            ui.column().w_fill().pt(gap).children(|ui| {
                render_block_inner(
                    ui,
                    base,
                    doc,
                    block,
                    &block_style,
                    0,
                    &mut links,
                    false,
                    code,
                );
            });
            y += gap + thumbnail_estimate(block, colors, chars_per_line);
            previous_after = after;
        }
    });
}

/// 文首（允许前置 YAML/定义块）的一级标题索引；卡片缩略跳过它。
fn skip_leading_title(blocks: &[Node]) -> Option<usize> {
    for (index, block) in blocks.iter().enumerate() {
        match block.kind() {
            NodeKind::Yaml { .. } | NodeKind::Definition { .. } => continue,
            NodeKind::Heading { depth: 1 } => return Some(index),
            _ => return None,
        }
    }
    None
}

/// 缩略用顶层块高度粗估（只为决定渲染到第几块；按当前缩放字号换算每行字符数）。
fn thumbnail_estimate(node: &Node, colors: &ReadingStyle, chars_per_line: f32) -> f32 {
    let typo = &colors.typo;
    let body = typo.body;
    let z = body.size / 16.;
    let text_height = |chars: usize| {
        ((chars as f32 / chars_per_line).ceil().max(1.) * body.line_height + typo.block_gap).max(1.)
    };
    match node.kind() {
        NodeKind::Heading { depth } => {
            let spec = typo.heading(*depth);
            spec.line_height + spec.top.min(spec.bottom) + spec.bottom
        }
        NodeKind::Code { lang, value } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                ((120. + value.lines().count().max(1) as f32 * 28.) * z).clamp(200. * z, 640. * z)
            } else {
                let spec = &typo.code;
                spec.header_height
                    + spec.body_pad_top
                    + spec.code_bottom
                    + value.lines().count().max(1) as f32 * spec.line_height
            }
        }
        NodeKind::Yaml { value } => (36. + value.lines().count() as f32 * 20.) * z,
        NodeKind::Table { .. } => {
            typo.table.pad_y * 2. + node.children().len().max(1) as f32 * typo.table.row_height()
        }
        NodeKind::Math { .. } => typo.math.display_size * 1.6 + typo.math.pad_y * 2.,
        NodeKind::Html { value } => {
            if value.contains("<img") || value.contains("<picture") {
                180. * z
            } else {
                text_height(thumbnail_chars(node))
            }
        }
        NodeKind::Blockquote | NodeKind::List { .. } => text_height(thumbnail_chars(node)),
        NodeKind::Definition { .. } => 0.,
        NodeKind::ThematicBreak => 25. * z,
        _ => text_height(thumbnail_chars(node)),
    }
}

fn thumbnail_chars(node: &Node) -> usize {
    match node.kind() {
        NodeKind::Text { value } | NodeKind::InlineCode { value } => value.chars().count(),
        NodeKind::Image { alt, .. } => alt.chars().count(),
        _ => node.children().iter().map(thumbnail_chars).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_skips_only_the_leading_h1() {
        let doc = Document::parse("# 标题\n\n正文\n\n# 后文标题\n").expect("parse");
        assert_eq!(skip_leading_title(doc.blocks()), Some(0));
        let yaml = Document::parse("---\ntitle: t\n---\n# 标题\n\n正文\n").expect("parse");
        assert_eq!(skip_leading_title(yaml.blocks()), Some(1));
        let plain = Document::parse("## 二级开头\n\n正文\n").expect("parse");
        assert_eq!(skip_leading_title(plain.blocks()), None);
        let body_first = Document::parse("正文\n\n# 后文标题\n").expect("parse");
        assert_eq!(skip_leading_title(body_first.blocks()), None);
    }
}

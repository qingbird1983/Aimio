//! L1 行内语义归一：`RichText`（runs/Marks/InlineObject/RawHtml）→ 有限 `InlineNode`。
//!
//! 归一规则：
//! - 文本样式位（粗/斜/删/高亮）→ `Text` + `TextStyle`；`code` run 与 `<code>/<samp>` → `InlineCode`。
//! - 链接 mark / 引用链接 / `<a href>` → 同一 `LinkTarget`；只含单张图片的链接折叠为 `Image{link}`。
//! - `RawHtml` 流式 token 化后按开/闭标签配对：`<kbd>`/`<sub>`/`<sup>`/`<a>`/格式标签/`<img>`/`<br>`；
//!   未知标签丢弃字形、保留内容（不把标签泄漏成正文）。
//! - `**x**` / `__x__` / `<strong>x</strong>` / `<b>x</b>` 等写法在 L1 后是同一个节点。
//!
//! M3：同一构建过程产出带源偏移的 `SourcedInline`（`semantic::source`），L3 只消费该结果。

use std::collections::HashMap;

use crate::document::RichText;

use super::InlineNode;
use super::image::ImagePresentation;
use super::source::{InlineSource, SourcedInline};

/// 行内归一上下文：文档定义表、脚注编号与图片默认呈现角色。
pub(crate) struct InlineCtx<'a> {
    pub(crate) definitions: &'a HashMap<String, String>,
    pub(crate) footnotes: &'a HashMap<String, u32>,
    pub(crate) image_presentation: ImagePresentation,
}

pub(crate) use super::inline_build::is_blank_text;

pub(crate) fn normalize_inlines_sourced(
    rich: &RichText,
    ctx: &InlineCtx<'_>,
) -> Vec<SourcedInline> {
    let atoms = super::inline_atoms::atomize(rich, ctx);
    super::inline_build::build(atoms, ctx.image_presentation)
}

/// 追加行内节点：相邻同样式 `Text` 合并（等价归一表要求）。
pub(crate) fn push_inline(out: &mut Vec<InlineNode>, node: InlineNode) {
    if let InlineNode::Text { text, style } = &node {
        if text.is_empty() {
            return;
        }
        if let Some(InlineNode::Text {
            text: previous,
            style: previous_style,
        }) = out.last_mut()
            && previous_style == style
        {
            previous.push_str(text);
            return;
        }
    }
    out.push(node);
}

/// 带源映射版本的相邻同样式文本合并。
pub(crate) fn push_sourced(out: &mut Vec<SourcedInline>, node: InlineNode, source: InlineSource) {
    if let InlineNode::Text { text, .. } = &node
        && text.is_empty()
    {
        return;
    }
    let InlineSource::Text(new_pieces) = source else {
        out.push(SourcedInline::new(node, source));
        return;
    };
    if let InlineNode::Text { text, style } = &node
        && let Some(last) = out.last_mut()
        && let InlineNode::Text {
            text: previous,
            style: previous_style,
        } = &mut last.node
        && *previous_style == *style
        && let InlineSource::Text(previous_pieces) = &mut last.source
    {
        previous.push_str(text);
        previous_pieces.extend(new_pieces);
        return;
    }
    out.push(SourcedInline::new(node, InlineSource::Text(new_pieces)));
}

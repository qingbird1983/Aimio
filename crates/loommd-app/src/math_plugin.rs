//! Markdown 公式插件：`$…$` 与 `$$…$$` 交给 quiet-md 的 KaTeX 布局器。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast as mdast,
};
use gpui_kit::gpui::{App, IntoElement, ParentElement as _, Styled as _, Window, div, px};

use crate::document_theme;
use crate::math;

const BLOCK: &str = "loommd-math";
const INLINE: &str = "loommd-inline-math";
const FONT_PX: f32 = 18.;
const INLINE_FONT_PX: f32 = 16.;

#[derive(Clone, Debug, PartialEq)]
struct Formula(String);

/// 块级公式（独立成段）。
pub(crate) struct MathPlugin;

/// 行内公式。
pub(crate) struct InlineMathPlugin;

impl MarkdownPlugin for MathPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        BLOCK
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Math(math) = node else {
            return None;
        };
        Some(
            MarkdownNode::new(BLOCK, Formula(math.value.clone()))
                .text(math.value.clone())
                .markdown(cx.node_source(node).unwrap_or(math.value.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Formula(source) = node.data::<Formula>().expect("formula data");
        let color = document_theme::text_color(cx.theme().is_dark());
        let source = source.clone();
        let rendered = math::layout(&source, true, FONT_PX, color, 0, window)
            .map(|math| {
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(math::view(math))
            })
            .unwrap_or_else(|| {
                div()
                    .text_size(px(14.))
                    .text_color(color)
                    .child(source.clone())
            });
        div().w_full().py(px(12.)).child(rendered)
    }
}

impl MarkdownPlugin for InlineMathPlugin {
    fn name(&self) -> &str {
        INLINE
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::InlineMath(math) = node else {
            return None;
        };
        Some(
            MarkdownNode::new(INLINE, Formula(math.value.clone()))
                .text(math.value.clone())
                .markdown(cx.node_source(node).unwrap_or(math.value.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Formula(source) = node.data::<Formula>().expect("formula data");
        div().child(source.clone())
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let Formula(source) = node.data::<Formula>().expect("formula data");
        let color = document_theme::text_color(cx.theme().is_dark());
        let math = math::layout(source, false, INLINE_FONT_PX, color, 0, window)?;
        let line_height = f32::from(_context.line_height());
        let baseline = line_height * 0.7;
        Some(
            InlineElement::new(math::inline_view(math, line_height, baseline))
                .with_baseline(px(baseline)),
        )
    }
}

//! 预览窗口化:按上一帧滚动偏移只声明可见顶层块,未声明的块用占位高度。
//!
//! cpui 每帧重新排版文本(没有布局缓存):整篇声明 10 万字文档约 24ms/帧(60 FPS 预算
//! 16.7ms),空文档 0.4ms。只声明可见块 + 上下各一屏余量后,成本回到 1ms 量级。
//!
//! 高度表跨帧回填:渲染过的块记录实测高度,未测过的块按块类型估计。文档重解析时由
//! 调用方 `reset`(块数变了,旧高度不再对应)。

use aimio_md::{Document, Node, NodeKind};

use crate::preview::document_theme::TYPOGRAPHY;

/// 未测块、也无法按类型估计时的默认高度。
const DEFAULT_ROW: f32 = 48.;
/// 上下各留的余量:快速滚动或跳转时不露白。
const OVERSCAN: f32 = 800.;
/// 每行约 46 字(按正文 16px 估算)。
const PARA_CHARS: f32 = 46.;

/// 每顶层块的高度表(值 = 块高 + 块间距;0 = 未测)。
#[derive(Default)]
pub(crate) struct BlockWindow {
    heights: Vec<f32>,
}

/// 一帧的渲染区间与前缀和。
pub(crate) struct Plan {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// 每块之前的累计高度,长度 = 块数 + 1。
    pub(crate) tops: Vec<f32>,
    pub(crate) total: f32,
}

impl BlockWindow {
    /// 文档重解析后保留已测高度,只按新块数截断:编辑通常在局部,前缀高度仍然有效;
    /// 块数变少时去掉尾部,避免高度表比块多。
    pub(crate) fn retain(&mut self, count: usize) {
        if self.heights.len() > count {
            self.heights.truncate(count);
        }
    }

    /// 按滚动偏移与视口高度算出本帧要声明的块区间。
    pub(crate) fn plan(&self, doc: &Document, offset: f32, view_h: f32) -> Plan {
        let blocks = doc.blocks();
        let count = blocks.len();
        let mut tops = Vec::with_capacity(count + 1);
        let mut y = 0.;
        tops.push(0.);
        for (index, block) in blocks.iter().enumerate() {
            let height = self
                .heights
                .get(index)
                .copied()
                .filter(|height| *height > 0.)
                .unwrap_or_else(|| estimate(block));
            y += height;
            tops.push(y);
        }
        let from = (offset - OVERSCAN).max(0.);
        let to = offset + view_h + OVERSCAN;
        // 与 [from, to) 相交的块:start 取起点在 from 之前的最后一块,end 取起点在 to 之前。
        let start = tops.partition_point(|top| *top <= from).saturating_sub(1);
        let end = tops
            .partition_point(|top| *top < to)
            .max(start + 1)
            .min(count);
        Plan {
            start,
            end,
            total: y,
            tops,
        }
    }

    /// 回填一块的实测高度。
    pub(crate) fn measure(&mut self, index: usize, height: f32) {
        if self.heights.len() <= index {
            self.heights.resize(index + 1, 0.);
        }
        self.heights[index] = height.max(1.);
    }
}

/// 未测块的高度估计:按块类型与排版规格表,误差远小于统一默认值。
fn estimate(node: &Node) -> f32 {
    let body = TYPOGRAPHY.body;
    let code = &TYPOGRAPHY.code;
    let table = &TYPOGRAPHY.table;
    let gap = TYPOGRAPHY.block_gap;
    match node.kind() {
        NodeKind::Heading { depth } => {
            let spec = TYPOGRAPHY.heading(*depth);
            spec.line_height + spec.top.min(spec.bottom) + spec.bottom
        }
        NodeKind::Code { lang, value } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                // 图表块估算：中等流程图高度，进入窗口后以实测回写。
                240.0
            } else {
                code.header_height
                    + code.padding * 2.
                    + code.body_pad_top
                    + value.lines().count().max(1) as f32 * code.line_height
            }
        }
        NodeKind::Yaml { value } => 36. + value.lines().count() as f32 * 20.,
        NodeKind::Table { .. } => {
            table.pad_y * 2. + (node.children().len().max(1)) as f32 * table.row_height()
        }
        NodeKind::List { .. } => gap + node.children().len() as f32 * 30.,
        NodeKind::Blockquote => gap + node.children().len() as f32 * 56.,
        NodeKind::ThematicBreak => 20.,
        NodeKind::Html { value } => {
            code.padding * 2. + value.lines().count().max(1) as f32 * code.line_height
        }
        NodeKind::Math { .. } => TYPOGRAPHY.math.display_size * 1.6 + TYPOGRAPHY.math.pad_y * 2.,
        NodeKind::Paragraph => {
            let chars = chars(node) as f32;
            (chars / PARA_CHARS).ceil().max(1.) * body.line_height + gap
        }
        _ => DEFAULT_ROW,
    }
}

/// 块内可见字符数(段落估行用;嵌套结构递归)。
fn chars(node: &Node) -> usize {
    match node.kind() {
        NodeKind::Text { value } | NodeKind::InlineCode { value } => value.chars().count(),
        NodeKind::Image { alt, .. } => alt.chars().count(),
        _ => node.children().iter().map(chars).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window_with(heights: &[f32]) -> BlockWindow {
        BlockWindow {
            heights: heights.to_vec(),
        }
    }

    #[test]
    fn plan_covers_the_view_with_overscan() {
        let doc = Document::parse("# a\n\nb\n\nc\n\n# d\n").expect("parses");
        let block_count = doc.blocks().len();
        // 每块 100px 已测。
        let window = window_with(&vec![100.; block_count]);
        let plan = window.plan(&doc, 0., 300.);
        assert_eq!(plan.start, 0);
        assert!(plan.end <= block_count);
        assert_eq!(plan.tops.len(), block_count + 1);
        assert!((plan.total - 100. * block_count as f32).abs() < 0.01);
        // 滚到深处:窗口起点随之后移(超过余量)。
        let mid = window.plan(&doc, 2000., 300.);
        assert!(mid.start > 0);
    }

    #[test]
    fn unmeasured_blocks_use_type_estimates() {
        let doc = Document::parse("# title\n\n```\nline\nline\n```\n").expect("parses");
        let plan = window_with(&[]).plan(&doc, 0., 600.);
        // 标题与代码块都按类型估出正高度,不是统一的 0。
        assert!(plan.total > 0.);
        assert!(plan.tops.windows(2).all(|pair| pair[1] > pair[0]));
    }
}

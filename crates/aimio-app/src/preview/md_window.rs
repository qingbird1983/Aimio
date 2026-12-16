//! 预览窗口化:按上一帧滚动偏移只声明可见顶层块,未声明的块用占位高度。
//!
//! cpui 每帧重新排版文本(没有布局缓存):整篇声明 10 万字文档约 24ms/帧(60 FPS 预算
//! 16.7ms),空文档 0.4ms。只声明可见块 + 上下各一屏余量后,成本回到 1ms 量级。
//!
//! 高度表跨帧回填:渲染过的块记录实测高度,未测过的块按块类型估计。文档重解析时由
//! 调用方 `reset`(块数变了,旧高度不再对应)。

use aimio_md::{Document, Node, NodeKind};

use crate::preview::document_theme::Typography;

/// 未测块、也无法按类型估计时的默认高度。
const DEFAULT_ROW: f32 = 48.;
/// 上下各留的余量:快速滚动或跳转时不露白。
pub(crate) const OVERSCAN: f32 = 800.;
/// 每行约 46 字(按正文 16px 估算)。
const PARA_CHARS: f32 = 46.;

/// 每顶层块的高度表(值 = 块高 + 块间距;0 = 未测)。
#[derive(Default)]
pub(crate) struct BlockWindow {
    heights: Vec<f32>,
    /// 上一帧声明的块区间:响应矩形滞后一帧,只有同一窗口连续渲染才回填实测高度。
    range: Option<(usize, usize)>,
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
    /// 阅读偏好变化：旧高度不再有效。
    pub(crate) fn clear(&mut self) {
        self.heights.clear();
        self.range = None;
    }

    /// 文档重解析后保留已测高度,只按新块数截断:编辑通常在局部,前缀高度仍然有效;
    /// 块数变少时去掉尾部,避免高度表比块多。
    pub(crate) fn retain(&mut self, count: usize) {
        if self.heights.len() > count {
            self.heights.truncate(count);
        }
        self.range = None;
    }

    /// 本帧窗口区间是否与上一帧一致(响应矩形可安全回填)。
    pub(crate) fn same_range(&self, start: usize, end: usize) -> bool {
        self.range == Some((start, end))
    }

    /// 记录本帧声明的窗口区间。
    pub(crate) fn set_range(&mut self, start: usize, end: usize) {
        self.range = Some((start, end));
    }

    /// 按滚动偏移与视口高度算出本帧要声明的块区间（测试与默认余量口径）。
    #[cfg(test)]
    pub(crate) fn plan(&self, doc: &Document, offset: f32, view_h: f32, typo: &Typography) -> Plan {
        self.plan_overscan(doc, offset, view_h, OVERSCAN, typo)
    }

    /// 自定上下余量的窗口区间（宫格矢量缩略：余量随缩略视口缩小，只声明首屏块）。
    pub(crate) fn plan_overscan(
        &self,
        doc: &Document,
        offset: f32,
        view_h: f32,
        overscan: f32,
        typo: &Typography,
    ) -> Plan {
        let blocks = doc.blocks();
        plan_heights(
            &self.heights,
            blocks.len(),
            offset,
            view_h,
            overscan,
            |index| estimate(&blocks[index], typo),
        )
    }

    /// 回填一块的实测高度。
    pub(crate) fn measure(&mut self, index: usize, height: f32) {
        if self.heights.len() <= index {
            self.heights.resize(index + 1, 0.);
        }
        self.heights[index] = height.max(1.);
    }
}

/// 按高度表与偏移算出窗口区间；`estimate` 只给未测行用。
///
/// `BlockWindow`（原文顶层块）与 `RowWindow`（译文行）共用同一套窗口算法，
/// 避免两份前缀和/区间判断漂移。
pub(crate) fn plan_heights(
    heights: &[f32],
    count: usize,
    offset: f32,
    view_h: f32,
    overscan: f32,
    estimate: impl Fn(usize) -> f32,
) -> Plan {
    let mut tops = Vec::with_capacity(count + 1);
    let mut y = 0.;
    tops.push(0.);
    for index in 0..count {
        let height = heights
            .get(index)
            .copied()
            .filter(|height| *height > 0.)
            .unwrap_or_else(|| estimate(index));
        y += height;
        tops.push(y);
    }
    let from = (offset - overscan).max(0.);
    let to = offset + view_h + overscan;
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

/// 译文行的高度表（行 = 一个对照/译文块）。
#[derive(Default)]
pub(crate) struct RowWindow {
    heights: Vec<f32>,
    range: Option<(usize, usize)>,
}

impl RowWindow {
    /// 阅读偏好变化：旧高度不再有效。
    pub(crate) fn clear(&mut self) {
        self.heights.clear();
        self.range = None;
    }

    /// 行数变化时截断尾部；编辑/回填通常保持前缀。
    pub(crate) fn retain(&mut self, count: usize) {
        if self.heights.len() > count {
            self.heights.truncate(count);
        }
        self.range = None;
    }

    pub(crate) fn same_range(&self, start: usize, end: usize) -> bool {
        self.range == Some((start, end))
    }

    pub(crate) fn set_range(&mut self, start: usize, end: usize) {
        self.range = Some((start, end));
    }

    pub(crate) fn measure(&mut self, index: usize, height: f32) {
        if self.heights.len() <= index {
            self.heights.resize(index + 1, 0.);
        }
        self.heights[index] = height.max(1.);
    }

    pub(crate) fn plan(
        &self,
        count: usize,
        offset: f32,
        view_h: f32,
        estimate: impl Fn(usize) -> f32,
    ) -> Plan {
        plan_heights(&self.heights, count, offset, view_h, OVERSCAN, estimate)
    }
}

/// 未测块的高度估计:按块类型与排版规格表,误差远小于统一默认值。
fn estimate(node: &Node, typo: &Typography) -> f32 {
    let body = typo.body;
    let code = &typo.code;
    let table = &typo.table;
    let gap = typo.block_gap;
    let z = body.size / 16.;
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
                // 图表块按源码行数估高（接近实际布局，减少滚动跳动；进入窗口后以实测回写）。
                ((120.0 + value.lines().count().max(1) as f32 * 28.0) * z)
                    .clamp(200.0 * z, 640.0 * z)
            } else {
                code.header_height
                    + code.body_pad_top
                    + code.code_bottom
                    + value.lines().count().max(1) as f32 * code.line_height
            }
        }
        NodeKind::Yaml { value } => (36. + value.lines().count() as f32 * 20.) * z,
        NodeKind::Table { .. } => {
            table.pad_y * 2. + (node.children().len().max(1)) as f32 * table.row_height()
        }
        NodeKind::List { .. } => gap + node.children().len() as f32 * 30. * z,
        NodeKind::Blockquote => gap + node.children().len() as f32 * 56. * z,
        NodeKind::ThematicBreak => 20. * z,
        NodeKind::Html { value } => {
            // HTML 块多为图片/空壳标签/单行文本；图片给中等估高，其余给小高度，实测后回填。
            if value.contains("<img") || value.contains("<picture") {
                180. * z
            } else {
                24. * z
            }
        }
        NodeKind::Math { .. } => typo.math.display_size * 1.6 + typo.math.pad_y * 2.,
        // 引用式链接/图片定义块：隐藏且不占高（实测也回填 1px）。
        NodeKind::Definition { .. } => 1.0,
        NodeKind::Paragraph => {
            let chars = chars(node) as f32;
            let per_line = (PARA_CHARS / z).max(8.);
            (chars / per_line).ceil().max(1.) * body.line_height + gap
        }
        _ => DEFAULT_ROW * z,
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
            range: None,
        }
    }

    #[test]
    fn plan_covers_the_view_with_overscan() {
        let doc = Document::parse("# a\n\nb\n\nc\n\n# d\n").expect("parses");
        let block_count = doc.blocks().len();
        let typo = Typography::from_reading(16, 1.625);
        // 每块 100px 已测。
        let window = window_with(&vec![100.; block_count]);
        let plan = window.plan(&doc, 0., 300., &typo);
        assert_eq!(plan.start, 0);
        assert!(plan.end <= block_count);
        assert_eq!(plan.tops.len(), block_count + 1);
        assert!((plan.total - 100. * block_count as f32).abs() < 0.01);
        // 滚到深处:窗口起点随之后移(超过余量)。
        let mid = window.plan(&doc, 2000., 300., &typo);
        assert!(mid.start > 0);
    }

    #[test]
    fn unmeasured_blocks_use_type_estimates() {
        let doc = Document::parse("# title\n\n```\nline\nline\n```\n").expect("parses");
        let typo = Typography::from_reading(16, 1.625);
        let plan = window_with(&[]).plan(&doc, 0., 600., &typo);
        // 标题与代码块都按类型估出正高度,不是统一的 0。
        assert!(plan.total > 0.);
        assert!(plan.tops.windows(2).all(|pair| pair[1] > pair[0]));
        // 字号放大后估高同步变大（z = 24/16 = 1.5）。
        let large = Typography::from_reading(24, 1.625);
        let big = window_with(&[]).plan(&doc, 0., 600., &large);
        assert!(big.total > plan.total);
    }

    #[test]
    fn row_window_plans_and_measures_rows() {
        let mut window = RowWindow::default();
        let plan = window.plan(10, 0., 300., |_| 100.);
        assert_eq!(plan.start, 0);
        assert_eq!(plan.end, 10);
        assert!((plan.total - 1000.).abs() < 0.01);

        window.measure(0, 500.);
        let plan = window.plan(10, 1400., 300., |_| 100.);
        assert!(plan.start > 0, "scrolled plan should skip early rows");
        assert!((plan.total - 1400.).abs() < 0.01);

        window.retain(3);
        assert!((window.plan(3, 0., 300., |_| 100.).total - 700.).abs() < 0.01);
    }

    #[test]
    fn definition_blocks_estimate_almost_no_height() {
        let doc = Document::parse("[ref]: https://example.com\n\n正文段落\n").expect("parses");
        let typo = Typography::from_reading(16, 1.625);
        let plan = window_with(&[]).plan(&doc, 0., 600., &typo);
        let definition = plan.tops[1] - plan.tops[0];
        let paragraph = plan.tops[2] - plan.tops[1];
        assert!(definition <= 2.0, "definition estimate: {definition}");
        assert!(paragraph > 10.0, "paragraph estimate: {paragraph}");
    }
}

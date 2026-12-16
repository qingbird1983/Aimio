//! 阅读区排版规格表与偏好推导（Phase-6 W0 自 document_theme 拆出）。
//!
//! 排版常量集中在 [`TYPOGRAPHY`]；[`Typography::from_reading`] 按阅读偏好推导规格，
//! [`ReadingStyle`] 把颜色与排版打包传给各渲染环节。

use crate::preview::diagram_theme::DiagramSpec;
use crate::preview::document_theme::{DocumentColors, colors};

/// 正文 / 通用文本规格。
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextSpec {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
}

/// 标题规格：字号、行高与上下间距。
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeadingSpec {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
}

/// 代码块规格（Phase-6 W1：ArcMD 静态阅读态卡片；数值全为逻辑像素，随 `z` 缩放）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct CodeSpec {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
    /// 卡片圆角 / 边框宽（边框宽固定 1 不随 z 缩放）。
    pub(crate) radius: f32,
    pub(crate) border: f32,
    /// 代码块标题栏（语言 pill / 复制 / 折行按钮）高度。
    pub(crate) header_height: f32,
    /// 语言 pill 字号。
    pub(crate) header_size: f32,
    /// 标题栏底到代码文本顶的间距（ArcMD 卡头 36 + 12 = 卡顶 48）。
    pub(crate) body_pad_top: f32,
    /// 行号字号与行号右对齐锚点（距卡片左缘）。
    pub(crate) gutter_size: f32,
    pub(crate) gutter_right: f32,
    /// 代码文本左侧缩进（距卡片左缘，行号在其左侧区域）。
    pub(crate) code_left: f32,
    /// 代码文本右侧内边距。
    pub(crate) code_right: f32,
    /// 代码区底部内边距（卡片之外再加 block_gap 8）。
    pub(crate) code_bottom: f32,
    /// 回退卡片（raw/失败）内边距与圆角（ArcMD raw 口径）。
    pub(crate) fallback_pad_x: f32,
    pub(crate) fallback_pad_y: f32,
    pub(crate) fallback_radius: f32,
    /// 标题栏胶囊按钮（ArcMD Pill）：高 / 圆角 / 字号 / 水平内边距 / 图标 / 图标间距 / 距右缘。
    pub(crate) pill_height: f32,
    pub(crate) pill_radius: f32,
    pub(crate) pill_font: f32,
    pub(crate) pill_pad_x: f32,
    pub(crate) pill_icon: f32,
    pub(crate) pill_gap: f32,
    pub(crate) pill_edge: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TableSpec {
    pub(crate) size: f32,
    /// W5 自研表格单元格行高。
    pub(crate) line_height: f32,
    /// 单元格左右内边距。
    pub(crate) pad_x: f32,
    pub(crate) pad_y: f32,
    pub(crate) min_row_height: f32,
    /// 表格高度估算追加（`row_height` 保留给 `md_window::estimate`）。
    pub(crate) row_extra: f32,
    /// 卡片外框圆角 / 边框宽（W5）。
    pub(crate) radius: f32,
    pub(crate) border: f32,
    /// 超过 `max_auto_columns` 列后每列最小可读宽（W5：9em × 正文 16，参考 Trove 方向）。
    pub(crate) min_col_width: f32,
    /// 按文档页宽铺满的最大列数（W5：≤5 列铺满；更多列横向滚动）。
    pub(crate) max_auto_columns: usize,
}

impl TableSpec {
    /// 表格行高估算（最小行高 + 每行追加；高度表未实测时的粗估）。
    pub(crate) fn row_height(&self) -> f32 {
        self.min_row_height + self.row_extra
    }
}

/// 公式规格（块级居中显示字号与上下留白；行内字号与正文一致）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MathSpec {
    pub(crate) display_size: f32,
    pub(crate) inline_size: f32,
    pub(crate) pad_y: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct QuoteSpec {
    pub(crate) bar_width: f32,
    pub(crate) gap: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ListSpec {
    pub(crate) indent: f32,
    pub(crate) item_gap: f32,
    /// 列表圆点/序号字号（默认沿用界面 13px；随正文排版比例缩放，缩略里同比缩小）。
    pub(crate) marker_size: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PageSpec {
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) margin_x: f32,
}

/// 阅读区排版规格表（单一真源）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Typography {
    pub(crate) body: TextSpec,
    pub(crate) block_gap: f32,
    pub(crate) page: PageSpec,
    pub(crate) headings: [HeadingSpec; 6],
    /// 首块即 H1 时的页面标题（ArcMD 口径）。
    pub(crate) title_h1: HeadingSpec,
    /// 标题字重（ArcMD 默认 400）与正文粗体字重（ArcMD 默认 600）。
    pub(crate) heading_weight: u16,
    pub(crate) bold_weight: u16,
    /// 表头字重（ArcMD 默认 500）。
    pub(crate) table_header_weight: u16,
    pub(crate) code: CodeSpec,
    pub(crate) math: MathSpec,
    pub(crate) diagram: DiagramSpec,
    pub(crate) table: TableSpec,
    pub(crate) quote: QuoteSpec,
    pub(crate) list: ListSpec,
    pub(crate) inline_code_ratio: f32,
    pub(crate) image_max_width: f32,
    pub(crate) caption_size: f32,
}

const fn heading(size: f32, line_height: f32, top: f32, bottom: f32) -> HeadingSpec {
    HeadingSpec {
        size,
        line_height,
        top,
        bottom,
    }
}

pub(crate) const TYPOGRAPHY: Typography = Typography {
    body: TextSpec {
        size: 16.,
        line_height: 26.,
    },
    block_gap: 8.,
    page: PageSpec {
        top: 48.,
        bottom: 140.,
        margin_x: 24.,
    },
    headings: [
        heading(26., 36.4, 26., 10.),
        heading(22., 30.8, 22., 8.),
        heading(20., 28., 20., 8.),
        heading(18., 25.2, 18., 8.),
        heading(16., 26., 18., 8.),
        heading(16., 26., 16., 8.),
    ],
    title_h1: heading(34., 55.25, 0., 22.),
    heading_weight: 400,
    bold_weight: 600,
    table_header_weight: 500,
    code: CodeSpec {
        size: 14.,
        line_height: 22.,
        radius: 12.,
        border: 1.,
        header_height: 36.,
        header_size: 12.,
        body_pad_top: 12.,
        gutter_size: 12.,
        gutter_right: 38.,
        code_left: 56.,
        code_right: 18.,
        code_bottom: 14.,
        fallback_pad_x: 20.,
        fallback_pad_y: 16.,
        fallback_radius: 8.,
        pill_height: 24.,
        pill_radius: 6.,
        pill_font: 11.5,
        pill_pad_x: 10.,
        pill_icon: 12.5,
        pill_gap: 4.,
        pill_edge: 10.,
    },
    math: MathSpec {
        display_size: 19.36,
        inline_size: 17.6,
        pad_y: 18.,
    },
    diagram: DiagramSpec {
        font_size: 14.,
        edge_label_size: 12.,
        node_pad_x: 12.,
        node_pad_y: 8.,
        radius: 6.,
        node_gap: 28.,
        layer_gap: 44.,
        margin: 8.,
        edge_width: 1.25,
        cluster_pad: 12.,
        node_label_max: 140.,
        message_label_max: 180.,
        actor_box_height: 36.,
        message_row: 34.,
        note_row: 28.,
        activation_width: 8.,
        pie_radius: 72.,
        legend_swatch: 10.,
    },
    table: TableSpec {
        size: 14.,
        line_height: 22.,
        pad_x: 14.,
        pad_y: 7.,
        min_row_height: 42.,
        row_extra: 4.,
        radius: 8.,
        border: 1.,
        min_col_width: 144.,
        max_auto_columns: 5,
    },
    quote: QuoteSpec {
        bar_width: 2.,
        gap: 14.,
    },
    list: ListSpec {
        indent: 24.,
        item_gap: 8.,
        marker_size: 13.,
    },
    inline_code_ratio: 0.875,
    // 块级图片最大宽 = 正文列宽（只缩小不放大）；具体上限由可用宽度决定。
    image_max_width: f32::MAX,
    caption_size: 12.,
};

impl Typography {
    /// Phase-6 W0：由阅读偏好（字号 12–28 / 行高比 1.2–2.2）推导的排版规格。
    ///
    /// `z = 字号 / 16`：内容排版尺寸（正文、标题、块距、列表、引用、代码卡、表格、图片留白、
    /// 公式、图表）按 `z` 等比缩放；行高比只作用于正文段落行高（`字号 × 行高比`）；
    /// 页面框（列宽 / 左右页边 / 页首 / 页尾）固定不随字号缩放。默认 16 / 1.625 时与
    /// [`TYPOGRAPHY`] 完全一致。
    pub(crate) fn from_reading(font_size: u8, line_height: f32) -> Self {
        let size = aimio_config::clamp_reading_font_size(font_size) as f32;
        let ratio = aimio_config::clamp_reading_line_height(line_height);
        let z = size / 16.;
        let base = TYPOGRAPHY;
        let scale_h = |h: HeadingSpec| HeadingSpec {
            size: h.size * z,
            line_height: h.line_height * z,
            top: h.top * z,
            bottom: h.bottom * z,
        };
        let c = &base.code;
        let t = &base.table;
        let d = &base.diagram;
        Self {
            body: TextSpec {
                size,
                line_height: size * ratio,
            },
            block_gap: base.block_gap * z,
            page: base.page,
            headings: std::array::from_fn(|i| scale_h(base.headings[i])),
            title_h1: scale_h(base.title_h1),
            heading_weight: base.heading_weight,
            bold_weight: base.bold_weight,
            table_header_weight: base.table_header_weight,
            code: CodeSpec {
                size: c.size * z,
                line_height: c.line_height * z,
                radius: c.radius * z,
                border: c.border,
                header_height: c.header_height * z,
                header_size: c.header_size * z,
                body_pad_top: c.body_pad_top * z,
                gutter_size: c.gutter_size * z,
                gutter_right: c.gutter_right * z,
                code_left: c.code_left * z,
                code_right: c.code_right * z,
                code_bottom: c.code_bottom * z,
                fallback_pad_x: c.fallback_pad_x * z,
                fallback_pad_y: c.fallback_pad_y * z,
                fallback_radius: c.fallback_radius * z,
                pill_height: c.pill_height * z,
                pill_radius: c.pill_radius * z,
                pill_font: c.pill_font * z,
                pill_pad_x: c.pill_pad_x * z,
                pill_icon: c.pill_icon * z,
                pill_gap: c.pill_gap * z,
                pill_edge: c.pill_edge * z,
            },
            math: MathSpec {
                display_size: base.math.display_size * z,
                inline_size: base.math.inline_size * z,
                pad_y: base.math.pad_y * z,
            },
            diagram: DiagramSpec {
                font_size: d.font_size * z,
                edge_label_size: d.edge_label_size * z,
                node_pad_x: d.node_pad_x * z,
                node_pad_y: d.node_pad_y * z,
                radius: d.radius * z,
                node_gap: d.node_gap * z,
                layer_gap: d.layer_gap * z,
                margin: d.margin * z,
                edge_width: d.edge_width * z,
                cluster_pad: d.cluster_pad * z,
                node_label_max: d.node_label_max * z,
                message_label_max: d.message_label_max * z,
                actor_box_height: d.actor_box_height * z,
                message_row: d.message_row * z,
                note_row: d.note_row * z,
                activation_width: d.activation_width * z,
                pie_radius: d.pie_radius * z,
                legend_swatch: d.legend_swatch * z,
            },
            table: TableSpec {
                size: t.size * z,
                line_height: t.line_height * z,
                pad_x: t.pad_x * z,
                pad_y: t.pad_y * z,
                min_row_height: t.min_row_height * z,
                row_extra: t.row_extra * z,
                radius: t.radius * z,
                border: t.border,
                min_col_width: t.min_col_width * z,
                max_auto_columns: t.max_auto_columns,
            },
            quote: QuoteSpec {
                bar_width: base.quote.bar_width * z,
                gap: base.quote.gap * z,
            },
            list: ListSpec {
                indent: base.list.indent * z,
                item_gap: base.list.item_gap * z,
                marker_size: base.list.marker_size * z,
            },
            inline_code_ratio: base.inline_code_ratio,
            image_max_width: base.image_max_width,
            caption_size: base.caption_size * z,
        }
    }

    /// 宫格缩略用的整体缩放（Phase-7 W0）：内容尺寸与页面框同乘 `scale`，字号保留
    /// 浮点小值（不走阅读偏好的 12–28 clamp）。缩放后的排版与正文同构、换行规则同源。
    pub(crate) fn scaled(&self, scale: f32) -> Self {
        let s = scale.max(0.01);
        let scale_h = |h: HeadingSpec| HeadingSpec {
            size: h.size * s,
            line_height: h.line_height * s,
            top: h.top * s,
            bottom: h.bottom * s,
        };
        let c = &self.code;
        let t = &self.table;
        let d = &self.diagram;
        Self {
            body: TextSpec {
                size: self.body.size * s,
                line_height: self.body.line_height * s,
            },
            block_gap: self.block_gap * s,
            page: PageSpec {
                top: self.page.top * s,
                bottom: self.page.bottom * s,
                margin_x: self.page.margin_x * s,
            },
            headings: std::array::from_fn(|i| scale_h(self.headings[i])),
            title_h1: scale_h(self.title_h1),
            heading_weight: self.heading_weight,
            bold_weight: self.bold_weight,
            table_header_weight: self.table_header_weight,
            code: CodeSpec {
                size: c.size * s,
                line_height: c.line_height * s,
                radius: c.radius * s,
                border: c.border.min(1.),
                header_height: c.header_height * s,
                header_size: c.header_size * s,
                body_pad_top: c.body_pad_top * s,
                gutter_size: c.gutter_size * s,
                gutter_right: c.gutter_right * s,
                code_left: c.code_left * s,
                code_right: c.code_right * s,
                code_bottom: c.code_bottom * s,
                fallback_pad_x: c.fallback_pad_x * s,
                fallback_pad_y: c.fallback_pad_y * s,
                fallback_radius: c.fallback_radius * s,
                pill_height: c.pill_height * s,
                pill_radius: c.pill_radius * s,
                pill_font: c.pill_font * s,
                pill_pad_x: c.pill_pad_x * s,
                pill_icon: c.pill_icon * s,
                pill_gap: c.pill_gap * s,
                pill_edge: c.pill_edge * s,
            },
            math: MathSpec {
                display_size: self.math.display_size * s,
                inline_size: self.math.inline_size * s,
                pad_y: self.math.pad_y * s,
            },
            diagram: DiagramSpec {
                font_size: d.font_size * s,
                edge_label_size: d.edge_label_size * s,
                node_pad_x: d.node_pad_x * s,
                node_pad_y: d.node_pad_y * s,
                radius: d.radius * s,
                node_gap: d.node_gap * s,
                layer_gap: d.layer_gap * s,
                margin: d.margin * s,
                edge_width: d.edge_width * s,
                cluster_pad: d.cluster_pad * s,
                node_label_max: d.node_label_max * s,
                message_label_max: d.message_label_max * s,
                actor_box_height: d.actor_box_height * s,
                message_row: d.message_row * s,
                note_row: d.note_row * s,
                activation_width: d.activation_width * s,
                pie_radius: d.pie_radius * s,
                legend_swatch: d.legend_swatch * s,
            },
            table: TableSpec {
                size: t.size * s,
                line_height: t.line_height * s,
                pad_x: t.pad_x * s,
                pad_y: t.pad_y * s,
                min_row_height: t.min_row_height * s,
                row_extra: t.row_extra * s,
                radius: t.radius * s,
                border: t.border.min(1.),
                min_col_width: t.min_col_width * s,
                max_auto_columns: t.max_auto_columns,
            },
            quote: QuoteSpec {
                bar_width: self.quote.bar_width * s,
                gap: self.quote.gap * s,
            },
            list: ListSpec {
                indent: self.list.indent * s,
                item_gap: self.list.item_gap * s,
                marker_size: self.list.marker_size * s,
            },
            inline_code_ratio: self.inline_code_ratio,
            image_max_width: self.image_max_width,
            caption_size: self.caption_size * s,
        }
    }

    /// 某级标题规格（1..=6；越界收进范围）。
    pub(crate) fn heading(&self, level: u8) -> HeadingSpec {
        self.headings[(level.clamp(1, 6) - 1) as usize]
    }

    /// 首块 H1 用页面标题规格，其余按层级。
    pub(crate) fn heading_at(&self, level: u8, first_block: bool) -> HeadingSpec {
        if first_block && level == 1 {
            self.title_h1
        } else {
            self.heading(level)
        }
    }
}

/// 阅读区渲染上下文（颜色 + 按偏好推导的排版）：各渲染环节的统一入口参数。
///
/// 实现 `Deref<Target = DocumentColors>`：既有 `style.text` 等取色写法照常可用；
/// 排版规格取 `style.typo`。
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadingStyle {
    pub(crate) colors: DocumentColors,
    pub(crate) typo: Typography,
    /// 已完成任务列表项：整段套删除线（颜色由 `colors.text` 换为 `task_done`）。
    pub(crate) strike: bool,
    /// HTML `align` 跨顶层块传播（Phase-6 W4）；默认左对齐。
    pub(crate) block_align: cpui::Align,
    /// 静态缩略模式（Phase-7）：禁交互控件命中/选区/链接/图片 lightbox/GIF 播放/联网，
    /// 只做与正文同排版的视觉绘制（宫格卡片矢量缩略消费）。
    pub(crate) still: bool,
}

impl ReadingStyle {
    pub(crate) fn new(is_dark: bool, font_size: u8, line_height: f32) -> Self {
        Self {
            colors: colors(is_dark),
            typo: Typography::from_reading(font_size, line_height),
            strike: false,
            block_align: cpui::Align::Start,
            still: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_defaults(is_dark: bool) -> Self {
        Self::new(
            is_dark,
            aimio_config::READING_FONT_SIZE_DEFAULT,
            aimio_config::READING_LINE_HEIGHT_DEFAULT,
        )
    }
}

impl std::ops::Deref for ReadingStyle {
    type Target = DocumentColors;

    fn deref(&self) -> &DocumentColors {
        &self.colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_preferences_scale_content_and_keep_page_frame_fixed() {
        let default = Typography::from_reading(16, 1.625);
        assert_eq!(default.body.size, TYPOGRAPHY.body.size);
        assert_eq!(default.body.line_height, TYPOGRAPHY.body.line_height);
        assert_eq!(default.block_gap, TYPOGRAPHY.block_gap);
        assert_eq!(default.heading(1).size, TYPOGRAPHY.heading(1).size);
        assert_eq!(default.heading_at(1, true).size, TYPOGRAPHY.title_h1.size);
        assert_eq!(default.code.size, TYPOGRAPHY.code.size);
        assert_eq!(default.table.row_height(), TYPOGRAPHY.table.row_height());
        assert_eq!(default.math.display_size, TYPOGRAPHY.math.display_size);
        assert_eq!(default.diagram.font_size, TYPOGRAPHY.diagram.font_size);
        assert_eq!(default.quote.gap, TYPOGRAPHY.quote.gap);
        assert_eq!(default.list.indent, TYPOGRAPHY.list.indent);
        assert_eq!(default.caption_size, TYPOGRAPHY.caption_size);
        assert_eq!(default.page.top, TYPOGRAPHY.page.top);

        // z = 24/16 = 1.5；行高比 2.0 → 正文行高 48；页面框固定。
        let large = Typography::from_reading(24, 2.0);
        assert_eq!(large.body.size, 24.);
        assert_eq!(large.body.line_height, 48.);
        assert_eq!(large.block_gap, 12.);
        assert_eq!(large.heading(2).size, 33.);
        assert_eq!(large.code.size, 21.);
        assert_eq!(large.table.row_height(), (42. + 4.) * 1.5);
        assert!((large.math.inline_size - 26.4).abs() < 0.001);
        assert_eq!(large.list.indent, 36.);
        assert_eq!(large.page.top, 48.);
        assert_eq!(large.page.bottom, 140.);
        assert_eq!(large.page.margin_x, 24.);
        assert_eq!(large.table.border, 1.);
        assert_eq!(large.code.border, 1.);

        // 越界输入按配置范围收敛。
        let low = Typography::from_reading(1, 0.1);
        assert_eq!(low.body.size, 12.);
        assert_eq!(low.body.line_height, 12. * 1.2);
        let high = Typography::from_reading(99, 9.0);
        assert_eq!(high.body.size, 28.);
        assert_eq!(high.body.line_height, 28. * 2.2);
        let nan = Typography::from_reading(16, f32::NAN);
        assert_eq!(nan.body.line_height, 26.);

        let style = ReadingStyle::with_defaults(false);
        assert!(!style.is_dark);
        assert_eq!(style.typo.body.size, 16.);
        assert!(style.highlight_bg.a > 0.);
    }

    #[test]
    fn scaled_scales_content_and_page_frame_uniformly() {
        let base = Typography::from_reading(20, 1.8);
        let s = 0.25;
        let small = base.scaled(s);
        assert!((small.body.size - 5.).abs() < 0.001);
        assert!((small.body.line_height - 20. * 1.8 * s).abs() < 0.001);
        assert!((small.page.top - base.page.top * s).abs() < 0.001);
        assert!((small.page.margin_x - base.page.margin_x * s).abs() < 0.001);
        assert!((small.heading(2).size - base.heading(2).size * s).abs() < 0.001);
        assert!((small.code.header_height - base.code.header_height * s).abs() < 0.001);
        assert!((small.table.row_height() - base.table.row_height() * s).abs() < 0.001);
        assert!((small.math.display_size - base.math.display_size * s).abs() < 0.001);
        assert!((small.diagram.font_size - base.diagram.font_size * s).abs() < 0.001);
        assert!((small.list.indent - base.list.indent * s).abs() < 0.001);
        assert_eq!(small.table.border, base.table.border);
    }
}

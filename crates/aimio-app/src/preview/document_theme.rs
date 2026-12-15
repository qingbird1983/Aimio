//! 文档主题：阅读区配色 + 单一排版规格表。
//!
//! 配色沿用飞书亮/暗两套；排版数值自 Phase-3 W0 起对齐 ArcMD/Quiet.md
//! （见 `docs/design/specs/phase-3/00-w0-foundation.md` §3），阅读区渲染只读 [`TYPOGRAPHY`]。

use cpui::Color;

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

#[derive(Debug, Clone, Copy)]
pub(crate) struct CodeSpec {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
    pub(crate) padding: f32,
    pub(crate) radius: f32,
    pub(crate) border: f32,
    /// W1 代码块标题栏（语言标签 / 复制 / 折行切换）使用。
    #[allow(dead_code)]
    pub(crate) header_height: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TableSpec {
    pub(crate) size: f32,
    /// W5 表格富文本/自研表格使用。
    #[allow(dead_code)]
    pub(crate) line_height: f32,
    /// W5 表格自研布局使用。
    #[allow(dead_code)]
    pub(crate) pad_x: f32,
    pub(crate) pad_y: f32,
    pub(crate) min_row_height: f32,
    pub(crate) row_extra: f32,
}

impl TableSpec {
    /// cpui table 行高（W0 口径 = 最小行高 + 每行追加）。
    pub(crate) fn row_height(&self) -> f32 {
        self.min_row_height + self.row_extra
    }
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
    pub(crate) heading_weight: u16,
    pub(crate) code: CodeSpec,
    pub(crate) table: TableSpec,
    pub(crate) quote: QuoteSpec,
    pub(crate) list: ListSpec,
    /// cpui `rich_text::code` 原生 0.875em 口径记录（W4 行内样式需要时使用）。
    #[allow(dead_code)]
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
        bottom: 20.,
        margin_x: 24.,
    },
    headings: [
        heading(26., 36.4, 26., 10.),
        heading(22., 30.8, 22., 8.),
        heading(20., 28., 20., 8.),
        heading(18., 25.25, 18., 8.),
        heading(16., 26., 18., 8.),
        heading(16., 26., 16., 8.),
    ],
    title_h1: heading(34., 55.25, 0., 22.),
    heading_weight: 500,
    code: CodeSpec {
        size: 14.,
        line_height: 22.,
        padding: 12.,
        radius: 8.,
        border: 1.,
        header_height: 36.,
    },
    table: TableSpec {
        size: 14.,
        line_height: 22.,
        pad_x: 14.,
        pad_y: 7.,
        min_row_height: 42.,
        row_extra: 4.,
    },
    quote: QuoteSpec {
        bar_width: 2.,
        gap: 14.,
    },
    list: ListSpec {
        indent: 24.,
        item_gap: 4.,
    },
    inline_code_ratio: 0.875,
    image_max_width: 680.,
    caption_size: 12.,
};

impl Typography {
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

struct Palette {
    text: u32,
    caption: u32,
    marker: u32,
    border: u32,
    quote_border: u32,
    code_bg: u32,
    divider: u32,
}

const LIGHT: Palette = Palette {
    text: 0x1f2329,
    caption: 0x646a73,
    marker: 0x1456f0,
    border: 0xdee0e3,
    quote_border: 0xbbbfc4,
    code_bg: 0xf5f6f7,
    divider: 0x1f2329,
};

const DARK: Palette = Palette {
    text: 0xe8e8e8,
    caption: 0xa8adb5,
    marker: 0x4e83fd,
    border: 0x3a3f45,
    quote_border: 0x6b7178,
    code_bg: 0x2b2f36,
    divider: 0x3a3f45,
};

fn palette(is_dark: bool) -> &'static Palette {
    if is_dark { &DARK } else { &LIGHT }
}

fn color(value: u32) -> Color {
    Color::hex(value)
}

impl Palette {
    fn c(&self, pick: fn(&Palette) -> u32) -> Color {
        color(pick(self))
    }
}

/// 文档区全部颜色(亮/暗由界面主题决定);`md_view` 的单一取色入口。
pub(crate) struct DocumentColors {
    pub(crate) text: Color,
    pub(crate) caption: Color,
    pub(crate) marker: Color,
    pub(crate) border: Color,
    pub(crate) quote_border: Color,
    pub(crate) code_bg: Color,
    pub(crate) divider: Color,
}

pub(crate) fn colors(is_dark: bool) -> DocumentColors {
    let p = palette(is_dark);
    let pick = |get: fn(&Palette) -> u32| p.c(get);
    DocumentColors {
        text: pick(|p| p.text),
        caption: pick(|p| p.caption),
        marker: pick(|p| p.marker),
        border: pick(|p| p.border),
        quote_border: pick(|p| p.quote_border),
        code_bg: pick(|p| p.code_bg),
        // 分割线亮色 1px #1f232926(alpha 0x26 ≈ 0.15);暗色纯 #3a3f45。
        divider: if is_dark {
            pick(|p| p.divider)
        } else {
            pick(|p| p.divider).alpha(0.15)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typography_matches_the_w0_spec_table() {
        assert_eq!(TYPOGRAPHY.body.size, 16.);
        assert_eq!(TYPOGRAPHY.body.line_height, 26.);
        assert_eq!(TYPOGRAPHY.block_gap, 8.);
        let h1 = TYPOGRAPHY.heading(1);
        assert_eq!(
            (h1.size, h1.line_height, h1.top, h1.bottom),
            (26., 36.4, 26., 10.)
        );
        let title = TYPOGRAPHY.heading_at(1, true);
        assert_eq!(
            (title.size, title.line_height, title.top, title.bottom),
            (34., 55.25, 0., 22.)
        );
        assert_eq!(TYPOGRAPHY.heading(6).top, 16.);
        assert_eq!(TYPOGRAPHY.table.row_height(), 46.);
        assert_eq!(TYPOGRAPHY.list.indent, 24.);
        assert_eq!(TYPOGRAPHY.page.top, 48.);
    }
}

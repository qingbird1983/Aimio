//! 文档主题：默认「飞书」（照 quiet-md `assets/themes/feishu.css` 的正文样式）。
//!
//! 只管阅读区的排版与配色，不碰侧栏 / 按钮等应用界面。亮 / 暗两套 token
//! 跟随界面主题切换，版式不变。

use gpui_kit::base::text::TextViewStyle;
use gpui_kit::component::Theme as KitTheme;
use gpui_kit::gpui::{
    App, FontWeight, HighlightStyle, StyleRefinement, Styled as _, px, rems, rgb,
};

/// 正文 16（feishu `.page` 的 font-size）。
pub(crate) const BODY: f32 = 16.;
/// 正文行高 26。
pub(crate) const LINE_HEIGHT: f32 = 26.;
/// 更新对话框发布说明的紧凑正文与行高。
pub(crate) const DIALOG_NOTES_BODY: f32 = 13.;
pub(crate) const DIALOG_NOTES_LINE_HEIGHT: f32 = 21.;

struct Palette {
    text: u32,
    caption: u32,
    link: u32,
    link_hover: u32,
    marker: u32,
    border: u32,
    divider: u32,
    quote_border: u32,
    quote_text: u32,
    code_bg: u32,
    table_head: u32,
}

const LIGHT: Palette = Palette {
    text: 0x1f2329,
    caption: 0x646a73,
    link: 0x336df4,
    link_hover: 0x245bdb,
    marker: 0x1456f0,
    border: 0xdee0e3,
    divider: 0xe5e6eb,
    quote_border: 0xbbbfc4,
    quote_text: 0x646a73,
    code_bg: 0xf5f6f7,
    table_head: 0xf2f3f5,
};

const DARK: Palette = Palette {
    text: 0xe8e8e8,
    caption: 0xa8adb5,
    link: 0x4e83fd,
    link_hover: 0x7aa3ff,
    marker: 0x4e83fd,
    border: 0x3a3f45,
    divider: 0x3a3f45,
    quote_border: 0x6b7178,
    quote_text: 0xa8adb5,
    code_bg: 0x2b2f36,
    table_head: 0x26292e,
};

fn palette(is_dark: bool) -> &'static Palette {
    if is_dark { &DARK } else { &LIGHT }
}

/// 链接色走组件主题（TextView 的链接色由主题 token 派生）。
/// `KitTheme::change` 会重载默认主题，所以每次切主题后都要重放。
pub(crate) fn apply(cx: &mut App) {
    let palette = palette(KitTheme::global(cx).is_dark());
    KitTheme::update(cx, |theme| {
        theme.link = rgb(palette.link).into();
        theme.link_hover = rgb(palette.link_hover).into();
    });
}

/// 阅读区文字样式：正文 16 / 标题 26-22-20-18-16（字重 500）/ 段间距 8。
pub(crate) fn text_style(is_dark: bool) -> TextViewStyle {
    let palette = palette(is_dark);
    TextViewStyle::default()
        .with_foreground(rgb(palette.text).into())
        .with_muted_foreground(rgb(palette.caption).into())
        .with_link(rgb(palette.link).into())
        .with_link_hover(rgb(palette.link_hover).into())
        .with_selection(rgb(palette.link).opacity(0.25).into())
        .with_border(rgb(palette.border).into())
        .with_code_background(rgb(palette.code_bg).into())
        .with_paragraph_gap(rems(0.5))
        .with_heading(|level| {
            StyleRefinement::default()
                .text_size(px(match level {
                    1 => 26.,
                    2 => 22.,
                    3 => 20.,
                    4 => 18.,
                    _ => BODY,
                }))
                .font_weight(FontWeight(500.))
        })
        .with_code_block(
            StyleRefinement::default()
                .bg(rgb(palette.code_bg))
                .border_1()
                .border_color(rgb(palette.border))
                .rounded(px(8.))
                .text_size(px(14.)),
        )
        .with_table(
            StyleRefinement::default()
                .border_1()
                .border_color(rgb(palette.divider))
                .rounded(px(8.))
                .text_size(px(14.)),
        )
        .with_table_head(
            StyleRefinement::default()
                .bg(rgb(palette.table_head))
                .text_color(rgb(palette.text))
                .text_size(px(14.)),
        )
        .with_table_cell(StyleRefinement::default().text_size(px(14.)))
        .with_inline_code_style(
            StyleRefinement::default()
                .bg(rgb(palette.code_bg))
                .border_1()
                .border_color(rgb(palette.border))
                .rounded(px(4.))
                .px(px(3.)),
        )
        .with_inline_code(HighlightStyle {
            background_color: Some(rgb(palette.code_bg).into()),
            ..Default::default()
        })
        .with_list_style(StyleRefinement::default().text_color(rgb(palette.marker)))
        .with_blockquote_style(
            StyleRefinement::default()
                .border_l(px(2.))
                .border_color(rgb(palette.quote_border))
                .text_color(rgb(palette.quote_text)),
        )
        .with_dark(is_dark)
}

/// 更新对话框发布说明用的紧凑 Markdown 样式（复用飞书色板，缩放标题 / 代码块 / 表格）。
pub(crate) fn dialog_notes_style(is_dark: bool) -> TextViewStyle {
    let palette = palette(is_dark);
    text_style(is_dark)
        .with_paragraph_gap(rems(0.35))
        .with_heading(|level| {
            StyleRefinement::default()
                .text_size(px(match level {
                    1 => 16.,
                    2 => 14.5,
                    3 => 13.5,
                    _ => DIALOG_NOTES_BODY,
                }))
                .font_weight(FontWeight(600.))
        })
        .with_code_block(
            StyleRefinement::default()
                .bg(rgb(palette.code_bg))
                .border_1()
                .border_color(rgb(palette.border))
                .rounded(px(6.))
                .text_size(px(12.)),
        )
        .with_table(
            StyleRefinement::default()
                .border_1()
                .border_color(rgb(palette.divider))
                .rounded(px(6.))
                .text_size(px(12.)),
        )
        .with_table_head(
            StyleRefinement::default()
                .bg(rgb(palette.table_head))
                .text_color(rgb(palette.text))
                .text_size(px(12.)),
        )
        .with_table_cell(StyleRefinement::default().text_size(px(12.)))
}

/// 宫格缩略图文字样式：代码块、表格与段间距按 `scale` 等比缩小。
///
/// `gpui-component` 的 `TextView` 默认给代码块套用固定像素字号与内边距，
/// 不显式覆盖就不会继承外层的缩略字号，导致代码块在卡片里显得极大。
pub(crate) fn thumb_style(is_dark: bool, scale: f32) -> gpui_kit::component::text::TextViewStyle {
    let palette = palette(is_dark);
    let mut style = gpui_kit::component::text::TextViewStyle::default()
        .paragraph_gap(rems(0.5 * scale))
        .code_block(
            StyleRefinement::default()
                .bg(rgb(palette.code_bg))
                .border_1()
                .border_color(rgb(palette.border))
                .rounded(px(8. * scale))
                .p(px(12. * scale))
                .text_size(px(14. * scale)),
        )
        .table(
            StyleRefinement::default()
                .border_1()
                .border_color(rgb(palette.divider))
                .rounded(px(8. * scale))
                .text_size(px(14. * scale)),
        )
        .table_head(
            StyleRefinement::default()
                .bg(rgb(palette.table_head))
                .text_color(rgb(palette.text))
                .text_size(px(14. * scale)),
        )
        .table_cell(StyleRefinement::default().text_size(px(14. * scale)));
    style.is_dark = is_dark;
    style
}

/// 正文色（公式等自定义绘制用）。
pub(crate) fn text_color(is_dark: bool) -> gpui_kit::gpui::Hsla {
    rgb(palette(is_dark).text).into()
}

/// 次要文字色（图片题注等）。
pub(crate) fn muted_color(is_dark: bool) -> gpui_kit::gpui::Hsla {
    rgb(palette(is_dark).caption).into()
}

/// Mermaid 图用的颜色（飞书色板）。
pub(crate) struct DiagramColors {
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    pub line: u32,
    pub surface: u32,
    pub surface_alt: u32,
    pub border: u32,
    pub accent: u32,
    pub critical: u32,
    pub series: [u32; 8],
}

pub(crate) fn diagram_colors(is_dark: bool) -> DiagramColors {
    let palette = palette(is_dark);
    DiagramColors {
        bg: if is_dark { 0x1f1f1f } else { 0xffffff },
        fg: palette.text,
        muted: palette.caption,
        line: palette.caption,
        surface: if is_dark { 0x2b2f36 } else { 0xf0f4ff },
        surface_alt: palette.table_head,
        border: if is_dark { 0x3a5a9a } else { 0xbacefd },
        accent: palette.link,
        critical: 0xf54a45,
        series: [
            0x3370ff, 0x34c724, 0xff8800, 0x7f3bf5, 0xf54a45, 0xffc60a, 0x8f959e, 0x10a893,
        ],
    }
}

/// 元数据表（frontmatter）用的颜色。
pub(crate) struct MetaColors {
    pub key_text: u32,
    pub value_text: u32,
    pub key_bg: u32,
    pub border: u32,
}

pub(crate) fn meta_colors(is_dark: bool) -> MetaColors {
    let palette = palette(is_dark);
    MetaColors {
        key_text: palette.caption,
        value_text: palette.text,
        key_bg: palette.code_bg,
        border: palette.border,
    }
}

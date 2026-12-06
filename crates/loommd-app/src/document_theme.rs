//! 文档主题：默认「飞书」（照 quiet-md `assets/themes/feishu.css` 的正文样式）。
//!
//! 只管阅读区的排版与配色，不碰侧栏 / 按钮等应用界面。亮 / 暗两套 token
//! 跟随界面主题切换，版式不变。

use gpui_kit::component::Theme as KitTheme;
use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::component::text::TextViewStyle;
use gpui_kit::gpui::{App, HighlightStyle, StyleRefinement, Styled as _, px, rems, rgb};

/// 正文 16（feishu `.page` 的 font-size）。
pub(crate) const BODY: f32 = 16.;
/// 正文行高 26。
pub(crate) const LINE_HEIGHT: f32 = 26.;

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
    divider: 0x1f232926,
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
    divider: 0xffffff1f,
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

/// 阅读区文字样式：正文 16 / 标题 26-22-20-18-16 / 段间距 8。
pub(crate) fn text_style(is_dark: bool) -> TextViewStyle {
    let palette = palette(is_dark);
    let mut style = TextViewStyle::default()
        .paragraph_gap(rems(0.5))
        .heading_font_size(|level, _| match level {
            1 => px(26.),
            2 => px(22.),
            3 => px(20.),
            4 => px(18.),
            _ => px(BODY),
        })
        .code_block(
            StyleRefinement::default()
                .bg(rgb(palette.code_bg))
                .border_1()
                .border_color(rgb(palette.border))
                .rounded(px(8.))
                .text_size(px(14.)),
        )
        .table(
            StyleRefinement::default()
                .border_1()
                .border_color(rgb(palette.divider))
                .rounded(px(0.))
                .text_size(px(14.)),
        )
        .table_head(
            StyleRefinement::default()
                .bg(rgb(palette.table_head))
                .text_color(rgb(palette.text))
                .text_size(px(14.)),
        )
        .table_cell(StyleRefinement::default().text_size(px(14.)))
        .inline_code(HighlightStyle {
            background_color: Some(rgb(palette.code_bg).into()),
            ..Default::default()
        });
    style.is_dark = is_dark;
    style.highlight_theme = if is_dark {
        HighlightTheme::default_dark()
    } else {
        HighlightTheme::default_light()
    };
    style
}

/// 行内代码：浅灰底 + 细边框 + 4px 圆角。
pub(crate) fn inline_code(is_dark: bool) -> StyleRefinement {
    let palette = palette(is_dark);
    StyleRefinement::default()
        .bg(rgb(palette.code_bg))
        .border_1()
        .border_color(rgb(palette.border))
        .rounded(px(4.))
        .px(px(3.))
}

/// 引用：2px 左边框、灰字。
pub(crate) fn blockquote(is_dark: bool) -> StyleRefinement {
    let palette = palette(is_dark);
    StyleRefinement::default()
        .border_l(px(2.))
        .border_color(rgb(palette.quote_border))
        .text_color(rgb(palette.quote_text))
}

/// 列表标记：飞书蓝。
pub(crate) fn list_marker(is_dark: bool) -> StyleRefinement {
    StyleRefinement::default().text_color(rgb(palette(is_dark).marker))
}

/// 正文色（公式等自定义绘制用）。
pub(crate) fn text_color(is_dark: bool) -> gpui_kit::gpui::Hsla {
    rgb(palette(is_dark).text).into()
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
        surface: palette.code_bg,
        surface_alt: palette.table_head,
        border: palette.border,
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

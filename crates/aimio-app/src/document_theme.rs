//! 文档主题:默认「飞书」(照 quiet-md `assets/themes/feishu.css` 的正文样式)。
//!
//! 只管阅读区的排版与配色,不碰侧栏 / 按钮等应用界面。亮 / 暗两套色板跟随
//! 界面主题切换,版式不变。原版的 gpui `TextViewStyle` 在 cpui 里拆成
//! [`palette`] 颜色 + [`heading_size`] 字号两组常量,由 `md_view` 消费。

use cpui::Color;

/// 正文 16(feishu `.page` 的 font-size)。
pub(crate) const BODY: f32 = 16.;
/// 正文行高 26。
pub(crate) const LINE_HEIGHT: f32 = 26.;
/// 标题字号(预览基准,飞书):H1 26 / H2 22 / H3 20 / H4 18 / H5-H6 16。
pub(crate) fn heading_size(level: u8) -> f32 {
    match level {
        1 => 26.,
        2 => 22.,
        3 => 20.,
        4 => 18.,
        _ => BODY,
    }
}

/// 标题字重(500;飞书标题口径)。
pub(crate) const HEADING_WEIGHT: u16 = 500;
/// 代码块 / 表格字号。
pub(crate) const MONO_BODY: f32 = 14.;

struct Palette {
    text: u32,
    caption: u32,
    marker: u32,
    border: u32,
    quote_border: u32,
    quote_text: u32,
    code_bg: u32,
    divider: u32,
}

const LIGHT: Palette = Palette {
    text: 0x1f2329,
    caption: 0x646a73,
    marker: 0x1456f0,
    border: 0xdee0e3,
    quote_border: 0xbbbfc4,
    quote_text: 0x646a73,
    code_bg: 0xf5f6f7,
    divider: 0x1f2329,
};

const DARK: Palette = Palette {
    text: 0xe8e8e8,
    caption: 0xa8adb5,
    marker: 0x4e83fd,
    border: 0x3a3f45,
    quote_border: 0x6b7178,
    quote_text: 0xa8adb5,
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
    pub(crate) quote_text: Color,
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
        quote_text: pick(|p| p.quote_text),
        code_bg: pick(|p| p.code_bg),
        // 分割线亮色 1px #1f232926(alpha 0x26 ≈ 0.15);暗色纯 #3a3f45。
        divider: if is_dark {
            pick(|p| p.divider)
        } else {
            pick(|p| p.divider).alpha(0.15)
        },
    }
}

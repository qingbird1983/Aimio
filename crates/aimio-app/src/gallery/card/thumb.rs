//! 卡内缩略(§4):文档卡白纸、标题、估宽截断。
//!
//! 正文缩略内容自 Phase-7 起由 `gallery/thumbnail.rs` 以同管线矢量微缩绘制
//! (元素树叠在纸面缩略区),本文件只保留纸张/标题等 canvas 绘制。

use cpui::{Color, Font, Painter, Rect};

use super::super::data::Card;
use super::folder::paint_soft_shadow;
use super::{CARD_RADIUS, DOCUMENT_RISE, card_rect};

/// 文档纸 + 标题 + 正文缩略(accent 悬停边框 + 轻微上浮/柔和阴影;§4)。
pub(super) fn paint_document(p: &mut Painter<'_>, card: &Card, flap: f32) {
    let (paper, edge, accent, ink, dark) = {
        let theme = p.theme();
        (
            theme.surface,
            theme.border,
            theme.accent,
            theme.foreground,
            theme.is_dark(),
        )
    };
    // 悬停整纸上浮(§4);阴影按圆角纸形自绘,元素矩形 shadow 会从四角露出方角。
    let mut rect = card_rect(p);
    rect.y -= DOCUMENT_RISE * flap;
    let shadow = if dark { 0.35 } else { 0.12 };
    paint_soft_shadow(p, rect, 0., shadow * flap);
    // 悬停边框染上 accent(α 终值 0.65,平滑过渡;§4;alpha clamp 防过冲越界)。
    let frame = if flap > 0.01 {
        accent.alpha((0.15 + 0.5 * flap).clamp(0., 1.))
    } else {
        edge
    };
    sheet(p, rect, CARD_RADIUS, paper, frame);

    let title_font = Font::ui(15.);
    let title = clamp_text(p, title_font, &card.name, rect.w - 32.);
    p.text(title_font, (rect.x + 16., rect.y + 16.), title, ink);
}

/// 白纸:1px 边 + 内缩纸面(叠纸的边因此可见)。
pub(super) fn sheet(p: &mut Painter<'_>, rect: Rect, radius: f32, fill: Color, edge: Color) {
    p.rounded(rect, radius, edge);
    p.rounded(rect.inset(1., 1.), (radius - 1.).max(0.), fill);
}

/// 按估算宽度截断,结尾加省略号。
///
/// 不用 `measure`:中文字面走系统回退字体,测量值比实际窄,按它截会压出纸边。
pub(super) fn clamp_text(_p: &Painter<'_>, font: Font, text: &str, width: f32) -> String {
    let limit = (width - 8.).max(12.);
    let mut out = String::new();
    let mut used = 0.0;
    for ch in text.chars() {
        // 中日韩与全角字符按 1em 估,其余按 0.56em(与界面字体接近)。
        let step = if ch.is_ascii() {
            font.size * 0.56
        } else {
            font.size
        };
        if used + step > limit {
            out.push('…');
            break;
        }
        used += step;
        out.push(ch);
    }
    out.trim_end().to_owned()
}

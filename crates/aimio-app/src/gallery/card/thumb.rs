//! 卡内缩略(§4):文档卡白纸、文本缩略行、估宽截断。

use cpui::{Color, Font, Painter, Rect};

use super::super::data::{LineKind, PreviewLine};
use super::card_rect;
use super::folder::paint_soft_shadow;
use super::{CARD_RADIUS, Card, DOCUMENT_RISE};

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

    draw_preview(
        p,
        &card.lines,
        Rect::new(rect.x + 16., rect.y + 42., rect.w - 32., rect.h - 56.),
        9.,
    );
}

/// 在纸上按块类型铺缩略行:标题加重、列表带点、引用带竖线、代码带底。
pub(super) fn draw_preview(p: &mut Painter<'_>, lines: &[PreviewLine], area: Rect, size: f32) {
    let (ink, muted, wash) = {
        let theme = p.theme();
        (theme.foreground, theme.muted_foreground, theme.muted)
    };
    let (x, width, bottom) = (area.x, area.w, area.y + area.h);
    let mut y = area.y;
    for (index, line) in lines.iter().enumerate() {
        let (font, color, indent, rise) = match line.kind {
            // 第一行常是文档标题:比正文大一号,与文件名区分。
            LineKind::Heading if index == 0 => (Font::ui(size + 3.).bold(), ink, 0., 3.),
            LineKind::Heading => (Font::ui(size + 1.5).bold(), ink, 0., 2.),
            LineKind::Bullet => (Font::ui(size), ink, 7., 0.),
            LineKind::Quote => (Font::ui(size), muted, 7., 0.),
            LineKind::Code => (Font::mono(size), ink, 4., 0.),
            LineKind::Text => (Font::ui(size), ink, 0., 0.),
        };
        let stride = size * 1.5 + rise;
        if y + stride > bottom {
            break;
        }
        match line.kind {
            LineKind::Bullet => {
                p.rounded(Rect::new(x + 2., y + size * 0.45, 2.4, 2.4), 1.2, muted);
            }
            LineKind::Quote => {
                p.rect(
                    Rect::new(x, y + 1., 1.5, (stride - 4.).max(2.)),
                    muted.alpha(0.6),
                );
            }
            LineKind::Code => {
                p.rounded(Rect::new(x - 2., y - 1., width + 4., stride - 1.), 2., wash);
            }
            _ => {}
        }
        let text = clamp_text(p, font, &line.text, width - indent);
        p.text(font, (x + indent, y), text, color);
        y += stride;
    }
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

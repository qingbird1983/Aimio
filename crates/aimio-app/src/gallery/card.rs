//! 宫格卡片绘制(canvas 全自绘:文件夹造型 / 文档纸 + 排版缩略)。
//!
//! 布局只负责给尺寸(见 `gallery::render` 的网格几何),这里按实际宽高等比画;
//! 悬停动效 = 外层 `ui.animate` 的 0..1 值驱动抬升 / 阴影 / 纸张张开。

use cpui::{Color, Font, Painter, Rect, Sizing, Ui};

use super::{CARD_RADIUS, Card, HOVER_LIFT, LineKind, PreviewLine};
// ===== 卡片渲染 =====

/// 一张卡片:悬停上浮 2px(动画),文件卡带阴影;内容 canvas 全自绘。
pub(super) fn card_view(ui: &mut Ui<'_>, card: &Card, width: f32, height: f32) -> cpui::Response {
    let shadow = ui.theme().shadow;
    let hovered = ui.local_mut(("gallery-hover", &card.path), || false, |state| *state);
    let lift = ui.animate(
        ("gallery-lift", &card.path),
        if hovered { 1.0 } else { 0.0 },
    );
    let (hit, _) = ui
        .column()
        .w(width)
        .h(height)
        .offset(0., -HOVER_LIFT * lift)
        .when(!card.dir, |column| {
            column.shadow(16. * lift, 5. * lift, shadow.alpha(0.05 + 0.45 * lift))
        })
        .children_with_response(|ui| {
            ui.canvas(Sizing::FILL, Sizing::FILL)
                .aria_role(cpui::accesskit::Role::Button)
                .aria_label(card.name.clone())
                .paint(|p| {
                    if card.dir {
                        paint_folder(p, card, lift);
                    } else {
                        paint_document(p, card, lift);
                    }
                })
        });
    ui.local_mut(
        ("gallery-hover", &card.path),
        || false,
        |state| *state = hit.hovered(),
    );
    hit
}

/// 文件夹场景的两档色:背板 + 纸面。
///
/// 亮色是浅灰背板 + 白纸;暗色反过来(纸比背板亮一档),否则纸会陷进背板。
fn folder_colors(theme: &cpui::Theme) -> (Color, Color, Color) {
    if theme.is_dark() {
        (theme.surface, theme.secondary, theme.foreground.alpha(0.14))
    } else {
        (theme.border, theme.surface, theme.border.alpha(0.9))
    }
}

/// 文件夹:顶部标签 + 灰背板 + 三张叠纸 + 底部名称 / 项数(原版造型)。
fn paint_folder(p: &mut Painter<'_>, card: &Card, lift: f32) {
    let ((back, paper, edge), (ink, muted)) = {
        let theme = p.theme();
        (
            folder_colors(theme),
            (theme.foreground, theme.muted_foreground),
        )
    };
    let (w, h) = p.size();
    let tab_h = (h * 0.072).clamp(18., 24.);
    let tab_w = w * 0.40;
    // 背板 + 标签(标签底边直角,与背板拼成文件夹轮廓)。
    p.rounded(Rect::new(0., tab_h, w, h - tab_h), CARD_RADIUS, back);
    p.rounded(
        Rect::new(0., 0., tab_w, tab_h + 6.),
        [10., 10., 0., 0.],
        back,
    );
    // 悬停时背板压一层极淡的墨色,纸张上浮并略微张开(文件夹"打开"的暗示)。
    if lift > 0.01 {
        p.rounded(
            Rect::new(0., tab_h, w, h - tab_h),
            CARD_RADIUS,
            ink.alpha(0.05 * lift),
        );
    }
    let rise = 6. * lift;
    let pw = w * (0.85 + 0.02 * lift);
    let ph = h * (0.68 + 0.02 * lift);
    let px = (w - pw) / 2.;
    let py = h * 0.17 - rise;
    // 后两张只露边(朝右上错开,与原版叠纸一致)。
    for (dx, dy) in [(5., -5.), (2.5, -2.5)] {
        sheet(p, Rect::new(px + dx, py + dy, pw, ph), 6., paper, edge);
    }
    let front = Rect::new(px, py, pw, ph);
    // 纸下淡影,让叠纸离开背板。
    p.rounded(
        Rect::new(front.x - 1., front.y + 1., front.w + 2., front.h + 2.),
        7.,
        ink.alpha(0.10),
    );
    sheet(p, front, 6., paper, edge);

    let pad = 9.;
    draw_preview(
        p,
        &card.lines,
        Rect::new(
            front.x + pad,
            front.y + 9.,
            front.w - pad * 2.,
            front.h - 17.,
        ),
        8.,
    );

    let name_font = Font::ui(15.);
    let count_font = Font::ui(12.);
    let name = clamp_text(p, name_font, &card.name, w - 32.);
    p.text(name_font, (16., h - 48.), name, ink);
    p.text(
        count_font,
        (16., h - 27.),
        format!("{} 项", card.count),
        muted,
    );
}

/// 文档卡:白纸 + 标题 + 正文缩略行。
fn paint_document(p: &mut Painter<'_>, card: &Card, lift: f32) {
    let (paper, edge, accent, ink) = {
        let theme = p.theme();
        (
            folder_colors(theme).1,
            folder_colors(theme).2,
            theme.accent,
            theme.foreground,
        )
    };
    let (w, h) = p.size();
    // 悬停边框染上 accent(alpha 平滑过渡)。
    let frame = if lift > 0.01 {
        accent.alpha(0.45 * lift + 0.15)
    } else {
        edge
    };
    sheet(p, Rect::new(0., 0., w, h), CARD_RADIUS, paper, frame);

    let title_font = Font::ui(15.);
    let title = clamp_text(p, title_font, &card.name, w - 32.);
    p.text(title_font, (16., 16.), title, ink);

    draw_preview(p, &card.lines, Rect::new(16., 42., w - 32., h - 56.), 9.);
}

/// 在纸上按块类型铺缩略行:标题加重、列表带点、引用带竖线、代码带底。
fn draw_preview(p: &mut Painter<'_>, lines: &[PreviewLine], area: Rect, size: f32) {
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
fn sheet(p: &mut Painter<'_>, rect: Rect, radius: f32, fill: Color, edge: Color) {
    p.rounded(rect, radius, edge);
    p.rounded(rect.inset(1., 1.), (radius - 1.).max(0.), fill);
}

/// 按估算宽度截断,结尾加省略号。
///
/// 不用 `measure`:中文字面走系统回退字体,测量值比实际窄,按它截会压出纸边。
fn clamp_text(_p: &Painter<'_>, font: Font, text: &str, width: f32) -> String {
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

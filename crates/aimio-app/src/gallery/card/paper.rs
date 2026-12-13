//! 文档堆的纸张绘制(§3):姿态表、旋转纸面、前层缩略、背层草图条。

use std::hash::{Hash, Hasher};

use cpui::{Color, FillRule, Font, Painter, Rect};

use super::thumb::{clamp_text, draw_preview};
use super::{super::data::FolderDoc, Card};

/// 文件夹卡里的纸:0.8 卡宽 × 0.64 卡高、圆角 10、起始 x 偏移 0.10 卡宽(§3.2)。
pub(super) const PAPER_W: f32 = 0.80;
pub(super) const PAPER_H: f32 = 0.64;
pub(super) const PAPER_X: f32 = 0.10;
pub(super) const PAPER_RADIUS: f32 = 10.;

/// 纸张姿态(层 0 = 前;`[rest, hover 增量]`:dx×w、top×h、旋转°;§3.2)。
///
/// plinth 增量式让中 / 后层悬停时**更斜**(中 4.5° / 后 −5.5°),散开感强于原版绝对式
/// (差异裁决见 gallery-cards §11)。
pub(super) const PAPER_POSE: [[(f32, f32, f32); 2]; 3] = [
    // 前:rest (0.000, 0.160, 0.0°),hover 增量 (0.000, −0.070, 0.0°)
    [(0.000, 0.160, 0.0), (0.000, -0.070, 0.0)],
    // 中:rest (0.030, 0.135, +2.5°),hover 增量 (+0.030, −0.055, +2.0°)
    [(0.030, 0.135, 2.5), (0.030, -0.055, 2.0)],
    // 后:rest (−0.035, 0.115, −3.0°),hover 增量 (−0.030, −0.050, −2.5°)
    [(-0.035, 0.115, -3.0), (-0.030, -0.050, -2.5)],
];

/// 一张纸:阴影(非旋转矩形,blur 10 / offset 3 的两层近似)+ 旋转圆角纸面
/// + 前层标题与文本缩略 / 背层手绘草图条(§3.2、§3.3)。
pub(super) fn paint_paper(
    p: &mut Painter<'_>,
    card: &Card,
    doc: &FolderDoc,
    rect: Rect,
    tilt: f32,
    front: bool,
) {
    let (paper, ink, muted) = {
        let theme = p.theme();
        (theme.surface, theme.foreground, theme.muted_foreground)
    };
    let dark = p.theme().is_dark();

    // 阴影:blur 10 / offset 3(§3.3);模糊矩形不随纸旋转(2.5° 内视觉无差)。
    let alpha = if dark { 0.30 } else { 0.07 };
    for (grow, weight) in [(4., 0.4), (1.5, 0.6)] {
        let base = rect.inset(-grow, -grow);
        p.rounded(
            Rect::new(base.x, base.y + 3., base.w, base.h),
            PAPER_RADIUS + grow,
            Color::hex(0).alpha(alpha * weight),
        );
    }
    // 边:外扩 0.5px 的旋转轮廓(hairline,ink α0.08)+ 本体纸面(§3.3)。
    p.fill_path(
        &rounded_polygon(rect.inset(-0.5, -0.5), PAPER_RADIUS + 0.5, tilt),
        FillRule::NonZero,
        ink.alpha(0.08),
    );
    p.fill_path(
        &rounded_polygon(rect, PAPER_RADIUS, tilt),
        FillRule::NonZero,
        paper,
    );

    if front {
        // 前层(最新文档):标题 file_stem 12 bold + 正文文本缩略(pad 12;初版降级,
        // Q-074 排版微缩后原位替换)。前纸恒不倾斜(tilt = 0),内容直接铺。
        let pad = 12.;
        let title_font = Font::ui(12.).bold();
        let title = clamp_text(p, title_font, &doc.title, rect.w - pad * 2.);
        p.text(title_font, (rect.x + pad, rect.y + pad), title, ink);
        let body_y = rect.y + pad + 16. + 8.;
        draw_preview(
            p,
            &card.lines,
            Rect::new(
                rect.x + pad,
                body_y,
                rect.w - pad * 2.,
                rect.bottom() - body_y,
            ),
            9.,
        );
    } else {
        // 背层:手绘草图条(xorshift 种子 = 路径哈希;§3.3)。条不随纸旋转(≤3° 不可辨),
        // 但内缩 14px 避免条角在旋转后露出纸边。
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        doc.path.hash(&mut hasher);
        paint_sketch(p, rect.inset(14., 14.), hasher.finish(), ink, muted);
    }
}

/// 背层纸的手绘草图:标题条 4px(α0.55)+ 正文条 3px 步长 8.5(α0.10),宽度随机(§3.3)。
fn paint_sketch(p: &mut Painter<'_>, rect: Rect, seed: u64, ink: Color, muted: Color) {
    if rect.w <= 24. || rect.h <= 24. {
        return;
    }
    let mut rng = seed | 1;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng % 1000) as f32 / 1000.
    };
    let full = rect.w;
    // 标题条:长 42%~72%,高 4,圆角 2。
    let title_len = full * (0.42 + 0.3 * next());
    p.rounded(
        Rect::new(rect.x, rect.y + 14., title_len, 4.),
        2.,
        ink.alpha(0.55),
    );
    // 正文条:从 y+30 起步长 8.5;20% 概率短条,否则 72%~100% 宽,画到底部 -14 为止。
    let mut y = rect.y + 30.;
    while y + 3. <= rect.bottom() - 14. {
        let len = if next() < 0.2 {
            full * (0.3 + 0.3 * next())
        } else {
            full * (0.72 + 0.28 * next())
        };
        p.rounded(Rect::new(rect.x, y, len, 3.), 1.5, muted.alpha(0.10));
        y += 8.5;
    }
}

/// 旋转圆角矩形的采样轮廓(每角 7 点、绕中心转 `tilt` 度;fill_path 折线,§3.3)。
fn rounded_polygon(rect: Rect, radius: f32, tilt: f32) -> cpui::Path {
    let r = radius.min(rect.w * 0.5).min(rect.h * 0.5);
    let (cx, cy) = (rect.x + rect.w / 2., rect.y + rect.h / 2.);
    let (sin, cos) = tilt.to_radians().sin_cos();
    // 屏幕坐标 y 向下:右上角弧从顶(-90°)到右(0°),顺时针四角。
    let corners = [
        (rect.right() - r, rect.y + r, -90.0),
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.x + r, rect.bottom() - r, 90.0),
        (rect.x + r, rect.y + r, 180.0),
    ];
    let mut path = cpui::Path::new();
    for (ccx, ccy, start) in corners {
        for step in 0..=6 {
            let angle = (start + step as f32 * 15.0).to_radians();
            let (px, py) = (ccx + r * angle.cos(), ccy + r * angle.sin());
            let (dx, dy) = (px - cx, py - cy);
            let point = (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
            if path.is_empty() {
                path.move_to(point.0, point.1);
            } else {
                path.line_to(point.0, point.1);
            }
        }
    }
    path.close();
    path
}

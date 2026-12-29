//! 按钮族的图标墨色公式与自绘字形（icon-system §2/§3.2 白名单的唯一实现；
//! 自 `ui/buttons.rs` 外移守 600 行上限）：
//! - 墨色三态：静息浅灰 → 悬停加深为前景；禁用恒静息半透明。
//! - 自绘字形：官方图标达不到精修要求的四枚（More 三点 / 锁两态 / 侧栏开关 / 刷新）。

use cpui::{Color, Painter, Rect, Theme};

/// 按钮族悬停/按压底色（icon-system §2：前景 6% / 10% 叠加，全族统一）。
pub(crate) const HOVER_BG: f32 = 0.06;
pub(crate) const ACTIVE_BG: f32 = 0.10;

/// 图标三态墨色（icon-system §2）：静息浅灰、悬停加深为前景；禁用恒静息色半透明。
/// `hovered` 只在按钮族实现内部取（`p.response().hovered()`；cpui 容器 `.hover()`
/// 改不了图标色），调用处禁止散写该分支。
pub(crate) fn button_ink(theme: &Theme, hovered: bool, enabled: bool) -> Color {
    let mut ink = if hovered && enabled {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    if !enabled {
        ink = ink.alpha(theme.disabled_opacity);
    }
    ink
}

/// 卡片悬停钮的图标墨色：图标画布被动（`pointer_events_none`，点击必须穿透到按钮），
/// 自身 `response().hovered()` 恒假——由指针几何判定：以居中的图标画布 rect 外推出
/// 按钮盒，指针在盒内即悬停（与容器 `.hover()` 同用上帧几何，同帧同变）。
pub(crate) fn hover_button_ink(
    p: &Painter<'_>,
    pointer: Option<(f32, f32)>,
    box_size: f32,
) -> Color {
    let rect = p.response().rect();
    let box_rect = Rect::new(
        rect.x + (rect.w - box_size) / 2.0,
        rect.y + (rect.h - box_size) / 2.0,
        box_size,
        box_size,
    );
    let hovered = pointer.is_some_and(|(x, y)| box_rect.contains(x, y));
    button_ink(p.theme(), hovered, true)
}

/// 自绘刷新图标（24 网格同官方 Refresh：315° 圆弧 + 箭头），按 `spin`×2π 绕中心旋转。
pub(crate) fn paint_refresh(p: &mut Painter<'_>, spin: f32, color: Color, icon_size: f32) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = icon_size / 24.0;
    let angle = spin.clamp(0., 1.) * std::f32::consts::TAU;
    let (sin, cos) = angle.sin_cos();
    let at = |x: f32, y: f32| {
        let (dx, dy) = (x - 12.0, y - 12.0);
        (
            cx + (dx * cos - dy * sin) * u,
            cy + (dx * sin + dy * cos) * u,
        )
    };
    let width = (2.0 * u).max(1.1);
    let style = cpui::StrokeStyle::new(width)
        .cap(cpui::LineCap::Round)
        .join(cpui::LineJoin::Round);
    // 315° 弧随角度整体平移起止角（0 指向右，y 向下，角度增大为顺时针）。
    let mut arc = cpui::Path::new();
    arc.arc((cx, cy), 8.0 * u, angle, angle + 315.0_f32.to_radians());
    p.stroke_path(&arc, style, color);
    // 箭头（官方 Refresh 坐标旋转后）：(17.657,6.343)→(20,8.4)→(20,4.036)，(20,8.4)→(15.636,8.4)。
    let (x1, y1) = at(17.657, 6.343);
    let (x2, y2) = at(20.0, 8.4);
    let (x3, y3) = at(20.0, 4.036);
    let (x4, y4) = at(15.636, 8.4);
    let mut head = cpui::Path::new();
    head.move_to(x1, y1).line_to(x2, y2).line_to(x3, y3);
    p.stroke_path(&head, style, color);
    p.line((x2, y2), (x4, y4), width, color);
}

/// 自绘锁图标（24 网格）：锁体圆角矩形 + 锁梁半圆；解锁时锁梁在右上提前收尾
/// （缺口上沿抬高、不再垂到右腿根部），两态外接墨迹宽高完全一致。
pub(crate) fn paint_lock(p: &mut Painter<'_>, locked: bool, color: Color, icon_size: f32) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = icon_size / 24.0;
    let at = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let stroke = 2.0 * u;
    let style = cpui::StrokeStyle::new(stroke)
        .cap(cpui::LineCap::Round)
        .join(cpui::LineJoin::Round);
    // 锁体：x 5..19、y 11..20、圆角 2。
    let (l, t, r, b) = (5.0, 11.0, 19.0, 20.0);
    let radius = 2.0;
    let (pl, pt) = at(l, t);
    let (pr, pb) = at(r, b);
    let rr = radius * u;
    let mut body = cpui::Path::new();
    body.move_to(pl + rr, pt)
        .line_to(pr - rr, pt)
        .quad_to(pr, pt, pr, pt + rr)
        .line_to(pr, pb - rr)
        .quad_to(pr, pb, pr - rr, pb)
        .line_to(pl + rr, pb)
        .quad_to(pl, pb, pl, pb - rr)
        .line_to(pl, pt + rr)
        .quad_to(pl, pt, pl + rr, pt)
        .close();
    p.stroke_path(&body, style, color);
    // 锁梁：左腿 (8,11)→(8,8)，上半圆到 (16,8)；锁住再接右腿到 (16,11)，
    // 解锁在右上 315° 处提前收尾，让右侧缺口从弧顶附近一直开到锁体顶。
    let (sx, sy) = at(8.0, 11.0);
    let (tx, ty) = at(8.0, 8.0);
    let (arc_cx, arc_cy) = at(12.0, 8.0);
    let arc_end = if locked {
        std::f32::consts::TAU
    } else {
        std::f32::consts::PI * 1.75
    };
    let mut shackle = cpui::Path::new();
    shackle.move_to(sx, sy).line_to(tx, ty).arc(
        (arc_cx, arc_cy),
        4.0 * u,
        std::f32::consts::PI,
        arc_end,
    );
    if locked {
        let (rx, ry) = at(16.0, 11.0);
        shackle.line_to(rx, ry);
    }
    p.stroke_path(&shackle, style, color);
}

/// 「更多」三点：官方 More 在 13~15px 图标下点半径不足 1px，这里按盒尺寸自绘
/// （24 网格 x = 5/12/19、半径 1.5，半径下限 1.1；自绘白名单唯一实现，icon-system §3.2）。
pub(crate) fn paint_more(p: &mut Painter<'_>, w: f32, h: f32, icon_size: f32, ink: Color) {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let gap = icon_size * 7.0 / 24.0;
    let radius = (icon_size * 1.5 / 24.0).max(1.1);
    for dx in [-gap, 0.0, gap] {
        p.rounded(
            Rect::new(cx + dx - radius, cy - radius, radius * 2.0, radius * 2.0),
            radius,
            ink,
        );
    }
}

/// 侧栏开关图标：圆角矩形框（16×16 正方，24 网格 y 4..20）+ 框内左侧竖线 + 方向三角，
/// 两态共用圆心（Q-236：16×14 压扁比例改 16×16，与相邻图标比例协调）。
pub(crate) fn paint_sidebar_toggle(p: &mut Painter<'_>, collapsed: bool, color: Color) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = crate::ui::tokens::nav_icon_slot(p.theme()) / 24.0;
    let at = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let (half_w, half_h) = (8.0 * u, 8.0 * u);
    let radius = 2.0 * u;
    let (l, t, r, b) = (cx - half_w, cy - half_h, cx + half_w, cy + half_h);
    let mut outline = cpui::Path::new();
    outline
        .move_to(l + radius, t)
        .line_to(r - radius, t)
        .quad_to(r, t, r, t + radius)
        .line_to(r, b - radius)
        .quad_to(r, b, r - radius, b)
        .line_to(l + radius, b)
        .quad_to(l, b, l, b - radius)
        .line_to(l, t + radius)
        .quad_to(l, t, l + radius, t)
        .close();
    p.stroke_path(
        &outline,
        cpui::StrokeStyle::new(1.25)
            .cap(cpui::LineCap::Round)
            .join(cpui::LineJoin::Round),
        color,
    );
    // 框内左侧竖线（侧栏边界，x = 9/24）；两态不动，与外框等高（y 4..20）。
    let (sx, sy0) = at(9.0, 4.0);
    let (_, sy1) = at(9.0, 20.0);
    p.line((sx, sy0), (sx, sy1), 1.25, color);
    // 三角：展开朝左（尖 12.5 / 底 16.5），收起朝右（尖 17.5 / 底 13.5）。
    let (tip_x, base_x) = if collapsed {
        (17.5, 13.5)
    } else {
        (12.5, 16.5)
    };
    let (tx, ty) = at(tip_x, 12.0);
    let (bx, by0) = at(base_x, 9.0);
    let (_, by1) = at(base_x, 15.0);
    let mut arrow = cpui::Path::new();
    arrow
        .move_to(bx, by0)
        .line_to(tx, ty)
        .line_to(bx, by1)
        .close();
    p.fill_path(&arrow, cpui::FillRule::NonZero, color);
}

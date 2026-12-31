//! 文件夹卡的形状绘制(§2):背板/tab 贝塞尔/口袋/软阴影/底部文字。
//!
//! 数值规格唯一来源 = [gallery-cards.md](docs/design/ui/gallery-cards.md);
//! 姿态(`FolderPose`)由 `card.rs` 的弹簧组驱动(§5)。

use cpui::{Color, ColorStop, FillRule, Font, GradientShape, Painter, Rect, StrokeStyle};

use super::paper::{PAPER_H, PAPER_POSE, PAPER_W, PAPER_X, paint_paper};
use super::thumb::clamp_text;
use super::{Card, DIP_PRESS, HOVER_RISE, card_rect};

/// 文件夹卡姿态(§2、§3、§5):盖 / 纸堆 / 口袋 / 按压的进度集(card.rs 弹簧组驱动)。
pub(super) struct FolderPose {
    pub(super) flap: f32,
    pub(super) papers: [f32; 3],
    pub(super) dip: f32,
}

/// 文件夹轮廓(背板 / 口袋共用;§2.1)。
///
/// `left` / `right` = 左右肩高度,`inset` = 左右内缩(负值外扩),`step` = 中弧转折的
/// 水平位置,`controls` = 中弧 S 曲线的四个锚点(×u 缩放);肩部圆角半径
/// `r = min(18, 12%w, 12%h)`,曲线直接用原生贝塞尔(路径闭合)。
fn folder_outline(
    rect: Rect,
    left: f32,
    right: f32,
    inset: f32,
    step: f32,
    controls: [f32; 4],
) -> cpui::Path {
    let (x0, y0, w, h) = (rect.x, rect.y, rect.w, rect.h);
    let r = 18.0_f32.min(w * 0.12).min(h * 0.12);
    let unit = (w / 190.0).min(1.0);
    let [from, c1, c2, to] = controls.map(|v| step + v * unit);
    let mut path = cpui::Path::new();
    path.move_to(x0 + inset, y0 + left + r)
        .quad_to(x0 + inset, y0 + left, x0 + inset + r, y0 + left)
        .line_to(x0 + from, y0 + left)
        .cubic_to(x0 + c1, y0 + left, x0 + c2, y0 + right, x0 + to, y0 + right)
        .line_to(x0 + w - inset - r, y0 + right)
        .quad_to(x0 + w - inset, y0 + right, x0 + w - inset, y0 + right + r)
        .line_to(x0 + w, y0 + h - r)
        .quad_to(x0 + w, y0 + h, x0 + w - r, y0 + h)
        .line_to(x0 + r, y0 + h)
        .quad_to(x0, y0 + h, x0, y0 + h - r)
        .close();
    path
}

/// 上缘段(左肩圆角 + 中弧 + 右肩圆角,到右肩末端为止):口袋顶部高光的描边路径(§2.3)。
#[allow(clippy::too_many_arguments)]
fn folder_top_edge(
    rect: Rect,
    left: f32,
    right: f32,
    inset: f32,
    step: f32,
    controls: [f32; 4],
) -> cpui::Path {
    let (x0, y0, w, _) = (rect.x, rect.y, rect.w, rect.h);
    let r = 18.0_f32.min(w * 0.12).min(rect.h * 0.12);
    let unit = (w / 190.0).min(1.0);
    let [from, c1, c2, to] = controls.map(|v| step + v * unit);
    let mut path = cpui::Path::new();
    path.move_to(x0 + inset, y0 + left + r)
        .quad_to(x0 + inset, y0 + left, x0 + inset + r, y0 + left)
        .line_to(x0 + from, y0 + left)
        .cubic_to(x0 + c1, y0 + left, x0 + c2, y0 + right, x0 + to, y0 + right)
        .line_to(x0 + w - inset - r, y0 + right)
        .quad_to(x0 + w - inset, y0 + right, x0 + w - inset, y0 + right + r);
    path
}

/// 口袋下方的柔和投影:两层渐隐矩形近似 plinth 的 blur 18 真实模糊
/// (canvas 无阴影原语;外层大而淡、内层小而深,观感对照 briefs/222 校准)。
pub(super) fn paint_soft_shadow(p: &mut Painter<'_>, rect: Rect, top: f32, alpha: f32) {
    if alpha <= 0.001 {
        return;
    }
    let base = Rect::new(
        rect.x + 6.,
        rect.y + top + 10.,
        rect.w - 12.,
        rect.bottom() - (rect.y + top + 10.),
    );
    for (grow, weight) in [(5., 0.35), (2., 0.65)] {
        p.rounded(
            Rect::new(
                base.x - grow,
                base.y - grow,
                base.w + grow * 2.,
                base.h + grow * 2.,
            ),
            18. + grow,
            Color::hex(0).alpha(alpha * weight),
        );
    }
}

/// 暗色玻璃基色:原版 Aimio 独立于纸色的浅一档深灰(#2C2C2E);亮色取 surface。
const GLASS_DARK: u32 = 0x2c2c2e;

/// 整卡上浮(plinth pose.lift = −5×flap + 3×dip):背板 / 纸堆 / 口袋 / 阴影 / 文字一起动。
fn folder_rect(p: &Painter<'_>, pose: &FolderPose) -> Rect {
    let card = card_rect(p);
    Rect::new(
        card.x,
        card.y - HOVER_RISE * pose.flap + DIP_PRESS * pose.dip,
        card.w,
        card.h,
    )
}

/// 文件夹底层:灰盖 + 文档堆(从后往前)。缩略内容与口袋画在它之上(见 `paint_folder_front`)。
pub(super) fn paint_folder_base(p: &mut Painter<'_>, card: &Card, pose: &FolderPose) {
    let ink = p.theme().foreground;
    let rect = folder_rect(p, pose);

    // 灰盖(§2.2):左上 40% 宽 tab 凸台,右段顶边下沉 6% 卡高;垂直渐变。
    let back = folder_outline(
        rect,
        0.,
        0.06 * rect.h,
        0.,
        0.4 * rect.w,
        [-22., -6., -2., 14.],
    );
    p.fill_path_gradient(
        &back,
        FillRule::NonZero,
        GradientShape::Linear(180.),
        &[
            ColorStop::new(ink.alpha(0.11), 0.),
            ColorStop::new(ink.alpha(0.07), 1.),
        ],
        rect,
    );

    // 文档堆(§3):从后往前,各层按各自弹簧进度插值(dx / top / 旋转)。层数由直接 .md 数
    // 决定；只有前层取前纸，背层不读文档。
    for i in (0..(card.layers.min(3) as usize)).rev() {
        let [rest, rise] = PAPER_POSE[i];
        let progress = pose.papers[i];
        let dx = (rest.0 + rise.0 * progress) * rect.w;
        let top = rest.1 + rise.1 * progress;
        let tilt = rest.2 + rise.2 * progress;
        let sheet = Rect::new(
            rect.x + PAPER_X * rect.w + dx,
            rect.y + top * rect.h,
            PAPER_W * rect.w,
            PAPER_H * rect.h,
        );
        paint_paper(p, card, sheet, tilt, i);
    }
}

/// 文件夹上层:口袋阴影 → 白口袋(双层渐变 + 描边 + 高光)→ 底部名称 / 计数(§2、§3)。
/// 画在缩略内容之后:半透明口袋盖住纸面内容,上端透出内容、向下渐实(§2.3)。
///
/// 悬停(§5):整卡上浮 5px、口袋下沉 3%h 并外扩 3px、三张纸各自弹簧错峰跟上;
/// 按下(§5.2)时 dip 把整叠下压并加深口袋下沉。
pub(super) fn paint_folder_front(p: &mut Painter<'_>, card: &Card, pose: &FolderPose) {
    let (popup, ink, muted, dark) = {
        let theme = p.theme();
        (
            theme.surface,
            theme.foreground,
            theme.muted_foreground,
            theme.is_dark(),
        )
    };
    let rect = folder_rect(p, pose);

    // 口袋(§2.3):左肩 49%h / 右肩 54%h;悬停下沉 3%h、左右外扩 3px;按下再沉 5%h×dip。
    let lean = 0.03 * rect.h * pose.flap + 0.05 * rect.h * pose.dip;
    let inset = -3. * pose.flap;
    let (left_shoulder, right_shoulder) = (0.49 * rect.h + lean, 0.54 * rect.h + lean);
    let front = folder_outline(
        rect,
        left_shoulder,
        right_shoulder,
        inset,
        0.44 * rect.w,
        [-16., 6., 6., 26.],
    );

    let shadow_lift = pose.flap * 1.25;
    paint_soft_shadow(
        p,
        rect,
        right_shoulder,
        if dark {
            0.35
        } else {
            0.06 + 0.04 * shadow_lift
        },
    );

    // 口袋本体:双层渐变(玻璃基色 78%→97%@42% 高 + ink 微调 1.2%→3.5%)+ 整圈 1px 描边。
    // 玻璃基色:亮色取 surface(与纸同色,靠下方内容透出显透明);暗色取独立浅一档
    // #2C2C2E(原版口径)——暗色纸同为 surface,同色叠同色会变成实色。
    let face = if dark { Color::hex(GLASS_DARK) } else { popup };
    let front_area = Rect::new(
        rect.x,
        rect.y + left_shoulder,
        rect.w,
        rect.h - left_shoulder,
    );
    p.fill_path_gradient(
        &front,
        FillRule::NonZero,
        GradientShape::Linear(180.),
        &[
            ColorStop::new(face.alpha(0.78), 0.),
            ColorStop::new(face.alpha(0.97), 0.42),
        ],
        front_area,
    );
    p.fill_path_gradient(
        &front,
        FillRule::NonZero,
        GradientShape::Linear(180.),
        &[
            ColorStop::new(ink.alpha(0.012), 0.),
            ColorStop::new(ink.alpha(0.035), 1.),
        ],
        front_area,
    );
    p.stroke_path(&front, StrokeStyle::new(1.0), ink.alpha(0.07));

    // 顶部高光:只描上缘段 1.5px(左肩 + 中弧 + 右肩);亮色随 flap 提亮(§2.3)。
    // alpha 处 clamp 是 plinth 口径(pose.flap 本身不 clamp,过冲留给姿态)。
    let top_edge = folder_top_edge(
        rect,
        left_shoulder,
        right_shoulder,
        inset,
        0.44 * rect.w,
        [-16., 6., 6., 26.],
    );
    p.stroke_path(
        &top_edge,
        StrokeStyle::new(1.5),
        Color::hex(0xffffff).alpha(if dark {
            0.18
        } else {
            0.85 + 0.15 * pose.flap.clamp(0., 1.)
        }),
    );

    // 名称 / 计数(§2.4):卡宽 >160 时右侧预留 72px 给悬停按钮。
    let name_width = (if rect.w > 160. {
        rect.w - 88.
    } else {
        rect.w - 32.
    })
    .max(24.);
    // 与文档卡标题同字体、同字重（常规 400；2026-12-16 所有者修订）。
    let name_font = Font::ui(15.);
    let name = clamp_text(p, name_font, &card.name, name_width);
    p.text(name_font, (rect.x + 16., rect.bottom() - 46.), name, ink);
    p.text(
        Font::ui(12.),
        (rect.x + 16., rect.bottom() - 25.),
        &card.count_label,
        muted,
    );
}

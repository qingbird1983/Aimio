//! 锚定输入浮层统一宿主（Q-201-A）：链接编辑、Callout 头部、代码语言三条编辑辅助面板共用。
//!
//! 宿主只负责承载与协议：不占正文流、锚定与窗口避让、全屏透明遮罩接住外点、Esc 关闭、
//! 入场淡入；字段、校验、提交/取消、事务与一步撤销仍由各面板自己持有。
//! 口径见 `docs/design/ui/component-standards.md` §5 与
//! `docs/design/plans/q-201-unified-overlay-host.md`。

use cpui::{Align, Key, Place, Rect, Side, Sizing, Style, Ui};

use crate::ui::motion;

/// 宿主承载的锚定输入浮层；身份即入场动效键（每类面板一个，互不复用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnchorOverlayKind {
    Link,
    Callout,
    Language,
}

impl AnchorOverlayKind {
    fn motion_key(self) -> &'static str {
        match self {
            Self::Link => "anchor-overlay-link",
            Self::Callout => "anchor-overlay-callout",
            Self::Language => "anchor-overlay-language",
        }
    }
}

/// 每帧推进一类的入场进度；面板关闭时也要调用，下一次打开才能从 0 重新淡入。
pub(crate) fn prime(ui: &mut Ui<'_>, kind: AnchorOverlayKind, open: bool) -> f32 {
    motion::panel(ui, kind.motion_key(), open)
}

/// 宿主本帧结果：`Shown` 交给调用方处理自己的提交/取消；`Dismissed` 表示宿主已接住
/// 外点或 Esc——调用方按取消处理（清 pending、回焦编辑器）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverlayOutcome {
    Shown,
    Dismissed,
}

/// 画一个锚定在 `anchor`（窗口坐标）上的输入浮层。
///
/// 定位走 cpui `Place::Anchored`（下方优先、锚点居中对齐、下方放不下翻上、四周 4px 避让并
/// clamp 进窗口）；`width` 是期望宽度，窄窗会收进窗口内。透明遮罩盖满窗口并吃掉外点，
/// 不让同一次点击落到正文；Esc 在这里统一消费，优先于面板内容。
pub(crate) fn show(
    ui: &mut Ui<'_>,
    anchor: Rect,
    width: f32,
    progress: f32,
    children: impl FnOnce(&mut Ui<'_>),
) -> OverlayOutcome {
    show_aligned(ui, anchor, Align::Center, width, progress, children)
}

/// 同 [`show`]，但可指定沿锚点的对齐方式（默认居中；下拉列表类用 [`Align::Start`] 贴齐左缘）。
pub(crate) fn show_aligned(
    ui: &mut Ui<'_>,
    anchor: Rect,
    align: Align,
    width: f32,
    progress: f32,
    children: impl FnOnce(&mut Ui<'_>),
) -> OverlayOutcome {
    if ui.take_key(Key::Escape) {
        return OverlayOutcome::Dismissed;
    }
    let (win_w, win_h) = ui.window_size();
    let width = width.min((win_w - 8.0).max(0.0));
    if width <= 0.0 || win_h <= 8.0 {
        return OverlayOutcome::Dismissed;
    }

    // 全屏透明遮罩：接住外点（左右键/触摸按下），阻断穿透到正文；视觉上不改变页面观感。
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });
    if outside {
        return OverlayOutcome::Dismissed;
    }

    let theme = ui.theme();
    ui.overlay(Place::Anchored {
        anchor,
        side: Side::Bottom,
        align,
    })
    .style(
        Style::column()
            .w(width)
            .p(10)
            .gap(8)
            .bg(theme.surface)
            .border(1, theme.border)
            .rounded(theme.radius_lg)
            .shadow(16, 4, theme.shadow)
            .opacity(progress.clamp(0.0, 1.0)),
    )
    .children(children);
    OverlayOutcome::Shown
}

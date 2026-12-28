//! 目录面板(原版 `outline.rs`):页边浮层 / 悬浮两种形态、左右两侧、开合与点击跳转。
//!
//! 开合是宽度 0 ↔ 240 的平滑过渡;页边放得下时占一栏(单栏预览),否则悬浮成半透明卡片。
//! 点击条目只记目标项(`App::outline_target`),预览渲染下一帧滚动到对应顶层块。
//! 条目字号/行高随阅读偏好(q-195);当前项跟随正文滚动并平滑入视口。

use aimio_config::{OutlineSide, READING_FONT_SIZE_DEFAULT, READING_LINE_HEIGHT_DEFAULT};
use aimio_i18n::t;
use cpui::{IconName, Key, Painter, Rect, Sizing, Ui, accesskit::Role};

use crate::app::App;
use crate::ui::components::toolbar_button;
use crate::ui::motion;
use crate::workspace::scroll_motion;

/// 面板宽度(固定 240)。
pub(crate) const PANEL_WIDTH: f32 = 240.;
/// 目录与正文之间的空隙。
const PANEL_GAP: f32 = 52.;
/// 悬浮时距窗口底部的内缩:面板最高时底边离窗口 4px(与上/左/右一致)。
const FLOAT_BOTTOM: f32 = 4.;
/// 面板与文档区左/右/上边缘的留白(平铺与悬浮共用,保证头部按钮不动)。
const PANEL_INSET: f32 = 4.;
/// 条目基准字号(标准正文字号 15 时;随正文字号按 z 等比缩放)。
const OUTLINE_FONT: f32 = 13.;
/// 条目基准行高(标准正文 15 / 行距 1.4 时)。
const OUTLINE_ROW_HEIGHT: f32 = 28.;
/// 条目行距。
const OUTLINE_ROW_GAP: f32 = 1.;
/// 内容列左右页边距(全局最小档 18:滚动条 hover 10 + inset 2 + 安全 6)。
const OUTLINE_PAD_X: f32 = 18.;
/// 条目行内左右内边距(高亮胶囊内文字留白)。
const OUTLINE_ROW_PAD_X: f32 = 8.;
/// 头部高度。
const HEADER_HEIGHT: f32 = 40.;
/// 头部按钮盒(主工具条 32 档,图标外框 18)。
const HEADER_BUTTON: f32 = 32.;
/// 头部左右内边距:关闭按钮(触发按钮)与头部按钮同 x。
const HEADER_PAD: f32 = 10.;
/// 头部按钮盒相对面板顶部的偏移(40 高头部里 32 按钮居中)。
const HEADER_BUTTON_TOP: f32 = (HEADER_HEIGHT - HEADER_BUTTON) / 2.;
/// 悬浮面板圆角。
const POPOVER_RADIUS: f32 = 10.;
/// 自绘阴影画布相对面板四周的外扩(含最大 grow 3 + 下移 2 的余量)。
const SHADOW_PAD: f32 = 8.;

/// 目录跟随动画 key（进度状态存框架内，本结构只记业务目标与打断检测）。
const FOLLOW_KEY: &str = "outline-follow";

/// 目录面板跟随当前项的平滑滚动状态（进度 0→1 由 `motion::scroll` 持有，
/// 不直接把像素值喂给它——那会按数值跨度放大时长）。
pub(crate) struct OutlineFollow {
    from: f32,
    target: f32,
    /// 上一帧写入的 offset；用于区分「动画自己移动」和「用户滚动」。
    last_written: Option<f32>,
}

/// 目录条目字号与行高:随正文偏好等比缩放
/// (`z = 正文字号/15`;行高再乘「行距比 / 默认行距比」)。
pub(crate) fn outline_metrics(typo: &crate::preview::typography::Typography) -> (f32, f32) {
    let z = typo.body.size / READING_FONT_SIZE_DEFAULT as f32;
    let ratio = if typo.body.size > 0. {
        typo.body.line_height / typo.body.size
    } else {
        READING_LINE_HEIGHT_DEFAULT
    };
    let font = OUTLINE_FONT * z;
    let row = OUTLINE_ROW_HEIGHT * z * (ratio / READING_LINE_HEIGHT_DEFAULT);
    (font, row)
}

/// 目录能不能放进页边:只有单栏(调用方保证)且页边放得下「面板 + 间隙」时才算。
pub(crate) fn docked(app: &App, window_width: f32) -> bool {
    let rail = if app.sidebar_visible(window_width) {
        app.sidebar_width
    } else {
        0.
    };
    let pane = window_width - rail;
    let typo = app.typography();
    let geo =
        crate::workspace::reading_geometry::geometry(pane, app.config.body_width, true, &typo);
    geo.side_space() >= PANEL_WIDTH + PANEL_GAP
}

/// 面板层:常驻(宽度动画),按侧别贴左 / 贴右;页边停靠或悬浮卡片。
///
/// `left_offset` 是文档区左侧到阅读栏起点的距离(分栏时 = 右栏起点;单栏为 0)。
pub(crate) fn layer(app: &mut App, ui: &mut Ui<'_>, capped: bool, left_offset: f32) {
    let dock = capped && docked(app, ui.window_size().0);
    let side = app.config.outline_side;
    // 统一展开/收起动效:折叠进度(乘面板宽度)与展开途中透明度。
    let share = motion::fold(ui, ("outline-panel", 0u8), app.outline_open);
    let width = share * PANEL_WIDTH;
    let opacity = motion::reveal(share);
    // 平铺与悬浮共用同一个左/右与顶部坐标:打开面板前后、两种形态之间,头部按钮(以及
    // 关闭时的目录触发按钮)都在原地,不随形态跳动。与文档区边缘统一留 4px。
    let top = PANEL_INSET;
    // 状态栏常驻:面板底边让到状态栏上方 4px。平铺不额外缩进,底边与正文视口底对齐。
    let status = crate::workspace::status_bar::HEIGHT;
    let bottom = status + if dock { 0. } else { FLOAT_BOTTOM };
    // 悬浮高度按条目数收缩：头部 + 行 + 内边距，最多到可用高度（超出时列表内部滚动）。
    // 可用高度以文档区（窗口减顶栏）为准，不能拿整窗高——否则悬浮面板会伸到窗口外。
    let (_, row_h) = outline_metrics(&app.typography());
    let rows = app.outline.len() as f32;
    let content_h = if rows > 0. {
        rows * row_h + (rows - 1.) * OUTLINE_ROW_GAP
    } else {
        0.
    };
    let area = ui.window_size().1 - crate::shell::title_bar::BAR_HEIGHT;
    let float_h = (HEADER_HEIGHT + content_h + 12.).min((area - top - bottom).max(0.));
    let background = ui.theme().surface;
    let border = ui.theme().border;
    let shadow = ui.theme().shadow;
    let popover = !dock;

    ui.column()
        .absolute()
        .top(top)
        .when(dock, |this| this.bottom(bottom))
        .when(!dock, |this| this.h(float_h))
        .when(side == OutlineSide::Left, |this| {
            this.left(left_offset + PANEL_INSET)
        })
        .when(side == OutlineSide::Right, |this| this.right(PANEL_INSET))
        .w(width)
        .opacity(opacity)
        .children(|ui| {
            // 悬浮阴影垫在内容层下面自绘(元素 shadow 在圆角底部留方形残影,q-195 D7)。
            if popover && width > 0.5 {
                popover_shadow_layer(ui, width, float_h, shadow);
            }
            ui.column()
                .w_fill()
                .h_fill()
                .overflow_hidden()
                .when(popover, |this| {
                    this.rounded(POPOVER_RADIUS)
                        .border(1, border)
                        .bg(background.alpha(0.95))
                })
                .children(|ui| panel(app, ui));
        });
}

/// 悬浮面板的自绘圆角柔影:紧贴面板的微弱悬浮感(2 层圆角外扩 3/1、下移 2)、不拦截指针。
///
/// 不用元素 `shadow`:cpui 的 `Covered` 按整块角方块跳过阴影,底部两角会露出方形残影;
/// 也不用大扩散多层:层数多且外扩大时会看到一圈圈影子(2026-12-23 实机反馈)。
fn popover_shadow_layer(ui: &mut Ui<'_>, width: f32, height: f32, shadow: cpui::Color) {
    let (cw, ch) = (width + SHADOW_PAD * 2., height + SHADOW_PAD * 2.);
    ui.column()
        .absolute()
        .left(-SHADOW_PAD)
        .top(-SHADOW_PAD)
        .children(|ui| {
            ui.canvas(cw, ch)
                .pointer_events_none()
                .paint(move |p: &mut Painter<'_>| {
                    let panel = Rect::new(SHADOW_PAD, SHADOW_PAD, width, height);
                    for (grow, weight) in [(3., 0.25), (1., 0.40)] {
                        p.rounded(
                            Rect::new(
                                panel.x - grow,
                                panel.y + 2. - grow,
                                panel.w + grow * 2.,
                                panel.h + grow * 2.,
                            ),
                            POPOVER_RADIUS + grow,
                            shadow.alpha(shadow.a * weight),
                        );
                    }
                });
        });
}

/// 面板本体:头部(收起 / 切换侧别)+ 条目列表或空态。
fn panel(app: &mut App, ui: &mut Ui<'_>) {
    let side = app.config.outline_side;
    let (close_hint, flip_hint) = (
        t!("workspace-tooltip-outline-close"),
        t!("workspace-tooltip-outline-flip"),
    );
    // 收起朝面板外侧;切换是左右箭头。工具栏按侧别镜像。
    let close_icon = match side {
        OutlineSide::Left => IconName::ChevronsLeft,
        OutlineSide::Right => IconName::ChevronsRight,
    };
    let mut close = false;
    let mut flip = false;
    ui.row()
        .w_fill()
        .h(HEADER_HEIGHT)
        .items_center()
        .px(HEADER_PAD)
        .children(|ui| {
            // 两个按钮按侧别镜像:收起永远贴面板外侧,切换在其内侧。
            match side {
                OutlineSide::Left => {
                    if toolbar_button(ui, close_icon, close_hint, true).clicked() {
                        close = true;
                    }
                    if toolbar_button(ui, IconName::ArrowLeftRight, flip_hint, true).clicked() {
                        flip = true;
                    }
                    ui.spacer();
                }
                OutlineSide::Right => {
                    ui.spacer();
                    if toolbar_button(ui, IconName::ArrowLeftRight, flip_hint, true).clicked() {
                        flip = true;
                    }
                    if toolbar_button(ui, close_icon, close_hint, true).clicked() {
                        close = true;
                    }
                }
            }
        });
    if close {
        app.outline_open = false;
        app.outline_active = None;
        app.outline_target = None;
        app.outline_reveal = false;
        app.outline_follow = None;
    }
    if flip {
        app.config.outline_side = match side {
            OutlineSide::Left => OutlineSide::Right,
            OutlineSide::Right => OutlineSide::Left,
        };
        crate::settings::config_store::save_config(app);
    }

    if app.outline.is_empty() {
        let empty = t!("menu-outline-empty");
        let muted = ui.theme().muted_foreground;
        ui.column()
            .w_fill()
            .px(OUTLINE_PAD_X)
            .py(8.)
            .children(|ui| {
                ui.text(empty).text_size(OUTLINE_FONT).text_color(muted);
            });
        return;
    }

    let (size, row_h) = outline_metrics(&app.typography());
    let active_bg = ui.theme().secondary;
    let ink = ui.theme().foreground;
    let muted = ui.theme().muted_foreground;
    // 标题纯文本缓存脏了先重建一次(译文提交 / 缓存变化在别的帧置的位)。
    if app.outline_titles_dirty {
        crate::workspace::outline::rebuild_titles(app);
    }
    let reveal = std::mem::take(&mut app.outline_reveal);
    let rows: Vec<(usize, String, bool)> = app
        .outline
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            (
                index,
                outline_title(app, index, heading),
                app.outline_active == Some(index),
            )
        })
        .collect();
    let active_index = rows.iter().position(|(_, _, active)| *active);
    let step = row_h + OUTLINE_ROW_GAP;
    let active_y = active_index.map(|index| ui.spring("outline-active-block", index as f32 * step));
    let scroll = ui
        .scroll()
        .w_fill()
        .h_fill()
        .children_with_response(|ui| {
            ui.column().w_fill().px(OUTLINE_PAD_X).children(|ui| {
                let inner_w = ui.available_width();
                ui.column().w_fill().gap(OUTLINE_ROW_GAP).children(|ui| {
                    // 当前项高亮块在相邻条目间游走（滚动跟随/点击切换均平滑过渡）。
                    // 始终声明节点，仅内容随当前项变化，避免同帧增删节点触发布局 pass。
                    ui.column()
                        .absolute()
                        .left(0.)
                        .top(active_y.unwrap_or(0.))
                        .w(inner_w)
                        .h(row_h)
                        .children(|ui| {
                            ui.canvas(inner_w, row_h)
                                .pointer_events_none()
                                .paint(move |p| {
                                    if active_y.is_some() {
                                        p.rounded(
                                            Rect::new(0., 0., inner_w, row_h),
                                            crate::ui::tokens::RADIUS_ROW,
                                            active_bg,
                                        );
                                    }
                                });
                        });
                    for (index, text, active) in rows {
                        let color = if active { ink } else { muted };
                        let label = text.clone();
                        // 整行视觉走官方容器，透明画布覆盖整行承载点击/焦点/读屏语义。
                        let (hit, _) = ui
                            .row()
                            .w_fill()
                            .h(row_h)
                            .items_center()
                            .px(OUTLINE_ROW_PAD_X)
                            .rounded(crate::ui::tokens::RADIUS_ROW)
                            .children_with_response(|ui| {
                                ui.text(text).text_size(size).text_color(color).truncate();
                                // 透明覆盖层：整行可点击/聚焦/读屏，视觉仍由外层容器与文本承担。
                                ui.column()
                                    .absolute()
                                    .left(0.)
                                    .top(0.)
                                    .w_fill()
                                    .h_fill()
                                    .children_with_response(|ui| {
                                        ui.canvas(Sizing::FILL, Sizing::FILL)
                                            .rounded(crate::ui::tokens::RADIUS_ROW)
                                            .focusable()
                                            .keys(&[Key::Enter, Key::Space])
                                            .aria_role(Role::Link)
                                            .aria_label(label)
                                            .paint(|_| {})
                                    })
                                    .0
                            });
                        if crate::ui::components::activated(ui, &hit) {
                            app.outline_target = Some(index);
                            app.outline_active = Some(index);
                        }
                    }
                });
            });
        })
        .1;
    advance_follow(app, ui, &scroll, reveal, row_h);
}

/// 目录跟随:active 变化时算目标并平滑滚动入视口(用户滚动让位、`reduce_motion` 直落)。
fn advance_follow(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &cpui::Response,
    reveal: bool,
    row_h: f32,
) {
    let Some(metrics) = ui.scroll_metrics(scroll).filter(|m| m.viewport > 0.5) else {
        if reveal {
            app.outline_reveal = true;
        }
        return;
    };
    let reduce = app.config.reduce_motion || ui.theme().motion <= 0.;
    if reveal && let Some(index) = app.outline_active {
        let step = row_h + OUTLINE_ROW_GAP;
        let top = index as f32 * step;
        let bottom = top + row_h;
        let target = if top < metrics.offset {
            Some(top)
        } else if bottom > metrics.offset + metrics.viewport {
            Some(bottom - metrics.viewport)
        } else {
            None
        };
        // 新目标到来先结束旧段;已完全可见则不滚(避免把用户滚过的位置拉回)。
        app.outline_follow = None;
        if let Some(target) = target {
            let target = target.clamp(0., metrics.max_offset());
            if (target - metrics.offset).abs() > 0.5 {
                if reduce {
                    ui.set_scroll_offset(scroll, target);
                } else {
                    app.outline_follow = Some(OutlineFollow {
                        from: metrics.offset,
                        target,
                        last_written: None,
                    });
                }
            }
        }
    }
    let Some(state) = app.outline_follow.as_mut() else {
        return;
    };
    if reduce {
        ui.set_scroll_offset(scroll, state.target);
        // 进度对齐到终态，下一段跟随不会从旧值起跳。
        motion::snap(ui, FOLLOW_KEY, 1.0);
        app.outline_follow = None;
        return;
    }
    if scroll_motion::interrupted(metrics.offset, state.last_written) {
        // 用户滚轮/拖动滚动条:立即让位，进度对齐到终态。
        motion::snap(ui, FOLLOW_KEY, 1.0);
        app.outline_follow = None;
        return;
    }
    if state.last_written.is_none() {
        // 新一段跟随：进度从 0 起算（首帧不瞬跳）。
        motion::snap(ui, FOLLOW_KEY, 0.0);
    }
    let t = motion::scroll(ui, FOLLOW_KEY, true);
    let next = state.from + (state.target - state.from) * t;
    ui.set_scroll_offset(scroll, next);
    state.last_written = Some(next);
    if t >= 1.0 {
        app.outline_follow = None;
    }
}

/// 面板关闭时浮在阅读栏角上的开目录按钮(与面板头部按钮同坐标,平铺/悬浮都一样)。
pub(crate) fn trigger(app: &mut App, ui: &mut Ui<'_>, left_offset: f32) {
    if app.outline_open {
        return;
    }
    let side = app.config.outline_side;
    let top = PANEL_INSET + HEADER_BUTTON_TOP;
    let icon = match side {
        OutlineSide::Left => IconName::AlignLeft,
        OutlineSide::Right => IconName::AlignRight,
    };
    let hint = t!("menu-outline");
    let mut open = false;
    ui.column()
        .absolute()
        .top(top)
        .when(side == OutlineSide::Left, |this| {
            this.left(left_offset + PANEL_INSET + HEADER_PAD)
        })
        .when(side == OutlineSide::Right, |this| {
            this.right(PANEL_INSET + HEADER_PAD)
        })
        .children(|ui| {
            if toolbar_button(ui, icon, hint, true).clicked() {
                open = true;
            }
        });
    if open {
        app.outline_open = true;
    }
}

/// 目录标题:原文模式用原文;译文模式有该标题的译文时显示译文纯文本(原版口径)。
///
/// 译文纯文本来自 [`rebuild_titles`] 维护的缓存(与 `outline` 平行),每帧不再
/// 逐条查找单元 + 解析 Markdown;缓存未覆盖时回落原文标题。
fn outline_title(app: &App, index: usize, heading: &aimio_markdown::parse::Heading) -> String {
    if !app.translation_on {
        return heading.text.clone();
    }
    app.outline_titles
        .get(index)
        .and_then(|slot| slot.as_ref())
        .cloned()
        .unwrap_or_else(|| heading.text.clone())
}

/// 重建标题纯文本缓存:每条大纲找命中译文的标题单元,译文转纯文本(逻辑在
/// `aimio-workspace::outline::plain_titles`)。消费 `units` / `outline` / `cache` 三个来源,
/// 任一变化的失效点都必须调用 [`invalidate_titles`](或解析落地时直接重建)。
pub(crate) fn rebuild_titles(app: &mut App) {
    app.outline_titles = aimio_workspace::plain_titles(&app.outline, &app.units, &app.cache);
    app.outline_titles_dirty = false;
}

/// 标题缓存失效:译文写入 / 缓存清空 / 作用域变化后置位,面板下次渲染时重建
/// (面板关着时零成本;重建一次即可跟上全部变化,漏标才会显示过期标题)。
pub(crate) fn invalidate_titles(app: &mut App) {
    app.outline_titles_dirty = true;
}

/// 滚动跟随:按阅读栏当前滚动位置算当前标题，交给 `sync_active_block`。
pub(crate) fn sync_active(app: &mut App, offset: f32) {
    if !app.outline_open || app.outline_tops.is_empty() {
        return;
    }
    let threshold = offset + 48.;
    let block = app
        .outline_tops
        .iter()
        .rfind(|(_, top)| *top <= threshold)
        .map(|(index, _)| *index);
    if let Some(block) = block {
        sync_active_block(app, block);
    }
}

/// 当前顶层块 → 当前标题；原文（标题 y）与译文（可见行）共用。
pub(crate) fn sync_active_block(app: &mut App, block: usize) {
    if !app.outline_open {
        return;
    }
    let active = app.outline_blocks.iter().rposition(|item| *item <= block);
    if active != app.outline_active {
        app.outline_active = active;
        app.outline_reveal = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::render::typography::Typography;

    #[test]
    fn metrics_default_to_interface_scale() {
        let typo = Typography::from_reading(READING_FONT_SIZE_DEFAULT, READING_LINE_HEIGHT_DEFAULT);
        let (font, row) = outline_metrics(&typo);
        assert!((font - 13.).abs() < 1e-4, "font {font}");
        assert!((row - 28.).abs() < 1e-4, "row {row}");
    }

    #[test]
    fn metrics_scale_with_body_font_and_line_height() {
        // z = 24/15 = 1.6；标准行距比 1.4 → 字号 13×1.6，行高 28×1.6。
        let large = Typography::from_reading(24, 1.4);
        let (font, row) = outline_metrics(&large);
        assert!((font - 20.8).abs() < 1e-4, "font {font}");
        assert!((row - 44.8).abs() < 1e-4, "row {row}");

        // 标准字号 + 行距 2.0 → 行高乘 2.0/1.4。
        let loose = Typography::from_reading(15, 2.0);
        let (font, row) = outline_metrics(&loose);
        assert!((font - 13.).abs() < 1e-4, "font {font}");
        assert!((row - 40.).abs() < 1e-3, "row {row}");
    }
}

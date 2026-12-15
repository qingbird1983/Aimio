//! 目录面板(原版 `outline.rs`):页边浮层 / 悬浮两种形态、左右两侧、开合与点击跳转。
//!
//! 开合是宽度 0 ↔ 240 的平滑过渡;页边放得下时占一栏(单栏预览),否则悬浮成半透明卡片。
//! 点击条目只记目标项(`App::outline_target`),预览渲染下一帧滚动到对应顶层块。

use aimio_config::OutlineSide;
use aimio_i18n::t;
use cpui::{IconName, Ui};

use crate::app::App;

/// 面板宽度(固定 240)。
pub(crate) const PANEL_WIDTH: f32 = 240.;
/// 目录与正文之间的空隙。
const PANEL_GAP: f32 = 52.;
/// 悬浮时距窗口底部的内缩:面板最高时底边离窗口 4px(与上/左/右一致)。
const FLOAT_BOTTOM: f32 = 4.;
/// 面板与文档区左/右/上边缘的留白(平铺与悬浮共用,保证头部按钮不动)。
const PANEL_INSET: f32 = 4.;
/// 条目行高。
const ROW_HEIGHT: f32 = 28.;
/// 头部高度。
const HEADER_HEIGHT: f32 = 40.;
/// 面板头部左右内边距:关闭按钮(触发按钮)与头部按钮同 x。
const HEADER_PAD: f32 = 10.;
/// 头部按钮盒相对面板顶部的偏移(40 高头部里 24 按钮居中)。
const HEADER_BUTTON_TOP: f32 = (HEADER_HEIGHT - 24.) / 2.;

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
    // 统一展开/收起动效:Presence 给进度(乘面板宽度)与展开途中透明度(reduce 直接到终态)。
    let presence = crate::ui::motion::presence(
        ui,
        ("outline-panel", 0u8),
        app.outline_open,
        app.config.reduce_motion,
    );
    let width = presence.share * PANEL_WIDTH;
    // 平铺与悬浮共用同一个左/右与顶部坐标:打开面板前后、两种形态之间,头部按钮(以及
    // 关闭时的目录触发按钮)都在原地,不随形态跳动。与文档区边缘统一留 4px。
    let top = PANEL_INSET;
    // 状态栏常驻:面板底边让到状态栏上方 4px。平铺不额外缩进,底边与正文视口底对齐。
    let status = crate::workspace::status_bar::HEIGHT;
    let bottom = status + if dock { 0. } else { FLOAT_BOTTOM };
    // 悬浮高度按条目数收缩：头部 + 行 + 内边距，最多到可用高度（超出时列表内部滚动）。
    // 可用高度以文档区（窗口减顶栏）为准，不能拿整窗高——否则悬浮面板会伸到窗口外。
    let rows = app.outline.len() as f32;
    let area = ui.window_size().1 - crate::shell::title_bar::BAR_HEIGHT;
    let float_h = (HEADER_HEIGHT + rows * ROW_HEIGHT + 12.).min((area - top - bottom).max(0.));
    let background = ui.theme().surface;
    let border = ui.theme().border;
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
        .overflow_hidden()
        .opacity(presence.opacity)
        .when(popover, |this| {
            // 原版悬浮卡片:popover 底色 95% 不透明(轻微透出下面的正文)。
            this.rounded(10.)
                .border(1, border)
                .bg(background.alpha(0.95))
                .shadow_lg()
        })
        .children(|ui| panel(app, ui));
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
                    if crate::ui::components::icon_button(ui, close_icon, close_hint).clicked() {
                        close = true;
                    }
                    if crate::ui::components::icon_button(ui, IconName::ArrowLeftRight, flip_hint)
                        .clicked()
                    {
                        flip = true;
                    }
                    ui.spacer();
                }
                OutlineSide::Right => {
                    ui.spacer();
                    if crate::ui::components::icon_button(ui, IconName::ArrowLeftRight, flip_hint)
                        .clicked()
                    {
                        flip = true;
                    }
                    if crate::ui::components::icon_button(ui, close_icon, close_hint).clicked() {
                        close = true;
                    }
                }
            }
        });
    if close {
        app.outline_open = false;
        app.outline_active = None;
        app.outline_target = None;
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
        ui.column().w_fill().px(10.).py(8.).children(|ui| {
            ui.text(empty).text_size(13.).text_color(muted);
        });
        return;
    }

    let size = 13.;
    let active_bg = ui.theme().secondary;
    // 标题纯文本缓存脏了先重建一次(译文提交 / 缓存变化在别的帧置的位)。
    if app.outline_titles_dirty {
        crate::workspace::outline::rebuild_titles(app);
    }
    let rows: Vec<(usize, u8, String, bool)> = app
        .outline
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            (
                index,
                heading.depth,
                outline_title(app, index, heading),
                app.outline_active == Some(index),
            )
        })
        .collect();
    let mut active_response = None;
    let reveal = app.outline_reveal;
    app.outline_reveal = false;
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().gap(1.).children(|ui| {
            for (index, depth, text, active) in rows {
                let indent = 10. + (depth.saturating_sub(1)).min(4) as f32 * 14.;
                let response = ui
                    .row()
                    .w_fill()
                    .h(ROW_HEIGHT)
                    .items_center()
                    .pl(indent)
                    .pr(8.)
                    .rounded(6.)
                    .when(active, |this| this.bg(active_bg))
                    .children_with_response(|ui| {
                        ui.text(text).text_size(size).truncate();
                    })
                    .1;
                if active {
                    active_response = Some(response);
                }
                if response.clicked() {
                    app.outline_target = Some(index);
                    app.outline_active = Some(index);
                }
            }
            // 当前标题变化时把目录项滚进面板视口；只在变化后消费一次，不跟用户抢滚动。
            if reveal && let Some(response) = active_response {
                ui.scroll_into_view(&response);
            }
        });
    });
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
            if crate::ui::components::icon_button(ui, icon, hint).clicked() {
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
fn outline_title(app: &App, index: usize, heading: &aimio_md::Heading) -> String {
    if !app.translation_on {
        return heading.text.clone();
    }
    app.outline_titles
        .get(index)
        .and_then(|slot| slot.as_ref())
        .cloned()
        .unwrap_or_else(|| heading.text.clone())
}

/// 重建标题纯文本缓存:每条大纲找命中译文的标题单元,译文按 [`heading_plain`]
/// 转纯文本。消费 `units` / `outline` / `cache` 三个来源,任一变化的失效点都
/// 必须调用 [`invalidate_titles`](或解析落地时直接重建)。
pub(crate) fn rebuild_titles(app: &mut App) {
    app.outline_titles = app
        .outline
        .iter()
        .map(|heading| {
            let unit = app.units.iter().find(|unit| {
                unit.kind() == aimio_translate::UnitKind::Heading && unit.range() == heading.range
            });
            unit.and_then(|unit| app.cache.get(unit.key()))
                .and_then(heading_plain)
        })
        .collect();
    app.outline_titles_dirty = false;
}

/// 标题缓存失效:译文写入 / 缓存清空 / 作用域变化后置位,面板下次渲染时重建
/// (面板关着时零成本;重建一次即可跟上全部变化,漏标才会显示过期标题)。
pub(crate) fn invalidate_titles(app: &mut App) {
    app.outline_titles_dirty = true;
}

/// 标题译文转纯文本:取第一行,去掉前导 `#`,再按行内 Markdown 解析去标记。
fn heading_plain(markdown: &str) -> Option<String> {
    let line = markdown.lines().find(|line| !line.trim().is_empty())?;
    let source = line.trim_start().trim_start_matches('#').trim();
    if source.is_empty() {
        return None;
    }
    aimio_md::Document::parse(&format!("# {source}"))
        .ok()
        .and_then(|doc| aimio_md::outline(&doc).into_iter().next())
        .map(|heading| heading.text)
        .filter(|text| !text.is_empty())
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

    #[test]
    fn heading_plain_strips_prefix_and_inline_markup() {
        assert_eq!(
            heading_plain("## 中文**标题**").as_deref(),
            Some("中文标题")
        );
        assert_eq!(heading_plain("###   "), None);
    }
}

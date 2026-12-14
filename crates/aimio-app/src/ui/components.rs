//! 基础组件(W2):被多页复用的容器与行控件。
//!
//! 尺寸口径对照原版源码(settings_widgets.rs / settings_pages.rs),不按截图估:
//! 页面标题 20 / 分组标题 15(前景 80%)、卡片圆角 16 + 1px 边框 + 页面底色、
//! 设置行 18/17 内边距、最小高 62、行间 1px 分隔线(左右内缩 18,不到卡片边)。
//! 颜色 / 字号 / 间距取 [`crate::ui::tokens`] 与 cpui 主题语义字段。

use crate::ui::tokens::{
    SETTINGS_CARD_RADIUS, SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_4,
};
use cpui::Ui;

/// 图标按钮的唯一入口:ghost、24×24、图标随 small 档;悬停高亮铺满整个盒子,
/// 图标由组件从浅灰加深到前景(界面图标标准见 `docs/design/ui/icon-system.md`)。
/// 悬停气泡 = 圆形(半径 12 = 盒宽一半),不再露出方角。
pub(crate) fn icon_button(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    // 按钮本身没有圆角参数:套一层 24 圆角 12 + overflow_hidden,把悬停底色裁成圆气泡。
    let (response, _) = ui
        .column()
        .w(24.)
        .h(24.)
        .rounded(12.)
        .overflow_hidden()
        .children_with_response(|ui| {
            ui.button("")
                .ghost()
                .small()
                .icon(icon)
                .icon_only()
                .tooltip(tooltip)
                .response()
        });
    response
}

/// 主工具条的图标按钮(文档/宫格/设置顶栏、侧栏头部):32×32,medium 档。
///
/// 行内/列表行尾仍用 [`icon_button`](24);两档之外不再自定尺寸。
/// 悬停气泡 = 圆形(半径 16 = 盒宽一半)。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    let (response, _) = ui
        .column()
        .w(32.)
        .h(32.)
        .rounded(16.)
        .overflow_hidden()
        .children_with_response(|ui| {
            ui.button("")
                .ghost()
                .icon(icon)
                .icon_only()
                .tooltip(tooltip)
                .response()
        });
    response
}

/// 分组标题:卡片上方的标题(原版 15px,前景 80%,不是小号灰字)。
pub(crate) fn group_label(ui: &mut Ui<'_>, label: &str) {
    let color = ui.theme().muted_foreground;
    ui.text(label).text_size(13.).text_color(color);
}

/// 分组卡片:页面底色 + 1px 边框 + 16 圆角;内容是一串 [`setting_row`] 与 [`row_divider`]。
pub(crate) fn card(ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
    let background = ui.theme().background;
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .bg(background)
        .border(1, border)
        .rounded(SETTINGS_CARD_RADIUS)
        .children(children);
}

/// 行内分隔线:左右缩 18,两头不到卡片边缘(原版 settings_pages::divider)。
pub(crate) fn row_divider(ui: &mut Ui<'_>) {
    let border = ui.theme().border;
    ui.column().w_fill().px(SETTINGS_ROW_PAD_X).children(|ui| {
        ui.column().w_fill().h(1.).bg(border).children(|_| {});
    });
}

/// 设置行:左「标签 + 说明」、右控件;最小高 62、内边距 18/17(原版 setting_row)。
///
/// `description` 为空时只画标签。行间分隔由调用方用 [`row_divider`] 插。
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    label: &str,
    description: &str,
    control: impl FnOnce(&mut Ui<'_>),
) {
    let size = ui.theme().font_size;
    let small = ui.theme().font_size_sm;
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.column().w_fill().gap(3.).children(|ui| {
                ui.text(label).text_size(size);
                if !description.is_empty() {
                    ui.text(description).muted().text_size(small).truncate();
                }
            });
            control(ui);
        });
}

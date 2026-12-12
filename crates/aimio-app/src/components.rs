//! 基础组件(W2):被多页复用的容器与行控件。
//!
//! 颜色 / 圆角 / 间距 / 字号全部取自 [`crate::tokens`] 与 cpui 主题语义字段
//! (`bg_surface` / `bordered` / `rounded_lg` / `font_size` 等),组件内不写裸值。
//! 只封装原版 gpui-kit 对应的那一层;按钮 / 开关 / 分段等 cpui 自带控件不重复包装;
//! 导航胶囊 = cpui `sidebar_item`,Chip 组 = cpui `segmented().small()`(W7 落地时用)。

use crate::tokens::{SPACE_1, SPACE_3, SPACE_4};
use cpui::Ui;

/// 分组标题:卡片上方的中灰小字(设置分区 / 表单组)。
pub(crate) fn group_label(ui: &mut Ui<'_>, label: &str) {
    let size = ui.theme().font_size_sm;
    ui.text(label).font_medium().text_size(size).muted();
}

/// 分组卡片:表面底色 + 1px 边框 + 12 圆角;内容通常是一串 [`setting_row`]。
pub(crate) fn card(ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
    ui.column()
        .w_fill()
        .bg_surface()
        .bordered()
        .rounded_lg()
        .children(children);
}

/// 设置行:左「标签 + 说明」、右控件,行底分隔线(组内最后一行也画,贴合卡片底边)。
///
/// `description` 为空时只画标签。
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
        .items_center()
        .gap(SPACE_4)
        .px(SPACE_4)
        .py(SPACE_3)
        .children(|ui| {
            ui.column().w_fill().gap(SPACE_1).children(|ui| {
                ui.text(label).text_size(size);
                if !description.is_empty() {
                    ui.text(description).muted().text_size(small);
                }
            });
            control(ui);
        });
    // 分隔线从卡片内边距处起(原版行线内缩),贴合标签左缘。
    ui.column().w_fill().px(SPACE_4).children(|ui| {
        ui.separator();
    });
}

//! 设置页左导航 rail：折叠宽度 + 8 行导航 + 共享高亮块 glide。

use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::Section;
use crate::shell::title_bar::BAR_HEIGHT;
use crate::ui::components::nav_row;
use crate::ui::motion;
use crate::ui::tokens::nav_fill;

/// 左导航 rail(宽度取进入设置页时的主侧栏宽度快照):顶部 48 区两个按钮 + 「设置」标题 + 8 行。
/// 外层按 fold 进度收窄并裁剪,内层保持快照宽度,动画期间内容不被挤扁。
pub(super) fn nav_column(app: &mut App, ui: &mut Ui<'_>, progress: f32) {
    let panel = ui.theme().muted;
    let nav_width = app.settings_nav_width;
    ui.column()
        .w(nav_width * progress)
        .h_fill()
        .overflow_hidden()
        .children(|ui| {
            ui.column().w(nav_width).h_fill().bg(panel).children(|ui| {
                // 顶部 48:与主区顶栏对齐的占位(返回/收起已移到主区顶栏左侧,Q-103)。
                ui.row().w_fill().h(BAR_HEIGHT).children(|_| {});
                // 导航行(30 行 / 28 高亮,sidebar_item)。
                ui.scroll().w_fill().h_fill().children(|ui| {
                    ui.column().w_fill().px(14.).children(|ui| {
                        let heading_size = ui.theme().font_size_heading;
                        ui.text(t!("workspace-settings"))
                            .text_size(heading_size)
                            .mx(4.)
                            .mb(6.);
                        let labels: [&'static str; 8] = Section::ALL.map(|section| section.label());
                        let theme = ui.theme();
                        ui.column().w_fill().children(|ui| {
                            let row_height = theme.row_height;
                            let inner_w = ui.available_width();
                            let selected_index = Section::ALL
                                .iter()
                                .position(|section| *section == app.settings_section)
                                .unwrap_or(0)
                                as f32;
                            let y = motion::glide(
                                ui,
                                "settings-nav-highlight",
                                selected_index * row_height + 1.0,
                            );
                            ui.column()
                                .absolute()
                                .left(0.)
                                .top(y)
                                .w(inner_w)
                                .h((row_height - 2.).max(1.))
                                .rounded(theme.radius_sm)
                                .bg(nav_fill(&theme, 1.0));
                            for (section, label) in Section::ALL.into_iter().zip(labels) {
                                let selected = app.settings_section == section;
                                if nav_row(ui, section.icon(), label, selected, true) {
                                    app.settings_section = section;
                                }
                            }
                        });
                    });
                });
            });
        });
}

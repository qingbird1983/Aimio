//! 窗口左上固定导航按钮组（Q-232）：侧栏开关 / 主页 / 后退 / 前进。
//!
//! 绝对定位覆盖在侧栏头部与主区顶栏之上，位置不随侧栏开合移动；侧栏开关
//! 任何页面常显（含设置页/侧栏隐藏/只读查看器），主页/后退/前进设置页不显示。

use cpui::IconName;

use crate::app::{ActiveSurface, App, MainView};
use crate::shell::title_bar::BAR_HEIGHT;
use crate::ui::tokens::nav_icon_slot;
use crate::workspace::sidebar::paint::NAV_ICON_LEFT;

/// 导航按钮提示文案走注册表 label + 可录制快捷键。
fn nav_hint(config: &aimio_config::Config, id: &'static str) -> String {
    crate::shell::shortcuts::tooltip(config, id, crate::shell::shortcuts::label(id))
}

/// 「添加文件夹」入口只在侧栏「资料库」分组行尾 `+`(Q-157 起顶栏不再重复)。
pub(crate) fn left_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let in_settings = app.main_view == MainView::Settings;
    let window_width = ui.window_size().0;
    // 文档侧栏与设置导航共用同一个 sidebar_open / 宽度可见性判定。
    let sidebar = app.sidebar_visible(window_width);
    let top = (BAR_HEIGHT - 32.) / 2.;
    // 侧栏开关图标中心对齐树行图标槽中心（Q-236）：槽左 = NAV_ICON_LEFT，盒宽 32。
    let left = NAV_ICON_LEFT + nav_icon_slot(&ui.theme()) / 2. - 16.;
    let at_home = app.active_surface() == ActiveSurface::Home;
    let home_hint = nav_hint(&app.config, "nav-home");
    let back_hint = nav_hint(&app.config, "nav-back");
    let forward_hint = nav_hint(&app.config, "nav-forward");
    ui.row()
        .absolute()
        .left(left)
        .top(top)
        .gap(4.)
        .children(|ui| {
            let hint = crate::shell::shortcuts::tooltip(
                &app.config,
                "toggle-sidebar",
                crate::shell::shortcuts::label("toggle-sidebar"),
            );
            if crate::ui::components::sidebar_toggle_button(ui, !sidebar, hint).clicked() {
                app.sidebar_open = !sidebar;
            }
            // 设置页保留侧栏开关（折叠设置导航），但主页/后退/前进不显示。
            if in_settings {
                return;
            }
            let home =
                crate::ui::components::toolbar_button(ui, IconName::Home, home_hint, !at_home);
            if !at_home && home.pressed() {
                crate::gallery::snapshot::press_nav(
                    app,
                    ui,
                    crate::gallery::transition::Dir::Switch,
                    true,
                );
            }
            if home.clicked() {
                app.enter_home();
                crate::gallery::transition::start(app);
            }
            let can_back = app.can_nav_back();
            let back =
                crate::ui::components::toolbar_button(ui, IconName::ArrowLeft, back_hint, can_back);
            if can_back && back.pressed() {
                crate::gallery::snapshot::press_nav(
                    app,
                    ui,
                    crate::gallery::transition::Dir::Switch,
                    true,
                );
            }
            if back.clicked() && app.nav_back() {
                crate::gallery::transition::start(app);
            }
            let can_forward = app.can_nav_forward();
            let forward = crate::ui::components::toolbar_button(
                ui,
                IconName::ArrowRight,
                forward_hint,
                can_forward,
            );
            if can_forward && forward.pressed() {
                crate::gallery::snapshot::press_nav(
                    app,
                    ui,
                    crate::gallery::transition::Dir::Switch,
                    true,
                );
            }
            if forward.clicked() && app.nav_forward() {
                crate::gallery::transition::start(app);
            }
        });
}

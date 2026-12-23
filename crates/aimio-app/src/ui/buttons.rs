//! 应用层按钮封装（Q-197 A1）：全部委托官方 `ui.button`，只保留调用处惯用的
//! 尺寸档位与 tooltip/aria 口径，不再自绘 canvas 或手写键盘激活。
//!
//! - [`icon_button`]：官方 ghost small 图标按钮（24×24）。
//! - [`toolbar_button`]：官方 ghost 图标按钮（32×32，`enabled=false` 时禁用）。
//! - [`sidebar_toggle_button`]：官方 `Sidebar`/`SidebarCollapsed` 图标按钮（32×32）。

use std::fmt::Display;

use cpui::{IconName, Response, Ui};

/// 图标按钮（24×24，官方 small 档）。
pub(crate) fn icon_button(ui: &mut Ui<'_>, icon: IconName, tooltip: impl Display) -> Response {
    let tooltip = tooltip.to_string();
    ui.button(tooltip.as_str())
        .icon(icon)
        .icon_only()
        .ghost()
        .small()
        .tooltip(tooltip.as_str())
        .response()
}

/// 主工具条图标按钮（32×32，官方 medium 档）；`enabled=false` 时禁用。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
    enabled: bool,
) -> Response {
    let tooltip = tooltip.to_string();
    ui.button(tooltip.as_str())
        .icon(icon)
        .icon_only()
        .ghost()
        .tooltip(tooltip.as_str())
        .disabled(!enabled)
        .response()
}

/// 侧栏开关按钮（32×32）：官方 Sidebar / SidebarCollapsed 图标。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl Display,
) -> Response {
    let tooltip = tooltip.to_string();
    let icon = if collapsed {
        IconName::SidebarCollapsed
    } else {
        IconName::Sidebar
    };
    ui.button(tooltip.as_str())
        .icon(icon)
        .icon_only()
        .ghost()
        .tooltip(tooltip.as_str())
        .response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::App;
    use cpui::Key;
    use cpui_test::{Harness, Role as TestRole, Setup};

    struct Buttons {
        clicks: u32,
        frozen_clicks: u32,
    }

    impl App for Buttons {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.row().children(|ui| {
                if icon_button(ui, IconName::Close, "Close").clicked() {
                    self.clicks += 1;
                }
                if toolbar_button(ui, IconName::Plus, "New", true).clicked() {
                    self.clicks += 1;
                }
                if toolbar_button(ui, IconName::Globe, "Frozen", false).clicked() {
                    self.frozen_clicks += 1;
                }
                if sidebar_toggle_button(ui, false, "Toggle sidebar").clicked() {
                    self.clicks += 1;
                }
            });
        }
    }

    #[test]
    fn buttons_expose_names_and_activate_by_click_and_keyboard() {
        let mut harness = Harness::with(
            Setup::new().size(420, 80),
            Buttons {
                clicks: 0,
                frozen_clicks: 0,
            },
        );
        harness.settle();
        harness.get(TestRole::Button, "Close");
        harness.get(TestRole::Button, "New");
        harness.get(TestRole::Button, "Frozen");
        harness.get(TestRole::Button, "Toggle sidebar");

        harness.click(TestRole::Button, "Close");
        harness.settle();
        assert_eq!(harness.app.clicks, 1, "pointer click activates");

        // Tab 到第二个图标按钮并用 Enter 激活。
        harness.key(Key::Tab);
        harness.settle();
        harness.key(Key::Enter);
        harness.settle();
        assert_eq!(harness.app.clicks, 2, "Enter activates the focused button");

        harness.key(Key::Tab);
        harness.settle();
        harness.key(Key::Space);
        harness.settle();
        assert_eq!(harness.app.clicks, 3, "Space activates the focused button");

        harness.click(TestRole::Button, "Frozen");
        harness.settle();
        assert_eq!(
            harness.app.frozen_clicks, 0,
            "disabled button ignores clicks"
        );
    }
}

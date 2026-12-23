//! 图标按钮薄包装：全部由官方 `ui.button(...).icon(...).icon_only()` 实现。
//!
//! 官方按钮自带焦点环、Enter/Space 激活、读屏角色、禁用变淡与悬停过渡；本模块只统一
//! 应用内的两档图标按钮盒尺寸与 tooltip/aria_label 文案。

use std::fmt::Display;

use cpui::{IconName, Response, Ui};

/// 图标按钮（24 高 small 档）。
pub(crate) fn icon_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
) -> Response {
    let label = tooltip.to_string();
    ui.button("")
        .icon(icon)
        .icon_only()
        .ghost()
        .small()
        .aria_label(label.clone())
        .tooltip(label)
        .response()
}

/// 主工具条图标按钮（32 高 medium 档）；`enabled=false` 用官方 disabled 淡显冻结。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
    enabled: bool,
) -> Response {
    let label = tooltip.to_string();
    ui.button("")
        .icon(icon)
        .icon_only()
        .ghost()
        .aria_label(label.clone())
        .tooltip(label)
        .disabled(!enabled)
        .response()
}

/// 侧栏开关按钮（官方 `Sidebar` / `SidebarCollapsed` 图标）。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl Display,
) -> Response {
    let icon = if collapsed {
        IconName::Sidebar
    } else {
        IconName::SidebarCollapsed
    };
    toolbar_button(ui, icon, tooltip, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{App, Key};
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

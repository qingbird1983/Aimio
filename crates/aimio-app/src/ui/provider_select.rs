//! 带品牌 logo 的下拉(翻译页的免费源 / 模型商)。
//!
//! cpui 的 `select` 不支持图标,这里用自绘触发按钮 + `dropdown_menu` 实现:触发与选项行
//! 都显示 logo,当前项行尾打勾;触发高 32,与设置页其它控件同行同高。

use cpui::{IconName, Ui};

use crate::ui::provider_logo;

/// 一个选项:配置值 + 显示名 + logo 识别信息(名称 / 基址 / 模型提示)。
pub(crate) struct Choice {
    pub value: String,
    pub label: String,
    pub logo_name: String,
    pub logo_url: String,
    pub logo_hint: Option<String>,
}

/// 下拉:返回新选中的值(没选时为 `None`)。宽度固定,触发按钮高 32。
/// 面板由应用层 `ui/menu_system.rs` 自绘（同宽、左侧对齐）。
pub(crate) fn select(
    ui: &mut Ui<'_>,
    menus: &mut crate::ui::menu_system::MenuSystem,
    width: f32,
    current: Option<&str>,
    options: &[Choice],
    placeholder: &str,
) -> Option<String> {
    let theme = ui.theme();
    let (border, size) = (theme.border, theme.font_size);
    let hover = crate::ui::tokens::row_fills(&theme).0;
    let selected = current.and_then(|value| options.iter().find(|option| option.value == value));
    let label = selected
        .map(|option| option.label.clone())
        .unwrap_or_else(|| placeholder.to_owned());
    let trigger = ui
        .row()
        .w(width)
        .h(32.)
        .px(10.)
        .gap(6.)
        .items_center()
        .rounded(theme.radius)
        .border(1, border)
        .children_with_response(|ui| {
            if let Some(option) = selected {
                provider_logo::show(
                    ui,
                    &option.logo_name,
                    &option.logo_url,
                    option.logo_hint.as_deref(),
                    16.,
                );
            }
            ui.text(label.clone()).text_size(size).truncate();
            ui.spacer();
            let muted = ui.theme().muted_foreground;
            crate::ui::icons::icon(ui, IconName::ChevronDown, crate::ui::tokens::ICON_SM, muted);
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                        .rounded(theme.radius)
                        .focusable()
                        .keys(&[cpui::Key::Enter, cpui::Key::Space])
                        .aria_role(cpui::accesskit::Role::Button)
                        .aria_label(label.clone())
                        .paint(|_| {})
                })
                .0
        })
        .0;
    // 面板与触发框同宽、左缘对齐(需求:下拉面板向左加宽到和上面框一样长)。
    crate::ui::menu_system::dropdown(ui, menus, &trigger, cpui::Align::Start, |m| {
        m.width(width);
        m.custom(move |ui| {
            for option in options {
                let (response, _) = ui
                    .row()
                    .w_fill()
                    .min_h(30.)
                    .px(10.)
                    .gap(8.)
                    .items_center()
                    .rounded(crate::ui::tokens::RADIUS_ROW)
                    .hover(|style| style.bg(hover))
                    .children_with_response(|ui| {
                        provider_logo::show(
                            ui,
                            &option.logo_name,
                            &option.logo_url,
                            option.logo_hint.as_deref(),
                            16.,
                        );
                        ui.text(option.label.clone()).text_size(size).truncate();
                        ui.spacer();
                        if current == Some(option.value.as_str()) {
                            let ink = ui.theme().foreground;
                            crate::ui::icons::icon(
                                ui,
                                IconName::Check,
                                crate::ui::tokens::ICON_SM,
                                ink,
                            );
                        }
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                                    .rounded(crate::ui::tokens::RADIUS_ROW)
                                    .focusable()
                                    .keys(&[cpui::Key::Enter, cpui::Key::Space])
                                    .aria_role(cpui::accesskit::Role::ListBoxOption)
                                    .aria_label(option.label.clone())
                                    .paint(|_| {})
                            })
                            .0
                    });
                if crate::ui::components::activated(ui, &response) {
                    return Some(option.value.clone());
                }
            }
            None
        })
    })
}

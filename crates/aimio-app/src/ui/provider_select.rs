//! 带品牌 logo 的下拉(翻译页的免费源 / 模型商)。
//!
//! cpui 的 `select` 不支持图标,这里用自绘触发按钮 + `dropdown_menu` 实现:触发与选项行
//! 都显示 logo,当前项行尾打勾;触发外观/三角/对勾/宽度对齐原生 `ui.select`（见
//! `ui::components::{select_trigger, select_check, SELECT_WIDTH}`）。

use cpui::Ui;

use crate::ui::components::{select_check, select_trigger};
use crate::ui::provider_logo;

/// 一个选项:配置值 + 显示名 + logo 识别信息(名称 / 基址 / 模型提示)。
pub(crate) struct Choice {
    pub value: String,
    pub label: String,
    pub logo_name: String,
    pub logo_url: String,
    pub logo_hint: Option<String>,
}

/// 下拉:返回新选中的值(没选时为 `None`)。宽度由调用方按同页选项统一计算。
/// 面板由应用层 `ui/menu_system.rs` 自绘（同宽、左侧对齐）。
pub(crate) fn select(
    ui: &mut Ui<'_>,
    menus: &mut crate::ui::menu_system::MenuSystem,
    key: &'static str,
    width: f32,
    current: Option<&str>,
    options: &[Choice],
    placeholder: &str,
) -> Option<String> {
    let theme = ui.theme();
    let (size, hover) = (theme.font_size, crate::ui::tokens::row_fills(&theme).0);
    let selected = current.and_then(|value| options.iter().find(|option| option.value == value));
    let label = selected
        .map(|option| option.label.clone())
        .unwrap_or_else(|| placeholder.to_owned());
    let trigger = select_trigger(ui, menus, key, width, label.clone(), |ui| {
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
    });
    // 面板与触发框同宽、左缘对齐(需求:下拉面板向左加宽到和上面框一样长)。
    crate::ui::menu_system::dropdown(ui, menus, &trigger, cpui::Align::Start, |m| {
        m.width(width);
        m.custom(move |ui| {
            for option in options {
                let (response, _) = ui
                    .row()
                    .w_fill()
                    .min_h(30.)
                    .px(8.)
                    .gap(8.)
                    .items_center()
                    .rounded(theme.radius_sm)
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
                            select_check(ui);
                        }
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                                    .rounded(theme.radius_sm)
                                    .focusable()
                                    .keys(&[cpui::Key::Enter, cpui::Key::Space])
                                    .aria_role(cpui::accesskit::Role::ListBoxOption)
                                    .aria_label(option.label.clone())
                                    .paint(|_| {})
                            })
                            .0
                    });
                ui.tooltip(&response, option.label.clone());
                if crate::ui::components::activated(ui, &response) {
                    return Some(option.value.clone());
                }
            }
            None
        })
    })
}

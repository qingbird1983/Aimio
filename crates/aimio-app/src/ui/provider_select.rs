//! 带品牌 logo 的下拉：官方 `button` 触发 + 官方 `dropdown_menu` + `menu_item` 行。

use cpui::{Align, IconName, Side, Ui};

use crate::ui::provider_logo;

/// 一个选项:配置值 + 显示名 + logo 识别信息（名称 / 基址 / 模型提示）。
pub(crate) struct Choice {
    pub value: String,
    pub label: String,
    pub logo_name: String,
    pub logo_url: String,
    pub logo_hint: Option<String>,
}

/// 下拉:返回新选中的值（没选时为 `None`）。
pub(crate) fn select(
    ui: &mut Ui<'_>,
    width: f32,
    current: Option<&str>,
    options: &[Choice],
    placeholder: &str,
) -> Option<String> {
    let selected = current.and_then(|value| options.iter().find(|option| option.value == value));
    let label = selected
        .map(|option| option.label.clone())
        .unwrap_or_else(|| placeholder.to_owned());
    let mut trigger = ui.button(label).outline().w(width);
    if let Some(option) = selected {
        if let Some(bitmap) = provider_logo::bitmap_for(
            &option.logo_name,
            &option.logo_url,
            option.logo_hint.as_deref(),
        ) {
            trigger = trigger.icon(bitmap);
        } else {
            trigger = trigger.icon(IconName::Server);
        }
    }
    let trigger = trigger.response();
    let mut chosen = None;
    ui.dropdown_menu(&trigger)
        .side(Side::Bottom)
        .align(Align::Start)
        .children(|ui| {
            for option in options {
                let mut row = ui.menu_item(option.label.clone());
                if let Some(bitmap) = provider_logo::bitmap_for(
                    &option.logo_name,
                    &option.logo_url,
                    option.logo_hint.as_deref(),
                ) {
                    row = row.icon(bitmap);
                }
                if current == Some(option.value.as_str()) {
                    row = row.checked(true);
                }
                if row.clicked() {
                    chosen = Some(option.value.clone());
                }
            }
        });
    chosen
}

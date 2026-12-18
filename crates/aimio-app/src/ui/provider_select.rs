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
pub(crate) fn select(
    ui: &mut Ui<'_>,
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
        .rounded(8.)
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
        })
        .1;
    // 面板与触发框同宽、左缘对齐(需求:下拉面板向左加宽到和上面框一样长)。
    let align = cpui::Align::Start;
    let mut chosen = None;
    ui.dropdown_menu(&trigger).align(align).children(|ui| {
        // The menu panel adds 4px on each side; hold the rows to the trigger's width.
        ui.column().w(width - 8.).children(|ui| {
            for option in options {
                let key = ("provider-select", option.value.clone());
                let lit = ui.local_mut(&key, || false, |state| *state);
                let row = ui
                    .row()
                    .w_fill()
                    .min_h(30.)
                    .px(10.)
                    .gap(8.)
                    .items_center()
                    .rounded(6.);
                let row = if lit { row.bg(hover) } else { row };
                let response = row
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
                    })
                    .1;
                ui.local_mut(&key, || false, |state| *state = response.hovered());
                if response.clicked() {
                    chosen = Some(option.value.clone());
                    ui.close_popover();
                }
            }
        });
    });
    chosen
}

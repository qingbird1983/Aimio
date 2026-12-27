//! 带品牌 logo 的下拉(翻译页的免费源 / 模型商)。
//!
//! cpui 的 `select` 不支持图标,这里用自绘触发按钮 + `dropdown_menu` 实现:触发与选项行
//! 都显示 logo,当前项行尾打勾;触发外观/三角/对勾/宽度对齐原生 `ui.select`（见
//! `ui::components::{select_trigger, select_check, SELECT_WIDTH}`）。

use cpui::{Rect, Ui};

use crate::ui::components::{select_check, select_trigger};
use crate::ui::provider_logo;
use crate::ui::tokens::nav_fill;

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
    let size = theme.font_size;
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
            const ROW_H: f32 = 30.;
            // 高亮块由上一帧悬停行定位，经弹簧在相邻行间游走（同标准菜单行）。
            let previous: Option<usize> = ui.local("provider-hover", || None);
            let y = previous
                .map(|index| ui.spring("provider-highlight", index as f32 * ROW_H + 1.))
                .unwrap_or(0.);
            let width = ui.available_width();
            let fill = nav_fill(&theme, 1.0);
            // 始终声明节点（仅内容随上一帧悬停行变化），避免同帧增删节点触发布局 pass。
            ui.column()
                .absolute()
                .left(0.)
                .top(y)
                .w(width)
                .h(ROW_H - 2.)
                .children(|ui| {
                    ui.canvas(width, ROW_H - 2.)
                        .pointer_events_none()
                        .paint(move |p| {
                            if previous.is_some() {
                                p.rounded(
                                    Rect::new(0., 0., width, ROW_H - 2.),
                                    theme.radius_sm,
                                    fill,
                                );
                            }
                        });
                });
            let mut hovered = None;
            for (index, option) in options.iter().enumerate() {
                let (response, _) = ui
                    .row()
                    .w_fill()
                    .h(ROW_H)
                    .px(8.)
                    .gap(8.)
                    .items_center()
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
                if response.hovered() {
                    hovered = Some(index);
                }
                if crate::ui::components::activated(ui, &response) {
                    return Some(option.value.clone());
                }
            }
            ui.local_mut("provider-hover", || None::<usize>, |slot| *slot = hovered);
            None
        })
    })
}

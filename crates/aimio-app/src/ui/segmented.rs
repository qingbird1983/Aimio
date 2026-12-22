//! 应用层分段控件（P1 自研，替代 cpui `ui.segmented` 内部样式补丁）。
//!
//! 外观对齐现有分段控件（muted 轨道 + surface 选中块，字号/圆角/内边距取主题），交互补齐：
//! 点击选中、Tab 停在选中项、左右/Home/End 切换并移动焦点、Enter/Space 选中、禁用项跳过；
//! 无障碍暴露 `RadioGroup` + 每项 `RadioButton` 名称。不复用 cpui 的 Segmented/SegmentedItem。

use cpui::accesskit::Role;
use cpui::{Font, IconName, Key, Painter, Rect, Response, Sizing, Ui, Widget};

use crate::ui::tokens::SEGMENT_INSET;

const KEYS: &[Key] = &[
    Key::Left,
    Key::Right,
    Key::Home,
    Key::End,
    Key::Enter,
    Key::Space,
];

/// 声明一个应用层分段控件；`value` 选中值，`children` 里声明各段。
pub(crate) fn segmented<'u, 'a, V: Copy + PartialEq>(
    ui: &'u mut Ui<'a>,
    value: &'u mut V,
) -> Segmented<'u, 'a, V> {
    Segmented {
        ui,
        value,
        fill: false,
        aria_label: None,
    }
}

pub(crate) struct Segmented<'u, 'a, V> {
    ui: &'u mut Ui<'a>,
    value: &'u mut V,
    fill: bool,
    aria_label: Option<String>,
}

impl<'u, 'a, V: Copy + PartialEq> Segmented<'u, 'a, V> {
    /// 占满可用宽度，各段等分。
    pub(crate) fn w_fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// 组的无障碍名称（可选）。
    pub(crate) fn aria_label(mut self, text: impl Into<String>) -> Self {
        self.aria_label = Some(text.into());
        self
    }

    /// 声明各段并绘制，返回值是否发生变化。
    pub(crate) fn children(self, f: impl FnOnce(&mut SegmentedItems<'_, V>)) -> bool {
        let Segmented {
            ui,
            value,
            fill,
            aria_label,
        } = self;
        let mut items: Vec<SegmentedItemData<V>> = Vec::new();
        f(&mut SegmentedItems { items: &mut items });
        if items.is_empty() {
            return false;
        }
        let mut changed = false;
        let widget = TrackWidget {
            items,
            value,
            changed: &mut changed,
            fill,
        };
        let mut element = ui.add(widget).aria_role(Role::RadioGroup);
        if let Some(label) = aria_label {
            element = element.aria_label(label);
        }
        let _ = element.response();
        changed
    }
}

pub(crate) struct SegmentedItems<'u, V> {
    items: &'u mut Vec<SegmentedItemData<V>>,
}

impl<V: Copy> SegmentedItems<'_, V> {
    /// 声明一个分段；返回可链式设置图标/禁用/提示的配置句柄。
    pub(crate) fn item(&mut self, value: V, text: impl Into<String>) -> &mut SegmentedItemData<V> {
        self.items.push(SegmentedItemData {
            value,
            text: text.into(),
            icon: None,
            icon_only: false,
            tooltip: None,
            disabled: false,
        });
        self.items.last_mut().expect("just pushed")
    }
}

/// 单个分段的声明数据（链式配置 `.icon()` / `.icon_only()` / `.tooltip()` / `.disabled()`）。
pub(crate) struct SegmentedItemData<V> {
    value: V,
    text: String,
    icon: Option<IconName>,
    icon_only: bool,
    tooltip: Option<String>,
    disabled: bool,
}

impl<V> SegmentedItemData<V> {
    /// 禁用单个分段（如分栏/源码下无效的页宽档位：仍显示当前档但不可操作）。
    pub(crate) fn disabled(&mut self, disabled: bool) -> &mut Self {
        self.disabled = disabled;
        self
    }
}

// icon / icon_only / tooltip 尚无调用方（预留的链式配置）；首个使用方接入后移除标注。
#[allow(dead_code)]
impl<V> SegmentedItemData<V> {
    pub(crate) fn icon(&mut self, icon: IconName) -> &mut Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn icon_only(&mut self) -> &mut Self {
        self.icon_only = true;
        self
    }

    pub(crate) fn tooltip(&mut self, text: impl Into<String>) -> &mut Self {
        self.tooltip = Some(text.into());
        self
    }
}

struct TrackWidget<'v, V> {
    items: Vec<SegmentedItemData<V>>,
    value: &'v mut V,
    changed: &'v mut bool,
    fill: bool,
}

impl<V: Copy + PartialEq> Widget for TrackWidget<'_, V> {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let TrackWidget {
            items,
            value,
            changed,
            fill,
        } = self;
        let theme = ui.theme();
        let font = Font::ui(theme.font_size);
        let metrics = ui.font_system().metrics(font);
        let (ascent, descent) = (metrics.ascent, metrics.descent);
        let item_h = theme.control_height - 2.0 * SEGMENT_INSET;
        let icon_size = theme.font_size + 2.0;
        let gap = theme.spacing * 0.75;
        let pad_x = theme.spacing * 1.25;
        let widths = item_widths(
            &items,
            ui.font_system(),
            &font,
            item_h,
            icon_size,
            gap,
            pad_x,
        );
        let any_selected = items
            .iter()
            .any(|item| !item.disabled && item.value == *value);
        let first_enabled = items.iter().position(|item| !item.disabled);

        let mut responses: Vec<Response> = Vec::with_capacity(items.len());
        let mut track = ui
            .column()
            .h(theme.control_height)
            .p(SEGMENT_INSET)
            .rounded(theme.radius)
            .bg(theme.muted);
        if fill {
            track = track.w_fill();
        }
        let track_response = track
            .children_with_response(|ui| {
                let mut row = ui.row().h_fill();
                if fill {
                    row = row.w_fill();
                }
                row.children(|ui| {
                    for (index, item) in items.iter().enumerate() {
                        let selected = item.value == *value;
                        let tab_stop = selected || (!any_selected && first_enabled == Some(index));
                        let widget = SegmentedItemWidget {
                            label: item.text.clone(),
                            icon: item.icon,
                            icon_only: item.icon_only,
                            selected,
                            disabled: item.disabled,
                            width: if fill {
                                Sizing::FILL
                            } else {
                                Sizing::Fixed(widths[index])
                            },
                            height: item_h,
                            font,
                            ascent,
                            descent,
                            gap,
                            icon_size,
                        };
                        let mut element = ui
                            .add(widget)
                            .tab_stop(tab_stop)
                            .aria_role(Role::RadioButton)
                            .aria_label(item.text.as_str())
                            .disabled(item.disabled);
                        if let Some(tooltip) = item.tooltip.as_deref() {
                            element = element.tooltip(tooltip);
                        }
                        responses.push(element.response());
                    }
                });
            })
            .1;

        handle_interaction(ui, &items, value, &responses, changed);
        if *changed {
            ui.waker().wake();
        }
        track_response
    }
}

fn handle_interaction<V: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    items: &[SegmentedItemData<V>],
    value: &mut V,
    responses: &[Response],
    changed: &mut bool,
) {
    for (index, response) in responses.iter().enumerate() {
        let item = &items[index];
        if !item.disabled && response.clicked() && *value != item.value {
            *value = item.value;
            *changed = true;
        }
    }
    let Some(focused) = responses.iter().position(|response| response.focused()) else {
        return;
    };
    if items[focused].disabled {
        return;
    }
    let response = &responses[focused];
    let mut target = None;
    if ui.key_pressed_on(response, Key::Left) {
        target = step(items, focused, -1);
    } else if ui.key_pressed_on(response, Key::Right) {
        target = step(items, focused, 1);
    } else if ui.key_pressed_on(response, Key::Home) {
        target = items.iter().position(|item| !item.disabled);
    } else if ui.key_pressed_on(response, Key::End) {
        target = items.iter().rposition(|item| !item.disabled);
    } else if ui.key_pressed_on(response, Key::Enter) || ui.key_pressed_on(response, Key::Space) {
        if *value != items[focused].value {
            *value = items[focused].value;
            *changed = true;
        }
        return;
    }
    if let Some(target) = target {
        if *value != items[target].value {
            *value = items[target].value;
            *changed = true;
        }
        ui.focus(&responses[target]);
    }
}

fn step<V>(items: &[SegmentedItemData<V>], from: usize, dir: isize) -> Option<usize> {
    let len = items.len() as isize;
    let mut at = from as isize;
    for _ in 0..len {
        at = (at + dir).rem_euclid(len);
        if !items[at as usize].disabled {
            return Some(at as usize);
        }
    }
    None
}

fn item_widths<V>(
    items: &[SegmentedItemData<V>],
    system: &cpui::FontSystem,
    font: &Font,
    item_h: f32,
    icon_size: f32,
    gap: f32,
    pad_x: f32,
) -> Vec<f32> {
    items
        .iter()
        .map(|item| {
            if item.icon_only && item.icon.is_some() {
                return item_h;
            }
            let text = system.measure(*font, &item.text);
            let icon = item.icon.map_or(0.0, |_| icon_size);
            let inner = if item.icon.is_some() && !item.text.is_empty() {
                icon + gap + text
            } else {
                icon + text
            };
            2.0 * pad_x + inner
        })
        .collect()
}

struct SegmentedItemWidget {
    label: String,
    icon: Option<IconName>,
    icon_only: bool,
    selected: bool,
    disabled: bool,
    width: Sizing,
    height: f32,
    font: Font,
    ascent: f32,
    descent: f32,
    gap: f32,
    icon_size: f32,
}

impl Widget for SegmentedItemWidget {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let SegmentedItemWidget {
            label,
            icon,
            icon_only,
            selected,
            disabled,
            width,
            height,
            font,
            ascent,
            descent,
            gap,
            icon_size,
        } = self;
        let theme = ui.theme();
        let text_color = if disabled {
            theme.foreground.alpha(theme.disabled_opacity)
        } else {
            theme.foreground
        };
        let text_w = if icon_only {
            0.0
        } else {
            ui.font_system().measure(font, &label)
        };
        let icon_w = if icon.is_some() && !icon_only {
            icon_size + gap
        } else {
            0.0
        };
        let content_w = icon_w + text_w;
        let text_y = (height - (ascent + descent)) / 2.0;
        let canvas_width = width;
        let scale = ui.scale_factor();
        ui.canvas(canvas_width, height)
            .rounded(theme.radius_sm)
            .focusable()
            .keys(KEYS)
            .paint(move |p: &mut Painter<'_>| {
                let (w, h) = p.size();
                let start_x = ((w - content_w) / 2.0).max(0.0);
                let text_x = start_x + icon_w;
                let icon_rect = if icon_only {
                    Rect::new(
                        (w - icon_size) / 2.0,
                        (h - icon_size) / 2.0,
                        icon_size,
                        icon_size,
                    )
                } else {
                    Rect::new(start_x, (h - icon_size) / 2.0, icon_size, icon_size)
                };
                if selected {
                    p.rounded(Rect::new(0.0, 0.0, w, h), theme.radius_sm, theme.surface);
                }
                if let Some(icon) = icon {
                    crate::ui::icons::paint(p, icon, icon_rect, text_color, scale);
                }
                if !icon_only && !label.is_empty() {
                    p.text(font, (text_x, text_y), label.as_str(), text_color);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{App, Key, Ui};
    use cpui_test::{Harness, Role, Setup};

    struct Choice(i32);

    impl App for Choice {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            segmented(ui, &mut self.0).children(|group| {
                group.item(0, "First");
                group.item(1, "Second");
                group.item(2, "Third").disabled(true);
            });
        }
    }

    #[test]
    fn exposes_radio_group_and_activates_by_keyboard() {
        let mut harness = Harness::with(Setup::new().size(320, 80), Choice(0));
        harness.settle();
        assert_eq!(harness.all(Role::RadioGroup).len(), 1);
        harness.get(Role::RadioButton, "First");
        harness.get(Role::RadioButton, "Second");
        harness.get(Role::RadioButton, "Third");

        // Tab enters the selected segment; Right moves selection to Second.
        harness.key(Key::Tab);
        harness.settle();
        let focused = harness.focused().expect("focused segment");
        assert_eq!(focused.name(), Some("First"));
        harness.key(Key::Right);
        harness.settle();
        assert_eq!(harness.app.0, 1);
        let focused = harness.focused().expect("focus follows selection");
        assert_eq!(focused.name(), Some("Second"));

        // Right wraps past the disabled third segment back to First.
        harness.key(Key::Right);
        harness.settle();
        assert_eq!(harness.app.0, 0);
        assert_eq!(
            harness.focused().and_then(|e| e.name().map(str::to_owned)),
            Some("First".to_owned())
        );

        // End skips disabled Third and goes to Second; Home returns to First.
        harness.key(Key::End);
        harness.settle();
        assert_eq!(harness.app.0, 1);
        harness.key(Key::Home);
        harness.settle();
        assert_eq!(harness.app.0, 0);
    }

    #[test]
    fn pointer_click_activates() {
        let mut harness = Harness::with(Setup::new().size(320, 80), Choice(0));
        harness.settle();
        harness.click(Role::RadioButton, "Second");
        harness.settle();
        assert_eq!(harness.app.0, 1);
    }
}

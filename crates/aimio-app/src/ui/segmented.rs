//! 分段控件薄包装：轨道、分段、键盘、焦点、读屏与滑动卡片全部由官方 `ui.segmented` 实现。

use cpui::{IconName, Ui};

/// 声明一个分段控件；`value` 选中值，`children` 里声明各段。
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
        let mut control = ui.segmented(value);
        if fill {
            control = control.w_fill();
        }
        if let Some(label) = aria_label {
            control = control.aria_label(label);
        }
        control.children(|group| {
            for item in items {
                group.item(item.value, item.text).disabled(item.disabled);
            }
        })
    }
}

pub(crate) struct SegmentedItems<'u, V> {
    items: &'u mut Vec<SegmentedItemData<V>>,
}

impl<V: Copy> SegmentedItems<'_, V> {
    /// 声明一个分段。
    pub(crate) fn item(&mut self, value: V, text: impl Into<String>) -> &mut SegmentedItemData<V> {
        self.items.push(SegmentedItemData {
            value,
            text: text.into(),
            disabled: false,
        });
        self.items.last_mut().expect("just pushed")
    }
}

/// 单个分段的声明数据。
pub(crate) struct SegmentedItemData<V> {
    value: V,
    text: String,
    disabled: bool,
}

impl<V> SegmentedItemData<V> {
    /// 禁用单个分段。
    pub(crate) fn disabled(&mut self, disabled: bool) -> &mut Self {
        self.disabled = disabled;
        self
    }
}

// 保留官方分段支持的图标配置入口（当前调用点未用）。
#[allow(dead_code)]
impl<V> SegmentedItemData<V> {
    pub(crate) fn icon(&mut self, _icon: IconName) -> &mut Self {
        self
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

        harness.key(Key::Tab);
        harness.settle();
        let focused = harness.focused().expect("focused segment");
        assert_eq!(focused.name(), Some("First"));
        harness.key(Key::Right);
        harness.settle();
        assert_eq!(harness.app.0, 1);
        let focused = harness.focused().expect("focus follows selection");
        assert_eq!(focused.name(), Some("Second"));

        harness.key(Key::Right);
        harness.settle();
        assert_eq!(harness.app.0, 0);
        assert_eq!(
            harness.focused().and_then(|e| e.name().map(str::to_owned)),
            Some("First".to_owned())
        );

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

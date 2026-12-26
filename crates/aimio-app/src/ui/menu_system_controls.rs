//! 菜单开合状态控制（Phase-24 Q-204-A 自 `menu_system.rs` 拆出守体积）：
//! 帧号推进、开/关标记与「逻辑是否已打开」查询；渲染留在父模块。

use cpui::{Align, Rect, Response};

use super::{MenuSystem, OpenMenu};

impl MenuSystem {
    /// 每帧（每个 pass）开头调用：推进帧号，供 `end_frame` 清理未再声明的菜单。
    pub(crate) fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    /// `App::ui` 结尾调用：本帧没有再声明的打开菜单自动关闭（目标被滚出/切页）。
    pub(crate) fn end_frame(&mut self) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.seen != self.frame)
        {
            self.open = None;
        }
    }

    /// 在指定点打开右键式菜单（卡片「⋯」等程序化入口）：`target` 的 id 作为菜单键。
    pub(crate) fn open_at(&mut self, target: &Response, at: (f32, f32)) {
        self.open = Some(OpenMenu {
            key: target.id(),
            anchor: target.rect(),
            point: Some(at),
            align: Align::Start,
            just_opened: true,
            closing: false,
            entered: false,
            focus_taken: false,
            return_focus: Some(*target),
            submenu: None,
            lit_y: None,
            sub_lit_y: None,
            seen: self.frame,
        });
    }

    /// 锚定到指定矩形（如下方 4px、右对齐）：key 仍用 target 的 id，与右键菜单共用状态。
    pub(crate) fn open_anchored(&mut self, target: &Response, anchor: Rect, align: Align) {
        self.open = Some(OpenMenu {
            key: target.id(),
            anchor,
            point: None,
            align,
            just_opened: true,
            closing: false,
            entered: false,
            focus_taken: false,
            return_focus: Some(*target),
            submenu: None,
            lit_y: None,
            sub_lit_y: None,
            seen: self.frame,
        });
    }

    /// 指定目标上是否有菜单打开（编辑页右键菜单/工具栏互斥用）。
    pub(crate) fn is_open_on(&self, target: &Response) -> bool {
        self.is_open(target.id())
    }

    pub(crate) fn is_open(&self, key: cpui::Id) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.key == key && !open.closing)
    }

    pub(super) fn open_dropdown(&mut self, trigger: &Response, align: Align) {
        self.open = Some(OpenMenu {
            key: trigger.id(),
            anchor: trigger.rect(),
            point: None,
            align,
            just_opened: true,
            closing: false,
            entered: false,
            focus_taken: false,
            return_focus: trigger.focused().then_some(*trigger),
            submenu: None,
            lit_y: None,
            sub_lit_y: None,
            seen: self.frame,
        });
    }
}

//! 菜单系统（`ui/menu_system.rs`）的 Harness 行为测试：开合、键盘漫游、禁用、角色与焦点归还。

use super::*;
use cpui::App;
use cpui_test::{Harness, Role as TestRole, Setup};

struct MenuApp {
    menus: MenuSystem,
    trigger_clicks: u32,
    last: Option<&'static str>,
    checks: bool,
}

impl MenuApp {
    fn new() -> Self {
        Self {
            menus: MenuSystem::default(),
            trigger_clicks: 0,
            last: None,
            checks: false,
        }
    }
}

impl App for MenuApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.menus.begin_frame();
        let trigger = crate::ui::buttons::toolbar_button(ui, IconName::More, "More", true);
        if trigger.clicked() {
            self.trigger_clicks += 1;
        }
        let checks = self.checks;
        let mut chosen =
            crate::ui::menu_system::dropdown(ui, &mut self.menus, &trigger, Align::Start, |m| {
                m.item(Item::new("Open").icon(IconName::FolderOpen), "open");
                m.item(Item::new("Disabled").disabled(true), "disabled");
                m.separator();
                m.item(Item::new("Delete").icon(IconName::Trash).danger(), "delete");
                m.item(Item::new("Toggle").checked(checks), "toggle");
            });
        if chosen.is_none() {
            let target = ui
                .canvas(160.0, 160.0)
                .aria_role(Role::Button)
                .aria_label("target")
                .paint(|p| {
                    p.rounded(Rect::new(0.0, 0.0, 160.0, 160.0), 4.0, p.theme().surface);
                });
            chosen = crate::ui::menu_system::context(ui, &mut self.menus, &target, |m| {
                m.item(Item::new("Rename").icon(IconName::Edit), "rename");
                m.item(Item::new("Remove").danger(), "remove");
            });
        }
        if let Some(value) = chosen {
            self.last = Some(value);
            if value == "toggle" {
                self.checks = !self.checks;
            }
        }
        self.menus.end_frame();
    }
}

#[test]
fn dropdown_opens_by_click_and_keyboard_and_selects() {
    let mut harness = Harness::with(Setup::new().size(420, 320), MenuApp::new());
    harness.settle();
    harness.click(TestRole::Button, "More");
    harness.settle();
    harness.get(TestRole::MenuItem, "Open");
    harness.get(TestRole::MenuItem, "Disabled");
    harness.get(TestRole::MenuItem, "Delete");

    // Disabled row ignores clicks and leaves the menu open.
    harness.click(TestRole::MenuItem, "Disabled");
    harness.settle();
    assert!(
        harness.app.last.is_none(),
        "disabled item must not activate"
    );
    assert!(harness.find(TestRole::MenuItem, "Disabled").is_some());

    // Pointer click selects and closes; focus returns to the trigger.
    harness.click(TestRole::MenuItem, "Delete");
    harness.settle();
    assert_eq!(harness.app.last, Some("delete"));
    assert!(harness.find(TestRole::MenuItem, "Delete").is_none());
    let focused = harness.focused().expect("focus restored to trigger");
    assert_eq!(focused.node.role(), TestRole::Button);
    assert_eq!(focused.name(), Some("More"));

    // Keyboard: open with click, Down moves past disabled?  Order: Open, Disabled(skip), Delete, Toggle.
    harness.click(TestRole::Button, "More");
    harness.settle();
    // First enabled row focused on open. Down moves to Delete, End to Toggle, Home to Open.
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.last, Some("toggle"));
    // Toggle stays open (checked item).
    harness.get(TestRole::MenuItem, "Toggle");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.last, Some("open"));
    assert!(harness.find(TestRole::MenuItem, "Open").is_none());
}

#[test]
fn escape_and_outside_click_close_and_context_menu_works() {
    let mut harness = Harness::with(Setup::new().size(420, 320), MenuApp::new());
    harness.settle();
    // Context menu on target.
    harness.secondary_click(TestRole::Button, "target");
    harness.settle();
    harness.get(TestRole::MenuItem, "Rename");
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.find(TestRole::MenuItem, "Rename").is_none());
    assert!(
        harness.all(TestRole::Menu).is_empty(),
        "Escape closes the menu panel"
    );

    harness.secondary_click(TestRole::Button, "target");
    harness.settle();
    harness.get(TestRole::MenuItem, "Rename");
    // Outside press closes the menu and does not click the trigger (trigger_clicks unchanged).
    let before = harness.app.trigger_clicks;
    harness.click_at((5.0, 300.0));
    harness.settle();
    assert!(harness.find(TestRole::MenuItem, "Rename").is_none());
    assert_eq!(harness.app.trigger_clicks, before);
    // Keyboard selection in the context menu.
    harness.secondary_click(TestRole::Button, "target");
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.last, Some("remove"));
}

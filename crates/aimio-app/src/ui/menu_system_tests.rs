//! 菜单系统（`ui/menu_system.rs`）的 Harness 行为测试：开合、键盘漫游、禁用、角色与焦点归还。

use super::*;
use cpui::App;
use cpui_test::{Harness, Role as TestRole, Setup};

struct MenuApp {
    menus: MenuSystem,
    trigger_clicks: u32,
    last: Option<&'static str>,
}

impl MenuApp {
    fn new() -> Self {
        Self {
            menus: MenuSystem::default(),
            trigger_clicks: 0,
            last: None,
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
        let mut chosen =
            crate::ui::menu_system::dropdown(ui, &mut self.menus, &trigger, Align::Start, |m| {
                m.item(Item::new("Open").icon(IconName::FolderOpen), "open");
                m.item(Item::new("Disabled").disabled(true), "disabled");
                m.separator();
                m.item(Item::new("Delete").icon(IconName::Trash).danger(), "delete");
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

    // Keyboard: open with click, Down moves past disabled items.
    // Order: Open, Disabled(skip), Delete.
    harness.click(TestRole::Button, "More");
    harness.settle();
    // First enabled row focused on open. End to Delete, Home to Open.
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.last, Some("delete"));
    harness.click(TestRole::Button, "More");
    harness.settle();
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

/// 带子菜单的最小菜单（子菜单键盘/指针协议回归；不影响上方 MenuApp 的菜单内容）。
struct SubmenuApp {
    menus: MenuSystem,
    last: Option<&'static str>,
}

impl SubmenuApp {
    fn new() -> Self {
        Self {
            menus: MenuSystem::default(),
            last: None,
        }
    }
}

impl App for SubmenuApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.menus.begin_frame();
        let trigger = crate::ui::buttons::toolbar_button(ui, IconName::More, "More", true);
        let chosen =
            crate::ui::menu_system::dropdown(ui, &mut self.menus, &trigger, Align::Start, |m| {
                m.item(Item::new("Plain"), "plain");
                m.submenu("Folder", |m| {
                    m.item(Item::new("Inner"), "inner");
                });
            });
        if let Some(value) = chosen {
            self.last = Some(value);
        }
        self.menus.end_frame();
    }
}

#[test]
fn submenu_parent_reaches_keyboard_and_esc_collapses_submenu_first() {
    let mut harness = Harness::with(Setup::new().size(420, 320), SubmenuApp::new());
    harness.settle();
    harness.click(TestRole::Button, "More");
    harness.settle();
    harness.get(TestRole::MenuItem, "Folder");

    // 键盘展开（审计 28·7）：Down 到父行，按 Enter 展开子菜单。
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.get(TestRole::MenuItem, "Inner");

    // Esc 先收子菜单、菜单保持打开；再按 Esc 才关整个菜单（审计 28·18）。
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.find(TestRole::MenuItem, "Inner").is_none(),
        "first Esc must collapse the submenu"
    );
    assert!(
        harness.find(TestRole::MenuItem, "Folder").is_some(),
        "the menu itself stays open while the submenu collapses"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.find(TestRole::MenuItem, "Folder").is_none(),
        "second Esc closes the menu"
    );
}

#[test]
fn submenu_pointer_protocol_keeps_open_over_secondary_panel() {
    let mut harness = Harness::with(Setup::new().size(420, 320), SubmenuApp::new());
    harness.settle();
    harness.click(TestRole::Button, "More");
    harness.settle();

    // 悬停父行展开；移入二级面板（主行不再 hover）时 prev_submenu 兜底保持展开；
    // 悬停普通项收起（审计 28·12：此前整条指针协议零测试）。
    harness.hover(TestRole::MenuItem, "Folder");
    harness.settle();
    harness.get(TestRole::MenuItem, "Inner");
    let inner = harness.get(TestRole::MenuItem, "Inner").rect();
    harness.move_to((inner.x + inner.w / 2., inner.y + inner.h / 2.));
    harness.settle();
    assert!(
        harness.find(TestRole::MenuItem, "Inner").is_some(),
        "moving into the secondary panel must keep the submenu open"
    );
    harness.hover(TestRole::MenuItem, "Plain");
    harness.settle();
    assert!(
        harness.find(TestRole::MenuItem, "Inner").is_none(),
        "hovering a plain item collapses the submenu"
    );
}

/// 自绘画布触发器（provider_select / icon_select 同款透明覆盖层）：键盘聚焦后 Enter 打开下拉。
struct CanvasTriggerApp {
    menus: MenuSystem,
    last: Option<&'static str>,
}

impl App for CanvasTriggerApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.menus.begin_frame();
        let trigger = ui
            .row()
            .w(120.)
            .h(32.)
            .children_with_response(|ui| {
                ui.text("Choose");
                ui.column()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .w_fill()
                    .h_fill()
                    .children_with_response(|ui| {
                        ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label("Choose")
                            .paint(|_| {})
                    })
                    .0
            })
            .0;
        if let Some(value) =
            crate::ui::menu_system::dropdown(ui, &mut self.menus, &trigger, Align::Start, |m| {
                m.item(Item::new("Alpha"), "alpha");
                m.item(Item::new("Beta"), "beta");
            })
        {
            self.last = Some(value);
        }
        self.menus.end_frame();
    }
}

#[test]
fn canvas_dropdown_opens_with_keyboard_and_selects() {
    let mut harness = Harness::with(
        Setup::new().size(420, 320),
        CanvasTriggerApp {
            menus: MenuSystem::default(),
            last: None,
        },
    );
    harness.settle();
    harness.key(Key::Tab);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.get(TestRole::MenuItem, "Alpha");
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.last, Some("alpha"));
}

#[test]
fn menu_enter_and_exit_use_panel_motion_and_ignore_input_while_fading() {
    let mut harness = Harness::with(Setup::new().motion(true).size(420, 320), MenuApp::new());
    harness.settle();
    harness.click(TestRole::Button, "More");
    // 动效开启：打开后进度仍在途中，菜单已经渲染，可被找到。
    harness.advance(std::time::Duration::from_millis(16));
    harness.get(TestRole::MenuItem, "Open");
    assert!(harness.app.menus.open.as_ref().is_some_and(|o| !o.closing));
    harness.settle();

    // 选中后立即：业务值已取到、逻辑上已关闭，但会话仍在按进度淡出。
    harness.click(TestRole::MenuItem, "Delete");
    assert_eq!(harness.app.last, Some("delete"));
    let key = harness
        .app
        .menus
        .open
        .as_ref()
        .expect("fading menu kept")
        .key;
    assert!(harness.app.menus.open.as_ref().is_some_and(|o| o.closing));
    assert!(!harness.app.menus.is_open(key));
    // 淡出中面板仍绘制（a11y 可见），但行不响应点击（不产生新的选中）。
    harness.app.last = None;
    harness.advance(std::time::Duration::from_millis(32));
    harness.get(TestRole::MenuItem, "Open");
    harness.click(TestRole::MenuItem, "Open");
    assert_eq!(harness.app.last, None, "fading menu must ignore input");
    // 进度归零后本体丢弃。
    harness.settle();
    assert!(harness.app.menus.open.is_none());
    assert!(harness.find(TestRole::MenuItem, "Open").is_none());
}

#[test]
fn menu_close_is_immediate_when_motion_is_disabled() {
    let mut harness = Harness::with(Setup::new().size(420, 320), MenuApp::new());
    harness.settle();
    harness.click(TestRole::Button, "More");
    harness.settle();
    harness.click(TestRole::MenuItem, "Delete");
    assert_eq!(harness.app.last, Some("delete"));
    // reduce_motion（theme.motion == 0）：关闭直达终态，不留淡出会话。
    assert!(harness.app.menus.open.is_none());
    assert!(harness.find(TestRole::MenuItem, "Open").is_none());
}

/// 品牌 logo 下拉（翻译页免费源/模型商同实现）：自定义行带游走高亮且仍可点选。
struct ProviderApp {
    menus: MenuSystem,
    current: Option<String>,
    chosen: Option<String>,
}

impl App for ProviderApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.menus.begin_frame();
        let choices = [
            crate::ui::provider_select::Choice {
                value: "a".to_owned(),
                label: "Alpha".to_owned(),
                logo_name: "openai".to_owned(),
                logo_url: String::new(),
                logo_hint: None,
            },
            crate::ui::provider_select::Choice {
                value: "b".to_owned(),
                label: "Beta".to_owned(),
                logo_name: "deepseek".to_owned(),
                logo_url: String::new(),
                logo_hint: None,
            },
        ];
        if let Some(value) = crate::ui::provider_select::select(
            ui,
            &mut self.menus,
            "provider-probe",
            180.,
            self.current.as_deref(),
            &choices,
            "",
        ) {
            self.chosen = Some(value);
        }
        self.menus.end_frame();
    }
}

#[test]
fn provider_dropdown_selects_option_with_glide_highlight() {
    use std::time::Duration;
    let mut harness = Harness::with(
        Setup::new().motion(true).size(420, 320),
        ProviderApp {
            menus: MenuSystem::default(),
            current: Some("a".to_owned()),
            chosen: None,
        },
    );
    harness.settle();
    harness.click(TestRole::Button, "Alpha");
    harness.settle();
    let beta = harness.get(TestRole::ListBoxOption, "Beta").rect();
    harness.move_to((beta.x + beta.w / 2., beta.y + beta.h / 2.));
    harness.advance(Duration::from_millis(16));
    harness.click(TestRole::ListBoxOption, "Beta");
    harness.settle();
    assert_eq!(harness.app.chosen.as_deref(), Some("b"));
}

//! 菜单面板渲染与关闭收尾（自 `menu_system.rs` 外移控体量）。

use super::*;

pub(super) fn close_menu(ui: &mut Ui<'_>, menus: &mut MenuSystem) {
    let Some(open) = menus.open.as_mut() else {
        return;
    };
    if open.closing {
        return;
    }
    open.closing = true;
    if open.focus_taken {
        // 关闭前清掉菜单行上的焦点；可聚焦的目标（编辑器/按钮）再接回焦点，
        // 不可聚焦的目标（侧栏行/卡片命中层）只清不挂空焦点。
        ui.clear_focus();
        if let Some(target) = open.return_focus {
            ui.focus(&target);
        }
    }
    ui.request_repaint();
}

pub(super) fn render_open<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    // 本帧被声明：刷新 seen，取当前关闭/定位所需状态。
    let open = menus.open.as_mut()?;
    open.seen = menus.frame;
    let key = open.key;
    let anchor = open.anchor;
    let point = open.point;
    let align = open.align;
    let closing = open.closing;
    let entered = open.entered;
    open.entered = true;

    // Q-204-A：进入/退出进度由统一 panel 预设驱动；关闭进度归零后本体才真正丢弃。
    // cpui 的 `animate_with` 首次见键即落在 target：进场首帧先以 0 落位，再向打开态推进。
    let progress = if entered {
        motion::fold(ui, ("menu-panel", key), !closing)
    } else {
        let _ = motion::fold(ui, ("menu-panel", key), false);
        motion::fold(ui, ("menu-panel", key), !closing)
    };
    if closing && progress <= 0.0 {
        menus.open = None;
        return None;
    }

    if !closing && ui.take_key(Key::Escape) {
        // Windows 菜单惯例（审计 28·18）：子菜单展开时 Esc 先收子菜单，再按才关整个菜单。
        if menus
            .open
            .as_ref()
            .is_some_and(|open| open.submenu.is_some())
        {
            if let Some(open) = menus.open.as_mut() {
                open.submenu = None;
            }
            ui.request_repaint();
            return None;
        }
        close_menu(ui, menus);
        return None;
    }

    // 全屏透明遮罩：接住外部按下并关闭（不触发下层控件）。
    let (win_w, win_h) = ui.window_size();
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if !closing && (mask.pressed() || mask.secondary_clicked()) {
                outside = true;
            }
        });
    if outside {
        close_menu(ui, menus);
        return None;
    }

    let mut builder = MenuBuilder::new();
    body(&mut builder);
    let MenuBuilder { entries, width } = builder;

    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
    let small = Font::ui(theme.font_size_sm);
    let icon_slot = crate::ui::tokens::nav_icon_slot(&theme);
    let any_icon = entries.iter().any(
        |entry| matches!(entry, Entry::Item(item, _) if item.icon.is_some() || item.badge.is_some()),
    );
    let max_row_w = panel_width(ui, &entries, font, small, icon_slot, any_icon);
    let panel_w = width.unwrap_or((max_row_w + 2.0 * PANEL_PAD).max(MENU_MIN_WIDTH));
    let inner_w = (panel_w - 2.0 * PANEL_PAD).max(0.0);
    let place = match point {
        Some((x, y)) => Place::At(x, y),
        None => Place::Anchored {
            anchor,
            side: Side::Bottom,
            align,
        },
    };

    let prev_submenu = menus.open.as_ref().and_then(|open| open.submenu);
    let mut state = PanelState {
        chosen: None,
        rows: Vec::new(),
        submenus: Vec::new(),
        hovered_submenu: None,
        hovered_item: false,
        active: None,
    };
    let just_opened = menus
        .open
        .as_ref()
        .is_some_and(|open| open.just_opened && !open.closing);
    let widget = MenuPanelWidget {
        place,
        inner_w,
        panel_w,
        entries,
        any_icon,
        progress,
        slide: (0.0, motion::slot(progress, 4.0)),
        interactive: !closing,
        lit_y: menus.open.as_ref().and_then(|open| open.lit_y),
        lit_key: (key, 0),
        state: &mut state,
    };
    let panel_resp = ui.add(widget).aria_role(Role::Menu).response();

    let active_submenu = if closing {
        prev_submenu
    } else {
        match (state.hovered_submenu, state.hovered_item) {
            (Some(index), _) => Some(index),
            (None, true) => None,
            (None, false) => prev_submenu,
        }
    };
    let has_submenu = active_submenu.is_some();
    let focused_pos = if closing {
        None
    } else {
        state.rows.iter().position(|row| row.focused())
    };
    // 活动行局部 y（相对面板内容区）：悬停/焦点行优先；刚打开时以第一行为目标。
    let main_lit = if closing {
        None
    } else {
        let origin = panel_resp.rect().y;
        let active = state
            .active
            .or_else(|| (just_opened && !state.rows.is_empty()).then_some(0));
        active
            .and_then(|index| state.rows.get(index))
            .map(|row| row.rect().y - origin)
    };
    if !closing {
        if let Some(open) = menus.open.as_mut() {
            open.just_opened = false;
            open.submenu = active_submenu;
            open.lit_y = main_lit;
            if !state.rows.is_empty() {
                open.focus_taken = true;
            }
        }
        if just_opened && let Some(y) = main_lit {
            ui.snap_spring(("menu-lit", (key, 0)), y);
        }
        if let Some(value) = state.chosen.take() {
            close_menu(ui, menus);
            return Some(value);
        }
    }

    // 未展开的子菜单同样以 0 预热键：首次展开才能从 0 淡入（cpui 首次见键即落 target）。
    for index in 0..state.submenus.len() {
        if Some(index) != active_submenu {
            let _ = motion::fold(ui, ("menu-sub", key, index as u64), false);
        }
    }
    // 二级浮层（子菜单）：锚定父行右侧；选择后关闭整个菜单。
    let sub_progress = active_submenu
        .map(|index| motion::fold(ui, ("menu-sub", key, index as u64), !closing))
        .unwrap_or(0.0);
    if let Some(prev) = prev_submenu
        && Some(prev) != active_submenu
    {
        // 子菜单收起：进度归零；再次展开从当前值接续。
        let _ = motion::fold(ui, ("menu-sub", key, prev as u64), false);
    }
    if let Some((anchor, entries)) = active_submenu.and_then(|index| {
        state
            .submenus
            .get_mut(index)
            .map(|(anchor, entries)| (*anchor, std::mem::take(entries)))
    }) {
        let sub_any_icon = entries.iter().any(
            |entry| matches!(entry, Entry::Item(item, _) if item.icon.is_some() || item.badge.is_some()),
        );
        let sub_w = (panel_width(ui, &entries, font, small, icon_slot, sub_any_icon)
            + 2.0 * PANEL_PAD)
            .max(MENU_MIN_WIDTH);
        let sub_inner_w = (sub_w - 2.0 * PANEL_PAD).max(0.0);
        let mut sub_state = PanelState {
            chosen: None,
            rows: Vec::new(),
            submenus: Vec::new(),
            hovered_submenu: None,
            hovered_item: false,
            active: None,
        };
        let sub_index = active_submenu.unwrap_or(0);
        let sub_widget = MenuPanelWidget {
            place: Place::Anchored {
                anchor,
                side: Side::Right,
                align: Align::Start,
            },
            inner_w: sub_inner_w,
            panel_w: sub_w,
            entries,
            any_icon: sub_any_icon,
            progress: sub_progress,
            slide: (motion::slot(sub_progress, 4.0), 0.0),
            interactive: !closing,
            lit_y: menus.open.as_ref().and_then(|open| open.sub_lit_y),
            lit_key: (key, sub_index + 1),
            state: &mut sub_state,
        };
        let sub_resp = ui.add(sub_widget).aria_role(Role::Menu).response();
        if !closing {
            let origin = sub_resp.rect().y;
            let sub_lit = sub_state
                .active
                .and_then(|index| sub_state.rows.get(index))
                .map(|row| row.rect().y - origin);
            if let Some(open) = menus.open.as_mut() {
                open.sub_lit_y = sub_lit;
            }
        }
        if !closing && let Some(value) = sub_state.chosen.take() {
            close_menu(ui, menus);
            return Some(value);
        }
    }

    // 键盘导航（焦点在菜单项行上时；方向键由行画布的 keys 接管）。
    if !closing {
        let mut moved = false;
        if let Some(pos) = focused_pos {
            let row = &state.rows[pos];
            let count = state.rows.len();
            let target = if ui.key_pressed_on(row, Key::Down) {
                Some((pos + 1) % count)
            } else if ui.key_pressed_on(row, Key::Up) {
                Some((pos + count - 1) % count)
            } else if ui.key_pressed_on(row, Key::Home) {
                Some(0)
            } else if ui.key_pressed_on(row, Key::End) {
                Some(count - 1)
            } else {
                None
            };
            if let Some(target) = target {
                if target != pos {
                    ui.focus(&state.rows[target]);
                }
                moved = true;
            }
        }
        if !moved && !state.rows.is_empty() && !has_submenu {
            if just_opened || focused_pos.is_none() {
                let target = state.rows.iter().position(|row| row.hovered()).unwrap_or(0);
                ui.focus(&state.rows[target]);
            } else if let Some(hovered) = state.rows.iter().find(|row| row.hovered())
                && !hovered.focused()
            {
                // 悬停跟随焦点：菜单只保留一行高亮。
                ui.focus(hovered);
            }
        }
    }
    None
}

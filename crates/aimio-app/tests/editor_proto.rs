//! Phase-9 W0 原型验证：cpui 公开 `canvas` / `scroll` / IME / 键盘输入 API 对源码编辑器的支撑能力
//! （设计稿 `docs/design/specs/phase-9/00-source-editor.md` §10 的 7 项验证点）。
//!
//! 这些测试不经过真实 `App`，用最小 `Proto` 应用锁定 cpui 行为假设；后续源码编辑器实现依赖它们。

use std::rc::Rc;

use cpui::{App, Color, Font, Key, Rect, Shortcut, Sizing, Ui};
use cpui_test::{Harness, Role, Setup};

const LINE_H: f32 = 20.0;
const PAD_X: f32 = 24.0;
const PAD_Y: f32 = 5.0;

struct Proto {
    lines: Rc<Vec<String>>,
    content_h: f32,
    scroll_resp: Option<cpui::Response>,
    take_tab: bool,
    jump: Option<f32>,
    markers: bool,
    caret_line: usize,
    other: bool,
    // 观察记录
    offset_seen: f32,
    first_drawn: usize,
    paint_size: (f32, f32),
    tab_pressed: usize,
    saw_shift: bool,
    last_focused: bool,
    keys_seen: Vec<&'static str>,
    text_received: String,
    preedit_seen: String,
    pasted_seen: bool,
    click_local: Option<(f32, f32)>,
    clicks: usize,
}

impl Proto {
    fn new(lines: Vec<String>) -> Self {
        let content_h = lines.len().max(1) as f32 * LINE_H + 2.0 * PAD_Y;
        Self {
            lines: Rc::new(lines),
            content_h,
            scroll_resp: None,
            take_tab: true,
            jump: None,
            markers: false,
            caret_line: 0,
            other: false,
            offset_seen: 0.0,
            first_drawn: 0,
            paint_size: (0.0, 0.0),
            tab_pressed: 0,
            saw_shift: false,
            last_focused: false,
            keys_seen: Vec::new(),
            text_received: String::new(),
            preedit_seen: String::new(),
            pasted_seen: false,
            click_local: None,
            clicks: 0,
        }
    }
}

impl App for Proto {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if let Some(target) = self.jump.take()
            && let Some(prev) = self.scroll_resp
        {
            ui.set_scroll_offset(&prev, target);
        }
        let prev = self.scroll_resp;
        let offset = prev.map(|r| ui.scroll_offset(&r)).unwrap_or(0.0);
        self.offset_seen = offset;
        let lines = self.lines.clone();
        let content_h = self.content_h;
        let view_h = ui.window_size().1;
        let markers = self.markers;
        let font = Font::mono(14.0);
        let caret_line = self.caret_line;
        ui.column().w_fill().h_fill().children(|ui| {
            if self.other {
                ui.button("Other");
            }
            let (_, scroll_resp) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
                let resp = ui
                    .canvas(Sizing::FILL, content_h)
                    .ime()
                    .aria_role(Role::MultilineTextInput)
                    .aria_label("Editor")
                    .paint(|p| {
                        let (w, h) = p.size();
                        self.paint_size = (w, h);
                        let first = ((offset - PAD_Y).max(0.0) / LINE_H).floor() as usize;
                        let count = (view_h / LINE_H).ceil() as usize + 2;
                        self.first_drawn = first;
                        let text_color = p.theme().foreground;
                        for i in first..(first + count).min(lines.len()) {
                            p.text(
                                font,
                                (PAD_X, PAD_Y + i as f32 * LINE_H),
                                &lines[i],
                                text_color,
                            );
                        }
                        if markers {
                            p.rect(Rect::new(0.0, 2.0, 12.0, 6.0), Color::hex(0x00ff00));
                            p.rect(Rect::new(0.0, 50_000.0, 12.0, 6.0), Color::hex(0xff0000));
                        }
                        let caret_y = PAD_Y + caret_line as f32 * LINE_H;
                        if let Some(ime) = p.ime() {
                            let x = PAD_X + p.measure(font, ime.preedit());
                            p.text(
                                font,
                                (x, caret_y),
                                ime.preedit(),
                                p.theme().muted_foreground,
                            );
                            p.ime_caret(Rect::new(x, caret_y, 2.0, LINE_H));
                        } else {
                            p.ime_caret(Rect::new(PAD_X, caret_y, 2.0, LINE_H));
                        }
                    });
                self.last_focused = resp.focused();
                if resp.focused() {
                    for (key, name) in [
                        (Key::Backspace, "backspace"),
                        (Key::Delete, "delete"),
                        (Key::Enter, "enter"),
                        (Key::Undo, "undo"),
                        (Key::Redo, "redo"),
                        (Key::Copy, "copy"),
                        (Key::Cut, "cut"),
                        (Key::SelectAll, "selectall"),
                        (Key::WordLeft, "wordleft"),
                        (Key::WordRight, "wordright"),
                        (Key::Home, "home"),
                        (Key::End, "end"),
                        (Key::Up, "up"),
                        (Key::Down, "down"),
                        (Key::Left, "left"),
                        (Key::Right, "right"),
                        (Key::PageUp, "pageup"),
                        (Key::PageDown, "pagedown"),
                        (Key::Escape, "escape"),
                    ] {
                        if ui.key_pressed_on(&resp, key) {
                            self.keys_seen.push(name);
                        }
                    }
                    if ui.key_pressed_on(&resp, Key::Tab) {
                        self.tab_pressed += 1;
                        if ui.input().shift {
                            self.saw_shift = true;
                        }
                        if self.take_tab {
                            ui.take_key(Key::Tab);
                        }
                    }
                    if ui.key_pressed_on(&resp, Key::Escape) {
                        ui.clear_focus();
                    }
                }
                if let Some(ime) = ui.ime_on(&resp) {
                    let typed = ime.text();
                    if !typed.is_empty() {
                        self.text_received.push_str(typed);
                    }
                    self.preedit_seen = ime.preedit().to_owned();
                    self.pasted_seen |= ime.pasted();
                }
                let pointer = ui.input().pointer;
                let rect = resp.rect();
                if resp.clicked() {
                    self.clicks += 1;
                    if let Some(pt) = pointer {
                        self.click_local = Some((pt.0 - rect.x, pt.1 - rect.y));
                    }
                }
                resp
            });
            self.scroll_resp = Some(scroll_resp);
        });
    }
}

fn color_present(harness: &Harness<Proto>, r: u8, g: u8, b: u8) -> bool {
    let snapshot = harness.snapshot();
    snapshot.pixels.iter().any(|&pixel| {
        let pixel = pixel & 0x00ff_ffff;
        let (pr, pg, pb) = ((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8);
        pr.abs_diff(r) <= 24 && pg.abs_diff(g) <= 24 && pb.abs_diff(b) <= 24
    })
}

#[test]
fn scroll_container_handles_very_tall_canvas() {
    let lines: Vec<String> = (0..100_000).map(|i| format!("line {i}")).collect();
    let mut proto = Proto::new(lines);
    proto.content_h = 100_000.0 * LINE_H + 2.0 * PAD_Y;
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    assert_eq!(harness.app.offset_seen, 0.0);
    assert_eq!(harness.app.first_drawn, 0);
    assert!(
        harness.app.paint_size.1 > 1_900_000.0,
        "canvas height = {}",
        harness.app.paint_size.1
    );

    harness.app.jump = Some(1_900_000.0);
    harness.frame();
    harness.settle();
    assert!(
        harness.app.offset_seen > 1_800_000.0,
        "offset_seen = {}",
        harness.app.offset_seen
    );
    assert!(
        harness.app.first_drawn > 90_000,
        "first_drawn = {}",
        harness.app.first_drawn
    );
    // 滚回顶部仍正常
    harness.app.jump = Some(0.0);
    harness.frame();
    harness.settle();
    assert!(
        harness.app.offset_seen < 1.0,
        "offset_seen = {}",
        harness.app.offset_seen
    );
    assert_eq!(harness.app.first_drawn, 0);
}

#[test]
fn canvas_is_clipped_by_scroll_area() {
    let lines: Vec<String> = (0..3_000).map(|i| format!("line {i}")).collect();
    let mut proto = Proto::new(lines);
    proto.content_h = 3_000.0 * LINE_H;
    proto.markers = true;
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    // 顶部绿标记在视口；远处红标记（内容 y=50000）不在
    assert!(
        color_present(&harness, 0x00, 0xff, 0x00),
        "top marker visible at offset 0"
    );
    assert!(
        !color_present(&harness, 0xff, 0x00, 0x00),
        "far marker must be clipped at offset 0"
    );
    // 滚到 49_900：红标记进入视口顶部，绿标记滚出被裁剪
    harness.app.jump = Some(49_900.0);
    harness.frame();
    harness.settle();
    assert!(
        harness.app.offset_seen > 49_000.0,
        "offset_seen = {}",
        harness.app.offset_seen
    );
    assert!(
        color_present(&harness, 0xff, 0x00, 0x00),
        "far marker visible after scroll"
    );
    assert!(
        !color_present(&harness, 0x00, 0xff, 0x00),
        "top marker must be clipped after scroll"
    );
}

#[test]
fn ime_composition_commit_and_caret() {
    let mut proto = Proto::new(vec!["hello world".to_owned(), "second line".to_owned()]);
    proto.markers = false;
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    harness.click(Role::MultilineTextInput, "Editor");
    harness.settle();
    assert!(harness.app.last_focused, "canvas takes focus on click");

    let composed = harness.compose("nihao");
    assert_eq!(harness.app.preedit_seen, "nihao");
    assert!(
        harness.app.text_received.is_empty(),
        "preedit is not committed"
    );
    let area = composed.ime_area.expect("ime candidate area");
    assert!(
        area.x >= PAD_X && (area.y - PAD_Y).abs() < 3.0,
        "ime area follows ime_caret: {area:?}"
    );

    harness.type_text("你好");
    assert_eq!(harness.app.text_received, "你好");
    assert!(
        harness.app.preedit_seen.is_empty(),
        "composition ends on commit"
    );
}

#[test]
fn tab_indent_keeps_focus_when_taken() {
    let mut proto = Proto::new(vec!["abc".to_owned()]);
    proto.take_tab = true;
    proto.other = true;
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    harness.click(Role::MultilineTextInput, "Editor");
    assert!(harness.app.last_focused, "click focuses the editor");

    harness.key(Key::Tab);
    assert_eq!(harness.app.tab_pressed, 1);
    assert!(!harness.app.saw_shift);
    assert!(
        harness.app.last_focused,
        "taken Tab keeps focus in the editor"
    );

    harness.shortcut(Shortcut::new(Key::Tab).shift());
    assert_eq!(harness.app.tab_pressed, 2);
    assert!(
        harness.app.saw_shift,
        "Shift+Tab arrives as Tab with shift held"
    );
    assert!(harness.app.last_focused, "taken Shift+Tab keeps focus");

    harness.key(Key::Escape);
    assert!(!harness.app.last_focused, "Escape clears focus");

    // 不 take_key 时 Tab 被 cpui 焦点导航移走（证明必须 take_key）。
    let mut proto = Proto::new(vec!["abc".to_owned()]);
    proto.take_tab = false;
    proto.other = true;
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    harness.click(Role::MultilineTextInput, "Editor");
    assert!(harness.app.last_focused);
    harness.key(Key::Tab);
    assert_eq!(harness.app.tab_pressed, 1);
    assert!(
        !harness.app.last_focused,
        "without take_key Tab moves focus away"
    );
}

#[test]
fn keys_map_to_editing_actions() {
    let proto = Proto::new(vec!["hello world".to_owned()]);
    let mut harness = Harness::with(Setup::new().size(1000, 700), proto);
    harness.settle();
    harness.click(Role::MultilineTextInput, "Editor");
    assert!(harness.app.last_focused);

    let expect = |harness: &mut Harness<Proto>, shortcut: Shortcut, name: &str| {
        harness.app.keys_seen.clear();
        harness.shortcut(shortcut);
        assert!(
            harness.app.keys_seen.contains(&name),
            "{shortcut:?} should arrive as {name}, got {:?}",
            harness.app.keys_seen
        );
    };
    expect(&mut harness, Shortcut::command('z'), "undo");
    expect(&mut harness, Shortcut::command('z').shift(), "redo");
    expect(&mut harness, Shortcut::command('y'), "redo");
    expect(&mut harness, Shortcut::command('a'), "selectall");
    expect(&mut harness, Shortcut::command('c'), "copy");
    expect(&mut harness, Shortcut::command('x'), "cut");
    expect(&mut harness, Shortcut::new(Key::Left).ctrl(), "wordleft");
    expect(&mut harness, Shortcut::new(Key::Right).ctrl(), "wordright");
    expect(&mut harness, Shortcut::new(Key::Backspace), "backspace");
    expect(&mut harness, Shortcut::new(Key::Delete), "delete");
    expect(&mut harness, Shortcut::new(Key::Enter), "enter");
    expect(&mut harness, Shortcut::new(Key::Home), "home");
    expect(&mut harness, Shortcut::new(Key::End), "end");
    expect(&mut harness, Shortcut::new(Key::PageUp), "pageup");
    expect(&mut harness, Shortcut::new(Key::PageDown), "pagedown");
    expect(&mut harness, Shortcut::new(Key::Left), "left");
    expect(&mut harness, Shortcut::new(Key::Right), "right");
    expect(&mut harness, Shortcut::new(Key::Up), "up");
    expect(&mut harness, Shortcut::new(Key::Down), "down");

    // 普通输入走 ime.text()
    harness.type_text("ab");
    assert_eq!(harness.app.text_received, "ab");
    // 粘贴：文本进 input.text，pasted() 为真
    harness.ctx.input.text.push_str("pasted");
    harness.ctx.input.push_shortcut(Shortcut::command('v'));
    harness.frame();
    assert!(harness.app.pasted_seen, "Ctrl+V marks pasted");
    assert!(harness.app.text_received.ends_with("pasted"));
}

#[test]
fn mouse_hit_maps_through_scroll() {
    for scale in [1.0_f32, 1.5_f32] {
        let lines: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
        let mut proto = Proto::new(lines);
        proto.content_h = 100.0 * LINE_H + 2.0 * PAD_Y;
        let mut harness = Harness::with(Setup::new().size(1000, 700).scale(scale), proto);
        harness.settle();
        let y = PAD_Y + 3.0 * LINE_H + 10.0;
        harness.click_at((100.0, y));
        harness.settle();
        let local = harness.app.click_local.expect("click recorded");
        assert!(
            (local.0 - 100.0).abs() < 0.75 && (local.1 - y).abs() < 0.75,
            "scale {scale}: local = {local:?}, expected (100, {y})"
        );
        assert_eq!(harness.app.clicks, 1);

        // 滚动 500 后点同一窗口坐标：内容局部坐标应加 500
        harness.app.jump = Some(500.0);
        harness.frame();
        harness.settle();
        assert!(
            (harness.app.offset_seen - 500.0).abs() < 1.0,
            "offset = {}",
            harness.app.offset_seen
        );
        harness.click_at((100.0, y));
        harness.settle();
        let local = harness
            .app
            .click_local
            .expect("click recorded after scroll");
        assert!(
            (local.1 - (y + 500.0)).abs() < 1.0,
            "scale {scale}: scrolled local = {local:?}, expected y {}",
            y + 500.0
        );
    }
}

//! 菜单项行绘制（P3 自研）：18px 图标盒、1.25 笔画、`nav_fill` 高亮、快捷键与勾选态。

use cpui::{Font, Key, Painter, Rect, Response, Ui, Widget};

use crate::ui::icons;
use crate::ui::menu_system::{CHECK_W, ICON_GAP, Item, ROW_HEIGHT, ROW_PAD_X};
use crate::ui::tokens::nav_fill;

const KEYS: &[Key] = &[
    Key::Up,
    Key::Down,
    Key::Home,
    Key::End,
    Key::Enter,
    Key::Space,
    Key::Escape,
];

pub(super) struct MenuRowWidget {
    pub(super) spec: Item,
    pub(super) width: f32,
    pub(super) any_icon: bool,
    pub(super) any_check: bool,
    pub(super) scale: f32,
}

impl Widget for MenuRowWidget {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let MenuRowWidget {
            spec,
            width,
            any_icon,
            any_check,
            scale,
        } = self;
        let Item {
            label,
            icon,
            shortcut,
            danger,
            disabled,
            icon_lit,
            checked,
        } = spec;
        let theme = ui.theme();
        let font = Font::ui(theme.font_size);
        let small = Font::ui(theme.font_size_sm);
        let metrics = ui.font_system().metrics(font);
        let small_metrics = ui.font_system().metrics(small);
        let (ascent, descent) = (metrics.ascent, metrics.descent);
        let (small_ascent, small_descent) = (small_metrics.ascent, small_metrics.descent);
        let shortcut_w = shortcut
            .as_deref()
            .map(|hint| ui.font_system().measure(small, hint))
            .unwrap_or(0.0);
        let icon_slot = crate::ui::tokens::nav_icon_slot(&theme);
        ui.canvas(width, ROW_HEIGHT)
            .rounded(theme.radius_sm)
            .focusable()
            .keys(KEYS)
            .paint(move |p: &mut Painter<'_>| {
                let (w, h) = p.size();
                let hovered = p.response().hovered();
                let focused = p.response().focused();
                let lit = !disabled && (hovered || focused);
                if lit {
                    p.rounded(
                        Rect::new(0.0, 1.0, w, h - 2.0),
                        theme.radius_sm,
                        nav_fill(&theme, 1.0),
                    );
                }
                let dim = if disabled {
                    theme.disabled_opacity
                } else {
                    1.0
                };
                let text_color = if danger {
                    theme.danger.alpha(dim)
                } else {
                    theme.foreground.alpha(dim)
                };
                let selected = icon_lit || checked == Some(true);
                let icon_color = if danger {
                    theme.danger.alpha(dim)
                } else if lit || selected {
                    theme.foreground.alpha(dim)
                } else {
                    theme.muted_foreground.alpha(dim)
                };
                let mut x = ROW_PAD_X;
                if any_icon {
                    if let Some(icon) = icon {
                        let y = (h - icon_slot) / 2.0;
                        icons::paint(
                            p,
                            icon,
                            Rect::new(x, y, icon_slot, icon_slot),
                            icon_color,
                            scale,
                        );
                    }
                    x += icon_slot + ICON_GAP;
                }
                let text_y = (h - (ascent + descent)) / 2.0;
                p.text(font, (x, text_y), label.as_str(), text_color);
                let mut right = w - ROW_PAD_X;
                if any_check {
                    let cx = right - CHECK_W;
                    if checked == Some(true) {
                        let accent = theme.accent.alpha(dim);
                        let cy = (h - 8.0) / 2.0;
                        p.line((cx + 1.0, cy + 4.0), (cx + 4.0, cy + 7.0), 1.5, accent);
                        p.line((cx + 4.0, cy + 7.0), (cx + 9.0, cy + 1.0), 1.5, accent);
                    }
                    right = cx - 6.0;
                }
                if let Some(hint) = shortcut.as_deref() {
                    let hint_x = (right - shortcut_w).max(x);
                    let hint_y = (h - (small_ascent + small_descent)) / 2.0;
                    p.text(
                        small,
                        (hint_x, hint_y),
                        hint,
                        theme.muted_foreground.alpha(dim),
                    );
                }
            })
    }
}

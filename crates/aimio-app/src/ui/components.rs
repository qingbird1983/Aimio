//! 基础组件(W2):被多页复用的容器与行控件。
//!
//! 尺寸口径对照原版源码(settings_widgets.rs / settings_pages.rs),不按截图估:
//! 页面标题 20 / 分组标题 15(前景 80%)、卡片圆角 16 + 1px 边框 + 页面底色、
//! 设置行 18/17 内边距、最小高 62、行间 1px 分隔线(左右内缩 18,不到卡片边)。
//! 颜色 / 字号 / 间距取 [`crate::ui::tokens`] 与 cpui 主题语义字段。

use crate::ui::tokens::{
    NAV_GAP, NAV_PAD_INNER, SETTINGS_CARD_RADIUS, SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X,
    SETTINGS_ROW_PAD_Y, SPACE_4, nav_fill, nav_icon_slot,
};
use cpui::{Color, FillRule, Painter, Path, Rect, Sizing, StrokeStyle, Ui};

/// 图标按钮的唯一入口:ghost、24×24、图标随 small 档;悬停高亮铺满整个盒子,
/// 图标由组件从浅灰加深到前景(界面图标标准见 `docs/design/ui/icon-system.md`)。
/// 悬停气泡 = 圆形(半径 12 = 盒宽一半),不再露出方角。
pub(crate) fn icon_button(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    if icon == cpui::IconName::More {
        return more_button(ui, 24., 13., tooltip);
    }
    // 按钮本身没有圆角参数:套一层 24 圆角 12 + overflow_hidden,把悬停底色裁成圆气泡。
    let (response, _) = ui
        .column()
        .w(24.)
        .h(24.)
        .rounded(12.)
        .overflow_hidden()
        .children_with_response(|ui| {
            ui.button("")
                .ghost()
                .small()
                .icon(icon)
                .icon_only()
                .tooltip(tooltip)
                .response()
        });
    response
}

/// 透明 1×1 位图:给自绘按钮占住 icon_only 的方形按钮盒。
///
/// 没有图标的 ghost 按钮宽度由空文本决定(< 盒宽),外层圆角裁剪会把悬停气泡右侧切平;
/// 有图标时 cpui 才用 `style.w(height)` 撑成正方形。
fn blank_icon() -> &'static cpui::Bitmap {
    static BLANK: std::sync::OnceLock<cpui::Bitmap> = std::sync::OnceLock::new();
    BLANK.get_or_init(|| {
        cpui::Bitmap::from_rgba(1, 1, vec![0u8; 4]).expect("1x1 transparent bitmap")
    })
}

/// 「更多」三点按钮:官方 More 在 15/13px 图标下点半径不足 1px,
/// 图标位用透明占位保住按钮盒,三点按按钮尺寸自绘(24 网格坐标)。
fn more_button(
    ui: &mut Ui<'_>,
    box_size: f32,
    icon_size: f32,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    let (response, _) = ui
        .column()
        .w(box_size)
        .h(box_size)
        .rounded(box_size / 2.)
        .overflow_hidden()
        .children_with_response(|ui| {
            let response = ui
                .button("")
                .ghost()
                .icon(blank_icon())
                .icon_only()
                .tooltip(tooltip)
                .response();
            let theme = ui.theme();
            let ink = if response.hovered() {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w(box_size)
                .h(box_size)
                .children(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .paint(move |p| {
                            let (w, h) = p.size();
                            let (cx, cy) = (w / 2., h / 2.);
                            // 官方点:24 网格 x = 5/12/19,半径 1.5。
                            let gap = icon_size * 7. / 24.;
                            let radius = (icon_size * 1.5 / 24.).max(1.1);
                            for dx in [-gap, 0., gap] {
                                p.rounded(
                                    Rect::new(
                                        cx + dx - radius,
                                        cy - radius,
                                        radius * 2.,
                                        radius * 2.,
                                    ),
                                    radius,
                                    ink,
                                );
                            }
                        });
                });
            response
        });
    response
}

/// 主工具条的图标按钮(文档/宫格/设置顶栏、侧栏头部):32×32,medium 档。
///
/// 行内/列表行尾仍用 [`icon_button`](24);两档之外不再自定尺寸。
/// 悬停气泡 = 圆形(半径 16 = 盒宽一半)。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    // cpui 按钮的图标外框 = 字号 + 2;字号 +3 得到 18 外框(可见约 14~15px),与导航行图标同观感。
    let font = ui.theme().font_size + 3.;
    let icon_box = font + 2.;
    if icon == cpui::IconName::More {
        return more_button(ui, 32., icon_box, tooltip);
    }
    let (response, _) = ui
        .column()
        .w(32.)
        .h(32.)
        .rounded(16.)
        .overflow_hidden()
        .children_with_response(|ui| {
            ui.button("")
                .ghost()
                .font_size(font)
                .icon(icon)
                .icon_only()
                .tooltip(tooltip)
                .response()
        });
    response
}

/// 带前置图标的设置下拉(如「启动时打开」):触发按钮高 32 与设置页其它控件同行,
/// 选项行 = 图标 + 文字,当前项行尾打勾;`key` 用于行悬停状态去重。
pub(crate) fn icon_select<T: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    width: f32,
    current: T,
    key: &'static str,
    options: &[(T, &str, cpui::IconName)],
) -> Option<T> {
    let theme = ui.theme();
    let (border, size) = (theme.border, theme.font_size);
    let hover = crate::ui::tokens::row_fills(&theme).0;
    let selected = options.iter().find(|(value, _, _)| *value == current);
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
            let muted = ui.theme().muted_foreground;
            if let Some((_, label, icon)) = selected {
                ui.icon(*icon)
                    .size(crate::ui::tokens::ICON_MD)
                    .text_color(muted);
                ui.text(*label).text_size(size).truncate();
            }
            ui.spacer();
            ui.icon(cpui::IconName::ChevronDown)
                .size(crate::ui::tokens::ICON_SM)
                .text_color(muted);
        })
        .1;
    let mut chosen = None;
    ui.dropdown_menu(&trigger)
        .align(cpui::Align::Start)
        .children(|ui| {
            // The menu panel adds 4px on each side; hold the rows to the trigger's width.
            ui.column().w(width - 8.).children(|ui| {
                for (index, (value, label, icon)) in options.iter().enumerate() {
                    let row_key = ("icon-select", key, index);
                    let lit = ui.local_mut(row_key, || false, |state| *state);
                    let is_current = *value == current;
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
                            let ink = if lit || is_current {
                                ui.theme().foreground
                            } else {
                                ui.theme().muted_foreground
                            };
                            ui.icon(*icon)
                                .size(crate::ui::tokens::ICON_MD)
                                .text_color(ink);
                            ui.text(*label).text_size(size).truncate();
                            ui.spacer();
                            if is_current {
                                let ink = ui.theme().foreground;
                                ui.icon(cpui::IconName::Check)
                                    .size(crate::ui::tokens::ICON_SM)
                                    .text_color(ink);
                            }
                        })
                        .1;
                    ui.local_mut(row_key, || false, |state| *state = response.hovered());
                    if response.clicked() {
                        chosen = Some(*value);
                        ui.close_popover();
                    }
                }
            });
        });
    chosen
}

/// 侧栏开关专用按钮:圆角框 + 竖线 + 方向三角(自绘,固定中心)。
///
/// 展开时三角朝左(点击收起),收起时朝右(点击展开)。普通图标按钮的两种字形
/// 不对称,切换时会有约 1px 位移;这里按同一个中心绘制避开(P-011 的图标中心问题)。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl std::fmt::Display,
) -> cpui::Response {
    let (response, _) = ui
        .column()
        .w(32.)
        .h(32.)
        .rounded(16.)
        .overflow_hidden()
        .children_with_response(|ui| {
            let response = ui
                .button("")
                .ghost()
                .icon(blank_icon())
                .icon_only()
                .tooltip(tooltip)
                .response();
            let theme = ui.theme();
            let color = if response.hovered() {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w(32.)
                .h(32.)
                .children(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .paint(move |p| paint_sidebar_toggle(p, collapsed, color));
                });
            response
        });
    response
}

/// 侧栏开关图标:圆角矩形框 + 框内左侧竖线 + 方向三角。
///
/// 坐标按 cpui 图标的 24 网格(框 18 宽、描边 2),缩到 15px 档;与邻排图标同尺寸,
/// 不按按钮盒画满,否则看起来比其它图标大一级。两种状态共用框与竖线,只换三角方向。
fn paint_sidebar_toggle(p: &mut Painter<'_>, collapsed: bool, color: Color) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2., h / 2.);
    // 与同排 toolbar_button 图标外框(字号 + 5 = 18)同档,墨迹约 13.5px。
    let u = (p.theme().font_size + 5.) / 24.;
    let at = |x: f32, y: f32| (cx + (x - 12.) * u, cy + (y - 12.) * u);
    let half = 9. * u;
    let radius = 2. * u;
    let (l, t, r, b) = (cx - half, cy - half, cx + half, cy + half);
    let mut outline = Path::new();
    outline
        .move_to(l + radius, t)
        .line_to(r - radius, t)
        .quad_to(r, t, r, t + radius)
        .line_to(r, b - radius)
        .quad_to(r, b, r - radius, b)
        .line_to(l + radius, b)
        .quad_to(l, b, l, b - radius)
        .line_to(l, t + radius)
        .quad_to(l, t, l + radius, t)
        .close();
    p.stroke_path(&outline, StrokeStyle::new(1.25), color);
    // 框内左侧竖线(侧栏边界,x=9/24);两种状态都不动。
    let (sx, sy0) = at(9., 3.);
    let (_, sy1) = at(9., 21.);
    p.line((sx, sy0), (sx, sy1), 1.25, color);
    // 三角:展开朝左(尖 12.5 / 底 16.5),收起朝右(尖 17.5 / 底 13.5);
    // 官方字形在 15px 下只有 1.9×3.8px,方向看不清,这里按 4×8 网格放大一点。
    let (tip_x, base_x) = if collapsed {
        (17.5, 13.5)
    } else {
        (12.5, 16.5)
    };
    let (tx, ty) = at(tip_x, 12.);
    let (bx, by0) = at(base_x, 8.);
    let (_, by1) = at(base_x, 16.);
    let mut arrow = Path::new();
    arrow
        .move_to(bx, by0)
        .line_to(tx, ty)
        .line_to(bx, by1)
        .close();
    p.fill_path(&arrow, FillRule::NonZero, color);
}

/// 弹出面板的对齐:按触发器在窗口的横向位置选——靠左向右伸(Start)、靠右向左伸(End)、
/// 居中(Center)。右侧按钮的宽面板若也左对齐,会被窗口右缘钳住甚至裁掉。
pub(crate) fn menu_align(ui: &Ui<'_>, trigger: &cpui::Response) -> cpui::Align {
    let rect = trigger.rect();
    let width = ui.window_size().0;
    let center = rect.x + rect.w / 2.;
    if center < width / 3. {
        cpui::Align::Start
    } else if center > width * 2. / 3. {
        cpui::Align::End
    } else {
        cpui::Align::Center
    }
}

/// 侧栏底部动作行(设置入口 / 设置页返回):几何、明暗与悬停高亮对齐设置页左导航行。
///
/// 调用方负责外层左右 [`NAV_PAD_X`](crate::ui::tokens::NAV_PAD_X);本行自带上下各 1 留白。
pub(crate) fn nav_action_row(
    ui: &mut Ui<'_>,
    key: &'static str,
    icon: cpui::IconName,
    label: &str,
) -> cpui::Response {
    let theme = ui.theme();
    let hovered = ui.local_mut(key, || false, |state| *state);
    let row = ui
        .row()
        .w_fill()
        .h(theme.row_height - 2.)
        .my(1.)
        .items_center()
        .gap(NAV_GAP)
        .px(NAV_PAD_INNER)
        .rounded(theme.radius_sm);
    let row = if hovered {
        row.bg(nav_fill(&theme, 0.5))
    } else {
        row
    };
    let response = row
        .children_with_response(|ui| {
            // 图标默认浅、悬停到前景；文字保持正文色(与设置页左导航一致)。
            let icon_color = if hovered {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            ui.icon(icon)
                .size(nav_icon_slot(&theme))
                .text_color(icon_color);
            ui.text(label);
        })
        .1;
    ui.local_mut(key, || false, |state| *state = response.hovered());
    response
}

/// 设置页左侧导航项：自研行（canvas + Painter，替代 cpui `ui.sidebar_item`）。
///
/// 复用侧栏导航标准（`NAV_GAP` / `nav_icon_slot` / `nav_fill`）：高亮行 28 高、上下各 1 留白；
/// 键盘 Enter/Space 激活，读屏为 `Link`（当前项由调用方传 `selected`）。返回是否被激活。
pub(crate) fn settings_nav_row(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    label: &str,
    selected: bool,
) -> bool {
    let theme = ui.theme();
    let font = cpui::Font::ui(theme.font_size);
    let metrics = ui.font_system().metrics(font);
    let icon_slot = nav_icon_slot(&theme);
    let (radius, row_h) = (theme.radius_sm, theme.row_height - 2.);
    let ink = theme.foreground;
    let response = ui
        .column()
        .w_fill()
        .my(1.)
        .children_with_response(|ui| {
            ui.canvas(Sizing::FILL, row_h)
                .rounded(radius)
                .focusable()
                .keys(&[cpui::Key::Enter, cpui::Key::Space])
                .aria_role(cpui::accesskit::Role::Link)
                .aria_label(label)
                .paint(move |p| {
                    let (w, h) = p.size();
                    let hovered = p.response().hovered();
                    let lit = if selected {
                        1.0
                    } else if hovered {
                        0.5
                    } else {
                        0.0
                    };
                    if lit > 0.0 {
                        p.rounded(Rect::new(0.0, 0.0, w, h), radius, nav_fill(&theme, lit));
                    }
                    let icon_color = if selected || hovered {
                        ink
                    } else {
                        theme.muted_foreground
                    };
                    p.icon(
                        icon,
                        Rect::new(NAV_PAD_INNER, (h - icon_slot) / 2., icon_slot, icon_slot),
                        icon_color,
                    );
                    let x = NAV_PAD_INNER + icon_slot + NAV_GAP;
                    let y = (h - (metrics.ascent + metrics.descent)) / 2.;
                    p.text(font, (x, y), label, ink);
                })
        })
        .0;
    response.clicked()
        || (response.focused()
            && (ui.key_pressed_on(&response, cpui::Key::Enter)
                || ui.key_pressed_on(&response, cpui::Key::Space)))
}

/// 分组标题:卡片上方的标题(原版 15px,前景 80%,不是小号灰字)。
pub(crate) fn group_label(ui: &mut Ui<'_>, label: impl std::fmt::Display) {
    let color = ui.theme().foreground;
    ui.text(label).text_size(13.).text_color(color);
}

/// 分组卡片:页面底色 + 1px 边框 + 16 圆角;内容是一串 [`setting_row`] 与 [`row_divider`]。
pub(crate) fn card(ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
    let background = ui.theme().background;
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .bg(background)
        .border(1, border)
        .rounded(SETTINGS_CARD_RADIUS)
        .children(children);
}

/// 行内分隔线:左右缩 18,两头不到卡片边缘(原版 settings_pages::divider)。
pub(crate) fn row_divider(ui: &mut Ui<'_>) {
    let border = ui.theme().border;
    ui.column().w_fill().px(SETTINGS_ROW_PAD_X).children(|ui| {
        ui.column().w_fill().h(1.).bg(border).children(|_| {});
    });
}

/// 设置行:左「标签 + 说明」、右控件;最小高 62、内边距 18/17(原版 setting_row)。
///
/// `description` 为空时只画标签。行间分隔由调用方用 [`row_divider`] 插。
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    label: impl std::fmt::Display,
    description: impl std::fmt::Display,
    control: impl FnOnce(&mut Ui<'_>),
) {
    let size = ui.theme().font_size;
    let small = ui.theme().font_size_sm;
    let description = description.to_string();
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.column().w_fill().gap(3.).children(|ui| {
                ui.text(label).text_size(size);
                if !description.is_empty() {
                    ui.text(&description).muted().text_size(small).truncate();
                }
            });
            control(ui);
        });
}

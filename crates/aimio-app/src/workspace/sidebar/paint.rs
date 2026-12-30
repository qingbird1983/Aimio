//! 侧栏自研行的绘制层：行内几何（缩进/图标槽/发丝竖线）、共享绘制原语与逐行绘制。
//! 行模型与点击分派在 `tree.rs`（交互层），这里只做「Row → 描述 → 画」。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cpui::{Color, Font, IconName, Key, Painter, Rect, Response, Ui, accesskit::Role};

use crate::ui::tokens::{
    ICON_SM, NAV_GAP, NAV_PAD_INNER, NAV_PAD_X, badge_ink, nav_fill, nav_icon_slot,
};
use crate::workspace::Kind;
use crate::workspace::section::{self, SectionId};

use crate::workspace::sidebar::model::{Row, RowKind};

pub(crate) const ROW_DEPTH_INDENT: f32 = 16.;
/// 首列内容左缘 = 高亮左缘 14 + 内边距 8(与设置页左导航同列)。
pub(crate) const NAV_ICON_LEFT: f32 = NAV_PAD_X + NAV_PAD_INNER;
pub(crate) const NAV_RIGHT_INSET: f32 = NAV_PAD_X + NAV_PAD_INNER;
/// 详情首行右侧工具区宽：刷新 + 折叠所有目录 + 三点菜单（24 盒 ×3 + 间距 2 ×2，Q-234）。
pub(crate) const DETAIL_TOOLBAR_WIDTH: f32 = 3. * 24. + 2. * 2.;
const DETAIL_TOOLBAR_GAP: f32 = 2.; // 密集行按钮间距（icon-system §3）

/// 单行尾部省略截断：按实测宽度二分字符数，避免半个字溢出。
pub(crate) fn truncate_text(p: &Painter<'_>, font: Font, text: &str, max_width: f32) -> String {
    if text.is_empty() || max_width <= 0. {
        return String::new();
    }
    if p.measure(font, text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let ellipsis = "…";
    if p.measure(font, ellipsis) > max_width {
        return String::new();
    }
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if p.measure(font, &candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push('…');
    out
}

/// 折叠箭头：收起朝右（turn=0），展开转过 90° 朝下（turn=1）。
pub(crate) fn paint_chevron(p: &mut Painter<'_>, center: (f32, f32), turn: f32, color: Color) {
    let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
    let at = |x: f32, y: f32| (center.0 + x * cos - y * sin, center.1 + x * sin + y * cos);
    let scaled = |x: f32, y: f32| at(x * 0.85, y * 0.85);
    let top = scaled(-1.7, -3.2);
    let tip = scaled(1.7, 0.0);
    let bottom = scaled(-1.7, 3.2);
    p.line(top, tip, 1.25, color);
    p.line(tip, bottom, 1.25, color);
}

/// 缩进档位：顶部「资料库」分组（depth 0）与二级目录/资料库（depth 1）不缩进，
/// 三级（depth 2）起每级 +16。
fn level_shift(depth: usize) -> usize {
    depth.saturating_sub(1)
}

fn slot_left(depth: usize) -> f32 {
    NAV_ICON_LEFT + level_shift(depth) as f32 * ROW_DEPTH_INDENT
}

/// 展开目录的发丝竖线：淡蓝主色低透明度，叠在悬停/选中高亮上仍连续可辨；比图标槽中线左偏 1px。
fn guide_x(depth: usize, icon_slot: f32) -> f32 {
    slot_left(depth) + icon_slot / 2. - 1.
}

fn guide_color(theme: &cpui::Theme, alpha: f32) -> Color {
    let base = if theme.is_dark() { 0.34 } else { 0.24 };
    theme.accent.alpha(base * alpha.clamp(0., 1.))
}

pub(crate) struct PaintContext<'a> {
    pub(crate) shown: &'a HashMap<PathBuf, f32>,
    pub(crate) selected_path: &'a Option<PathBuf>,
    /// 当前在资料库分组上下文(根视图或内容层):树行选中高亮仅此时绘制。
    pub(crate) library_context: bool,
    pub(crate) library_roots_selected: bool,
    pub(crate) library_current: bool,
    pub(crate) library_turn: f32,
    /// 工作区标识色表（与 `app.workspaces` 同序；按 `same_path` 匹配）。
    pub(crate) workspace_colors: &'a [(PathBuf, Color)],
    /// 目录扫描在途（Q-234）：详情首行刷新按钮持续旋转直到扫描结束。
    pub(crate) scanning: bool,
}

/// 行首图标槽的自定义徽标（Q-233）：工作区小圆点 / 首字母圆角彩色标。
pub(crate) enum RowBadge {
    Dot(Color),
    Initial { text: String, color: Color },
}

pub(crate) struct PaintRow {
    pub(crate) label: String,
    pub(crate) truncated: bool,
    pub(crate) icon: Option<IconName>,
    /// 非空时优先于 `icon` 绘制于图标槽（Q-233）。
    pub(crate) badge: Option<RowBadge>,
    /// 行尾指示图标（如工作区详情首行的下拉箭头）。
    pub(crate) trailing: Option<IconName>,
    pub(crate) depth: usize,
    /// 一级资料库 / 目录：常态显示 icon，悬停换成旋转 turn 的三角。
    pub(crate) merge_turn: Option<f32>,
    /// 祖先展开的二级及更深目录：(depth, 展开进度)，画左侧发丝竖线。
    pub(crate) guides: Vec<(usize, f32)>,
    pub(crate) selected: bool,
    pub(crate) current_section: bool,
    pub(crate) plus: bool,
    pub(crate) empty: bool,
    /// 工作区详情首行：胶囊底色按名字宽、右侧带工具区（Q-234）。
    pub(crate) pill: bool,
    /// 扫描在途：刷新按钮循环旋转（Q-234）。
    pub(crate) scanning: bool,
}

pub(crate) fn turn_of(shown: &HashMap<PathBuf, f32>, path: &Path, expanded: bool) -> f32 {
    shown
        .get(path)
        .copied()
        .unwrap_or(if expanded { 1. } else { 0. })
        .clamp(0., 1.)
}

fn workspace_color(ctx: &PaintContext<'_>, root: &Path) -> Color {
    ctx.workspace_colors
        .iter()
        .find(|(workspace, _)| crate::workspace::same_path(workspace, root))
        .map(|(_, color)| *color)
        .unwrap_or_else(|| crate::ui::tokens::workspace_color(""))
}

pub(crate) fn paint_row(row: &Row, ctx: &PaintContext<'_>) -> PaintRow {
    match &row.kind {
        RowKind::SectionLibrary => PaintRow {
            label: section::title(SectionId::Library).to_owned(),
            truncated: false,
            icon: Some(IconName::ShoppingBag),
            badge: None,
            trailing: None,
            depth: 0,
            merge_turn: Some(ctx.library_turn),
            guides: row.guides.clone(),
            selected: ctx.library_roots_selected,
            current_section: ctx.library_current,
            plus: true,
            empty: false,
            pill: false,
            scanning: false,
        },
        RowKind::LibraryEmpty => PaintRow {
            label: t!("sidebar-library-empty").to_owned(),
            truncated: false,
            icon: None,
            badge: None,
            trailing: None,
            depth: row.depth,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
            pill: false,
            scanning: false,
        },
        RowKind::LibraryFormatEmpty => PaintRow {
            label: t!("sidebar-library-formats-empty").to_owned(),
            truncated: false,
            icon: None,
            badge: None,
            trailing: None,
            depth: row.depth,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
            pill: false,
            scanning: false,
        },
        RowKind::Workspace { root, label } => PaintRow {
            label: label.clone(),
            truncated: false,
            icon: None,
            badge: Some(RowBadge::Dot(workspace_color(ctx, root))),
            trailing: None,
            depth: row.depth,
            // 资料库列表里的工作区只是入口（点击进详情页），无文件树/无折叠三角。
            merge_turn: None,
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(root),
            current_section: false,
            plus: false,
            empty: false,
            pill: false,
            scanning: false,
        },
        RowKind::WorkspaceDetailRoot {
            root,
            label,
            truncated,
        } => PaintRow {
            label: label.clone(),
            truncated: *truncated,
            icon: None,
            badge: Some(RowBadge::Initial {
                text: aimio_workspace::workspace_color::workspace_initial(label),
                color: workspace_color(ctx, root),
            }),
            trailing: Some(IconName::ChevronDown),
            depth: row.depth,
            // 工作区名首行不可折叠：悬停也不换三角。
            merge_turn: None,
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(root),
            current_section: false,
            plus: false,
            empty: false,
            pill: true,
            scanning: ctx.scanning,
        },
        RowKind::Entry {
            path,
            name,
            kind,
            expanded,
        } => PaintRow {
            label: name.clone(),
            truncated: false,
            icon: Some(if *kind == Kind::Directory {
                if *expanded {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                }
            } else {
                crate::ui::icons::file_icon(name)
            }),
            badge: None,
            trailing: None,
            depth: row.depth,
            merge_turn: (*kind == Kind::Directory).then(|| turn_of(ctx.shown, path, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(path),
            current_section: false,
            plus: false,
            empty: false,
            pill: false,
            scanning: false,
        },
    }
}

/// 一行渲染结果：透明命中 canvas 的响应（点击/悬停/右键/键盘焦点）与行尾 `+` 是否被点击。
pub(crate) struct RowView {
    pub(crate) response: Response,
    pub(crate) plus_clicked: bool,
    /// 工作区详情首行胶囊宽度（切换面板锚定用，Q-234）。
    pub(crate) pill_width: Option<f32>,
    /// 详情首行工具区：刷新 / 折叠所有目录点击，以及三点菜单触发响应（Q-234）。
    pub(crate) refresh_clicked: bool,
    pub(crate) collapse_all_clicked: bool,
    pub(crate) more_response: Option<Response>,
}

/// 选中高亮块在本行坐标系中的位置（Q-204-J）：`top` 可负（块从上一行滑入本行）。
#[derive(Clone, Copy)]
pub(crate) struct RowSelection {
    pub(crate) top: f32,
    pub(crate) height: f32,
}

/// 按官方自定义组件写法组合一行：透明命中 canvas 承载 TreeItem 角色/名称/焦点/键盘；
/// 行内容用官方原子件（row/icon/text.truncate/icon_button）组合；折叠箭头用局部 canvas；
/// 缩进竖线用 1px 色条。行高由外层裁剪容器控制（折叠动画），内容按完整行高布局从顶部露出。
pub(crate) fn render_row(
    ui: &mut Ui<'_>,
    row: &PaintRow,
    full_height: f32,
    row_h: f32,
    plus_hint: &str,
    selection: Option<RowSelection>,
) -> RowView {
    let theme = ui.theme();
    let icon_slot = nav_icon_slot(&theme);
    // 详情首行彩标 24（高亮−4）、左缘=高亮+5：中心与下方目录行图标槽中心（高亮+17）竖向对齐；其余行槽 18、缩进 8。
    let badge_size = (theme.row_height - 2.).max(icon_slot) - 4.;
    let initial = matches!(row.badge, Some(RowBadge::Initial { .. }));
    let slot_w = if initial { badge_size } else { icon_slot };
    let row_pad = if initial { 5. } else { NAV_PAD_INNER };
    let row_h = row_h.clamp(0., full_height);
    let width = ui.available_width();
    let label = row.label.clone();
    let shift = level_shift(row.depth) as f32 * ROW_DEPTH_INDENT;
    // Q-234 详情首行胶囊：底色宽 = 固定件 + 实测工作区名宽，右侧留出工具区。
    let (pill_width, label_width) = if row.pill {
        let text_w = ui
            .font_system()
            .measure(Font::ui(theme.font_size), &row.label);
        let truncated_w = if row.truncated {
            NAV_GAP
                + ui.font_system()
                    .measure(Font::ui(theme.font_size_sm), t!("workspace-scan-truncated"))
        } else {
            0.
        };
        let trailing_w = if row.trailing.is_some() {
            NAV_GAP + ICON_SM
        } else {
            0.
        };
        let chrome = row_pad + shift + slot_w + NAV_GAP + truncated_w + trailing_w + NAV_PAD_INNER;
        let max_w = (width - 2. * NAV_PAD_X - NAV_PAD_INNER - DETAIL_TOOLBAR_WIDTH).max(0.);
        // measure 与实际渲染有 ~4px 字距差:胶囊比测量宽多留 6px 余量、文本直接填
        // 胶囊剩余空间——拉宽侧栏时压线的名字不再被误截(Q-236 三轮:宽则完整,窄才截断)。
        const PILL_TEXT_SLACK: f32 = 6.;
        let pill = (chrome + text_w + PILL_TEXT_SLACK).min(max_w);
        let text = (pill - chrome).max(0.);
        (Some(pill), Some(text))
    } else {
        (None, None)
    };
    // 工具区右对齐到目录行高亮的右缘（侧栏宽 − NAV_PAD_X）：三点按钮高亮右边与目录行右对齐（Q-234）。
    let toolbar_left = pill_width.map(|_| width - NAV_PAD_X - DETAIL_TOOLBAR_WIDTH);
    let mut refresh_clicked = false;
    let mut collapse_all = false;
    let mut more_response: Option<Response> = None;
    let (plus_clicked, response) = ui
        .column()
        .w_fill()
        .h(row_h)
        .overflow_hidden()
        .children(|ui| {
            // 命中层：透明 canvas 暴露 TreeItem 角色/名称，支持 Tab 焦点与 Enter/Space 激活。
            let response = ui
                .column()
                .absolute()
                .left(0.)
                .top(0.)
                .w(width)
                .h(row_h)
                .children(|ui| {
                    ui.canvas(width, row_h)
                        .focusable()
                        .keys(&[Key::Enter, Key::Space])
                        .rounded(theme.radius_sm)
                        .aria_role(Role::TreeItem)
                        .aria_label(label.clone())
                        .paint(|_| {})
                });
            let hovered = response.hovered();
            let icon_color = if row.selected || hovered || row.current_section {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            let mut plus = false;
            // 选中块由树在内容坐标系里 glide、每个可见行只画与本行相交的一段：
            // 段画在文字之前、被行容器裁剪，不拦截指针；整块落在本行内才带圆角。
            if let Some(sel) = selection {
                let bottom = (sel.top + sel.height).min(row_h);
                let top = sel.top.max(0.);
                if bottom > top {
                    let seg_w = pill_width.unwrap_or((width - 2. * NAV_PAD_X).max(0.));
                    let seg_h = bottom - top;
                    let fill = nav_fill(&theme, 1.);
                    let radius = theme.radius_sm;
                    let whole = sel.top >= 0. && sel.top + sel.height <= row_h;
                    ui.column()
                        .absolute()
                        .left(NAV_PAD_X)
                        .top(top)
                        .children(|ui| {
                            ui.canvas(seg_w, seg_h)
                                .pointer_events_none()
                                .paint(move |p| {
                                    let rect = Rect::new(0., 0., seg_w, seg_h);
                                    if whole {
                                        p.rounded(rect, radius, fill);
                                    } else {
                                        p.rect(rect, fill);
                                    }
                                });
                        });
                }
            }
            // 悬停盒：内高 28、圆角 radius_sm；普通行左右各 14 铺满，首行胶囊按名字宽（Q-234）。
            let mut highlight = ui
                .column()
                .h((full_height - 2.).max(0.))
                .my(1.)
                .rounded(theme.radius_sm);
            highlight = match pill_width {
                Some(w) => highlight.w(w).ml(NAV_PAD_X),
                None => highlight.w_fill().mx(NAV_PAD_X),
            };
            if hovered && !row.selected {
                highlight = highlight.bg(nav_fill(&theme, 0.5));
            } else if selection.is_none() && row.selected {
                // 分组头（主页/资料库）的当前分组底色照旧即时绘制；共享块只负责文件树行。
                highlight = highlight.bg(nav_fill(&theme, 1.));
            }
            highlight.children(|ui| {
                if row.empty {
                    ui.row()
                        .w_fill()
                        .h_fill()
                        .items_center()
                        .pl(NAV_PAD_INNER + shift + icon_slot + NAV_GAP)
                        .pr(NAV_PAD_INNER)
                        .children(|ui| {
                            ui.text(&row.label)
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .line_height(theme.font_size_sm + 3.)
                                .w_fill()
                                .truncate();
                        });
                } else {
                    ui.row()
                        .w_fill()
                        .h_fill()
                        .items_center()
                        .pl(row_pad + shift)
                        .pr(NAV_PAD_INNER)
                        .children(|ui| {
                            // 图标槽：悬停换旋转三角（局部 canvas），否则官方图标；首行槽宽=彩标（Q-236）。
                            ui.column()
                                .w(slot_w)
                                .h_fill()
                                .justify_center()
                                .items_center()
                                .children(|ui| {
                                    if hovered && let Some(turn) = row.merge_turn {
                                        ui.canvas(icon_slot, icon_slot)
                                            .pointer_events_none()
                                            .paint(move |p| {
                                                paint_chevron(
                                                    p,
                                                    (icon_slot / 2., icon_slot / 2.),
                                                    turn,
                                                    icon_color,
                                                );
                                            });
                                    } else if let Some(badge) = &row.badge {
                                        match badge {
                                            RowBadge::Dot(color) => {
                                                let color = *color;
                                                let dot = 8.;
                                                let inset = (icon_slot - dot) / 2.;
                                                ui.canvas(icon_slot, icon_slot)
                                                    .pointer_events_none()
                                                    .paint(move |p| {
                                                        p.rounded(
                                                            Rect::new(inset, inset, dot, dot),
                                                            dot / 2.,
                                                            color,
                                                        );
                                                    });
                                            }
                                            RowBadge::Initial { text, color } => {
                                                let color = *color;
                                                ui.column()
                                                    .w(badge_size)
                                                    .h(badge_size)
                                                    .rounded(4.)
                                                    .bg(color)
                                                    .items_center()
                                                    .justify_center()
                                                    .children(|ui| {
                                                        ui.text(text.as_str())
                                                            .text_size(11.)
                                                            .line_height(11.)
                                                            .text_color(badge_ink());
                                                    });
                                            }
                                        }
                                    } else if let Some(icon) = row.icon {
                                        crate::ui::icons::icon(ui, icon, icon_slot, icon_color);
                                    }
                                });
                            ui.column().w(NAV_GAP).children(|_| {});
                            let label_text = ui
                                .text(&row.label)
                                .text_color(theme.foreground)
                                .line_height(theme.font_size + 3.)
                                .truncate();
                            match label_width {
                                Some(w) => {
                                    let _ = label_text.w(w);
                                }
                                None => {
                                    let _ = label_text.w_fill();
                                }
                            }
                            if row.truncated {
                                ui.text(t!("workspace-scan-truncated"))
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .line_height(theme.font_size_sm + 3.);
                            }
                            if let Some(trailing) = row.trailing {
                                if pill_width.is_some() {
                                    ui.column().w(NAV_GAP).children(|_| {});
                                }
                                crate::ui::icons::icon(ui, trailing, ICON_SM, icon_color);
                            }
                            if row.plus
                                && crate::ui::components::icon_button(ui, IconName::Plus, plus_hint)
                                    .clicked()
                            {
                                plus = true;
                            }
                        });
                }
            });
            // 展开目录的发丝竖线（画在高亮之后）：祖先连续画满行高；父行只从行底接 1px。
            for &(depth, alpha) in &row.guides {
                let x = guide_x(depth, icon_slot);
                ui.column()
                    .absolute()
                    .left(x)
                    .top(0.)
                    .bottom(0.)
                    .w(1.)
                    .bg(guide_color(&theme, alpha))
                    .children(|_| {});
            }
            if row.depth >= 1
                && let Some(turn) = row.merge_turn
                && turn > 0.001
            {
                let x = guide_x(row.depth, icon_slot);
                let top = (full_height - 1.).max(0.);
                ui.column()
                    .absolute()
                    .left(x)
                    .top(top)
                    .w(1.)
                    .h((full_height - top).max(0.))
                    .bg(guide_color(&theme, turn))
                    .children(|_| {});
            }
            // 详情首行右侧工具区（Q-234）：刷新（点击转一圈）+ 折叠所有目录 + 三点菜单。
            if let Some(left) = toolbar_left {
                ui.row()
                    .absolute()
                    .left(left)
                    .top(0.)
                    .h(row_h)
                    .items_center()
                    .gap(DETAIL_TOOLBAR_GAP)
                    .children(|ui| {
                        let spin = crate::ui::motion::spin(ui, row.scanning);
                        if crate::ui::buttons::refresh_button(ui, t!("workspace-refresh"), spin)
                            .clicked()
                        {
                            refresh_clicked = true;
                        }
                        if crate::ui::components::icon_button(
                            ui,
                            IconName::CollapseAll,
                            t!("workspace-collapse-all"),
                        )
                        .clicked()
                        {
                            collapse_all = true;
                        }
                        let more =
                            crate::ui::components::icon_button(ui, IconName::More, t!("menu-more"));
                        more_response = Some(*more);
                    });
            }
            (plus, response)
        });
    RowView {
        response,
        plus_clicked,
        pill_width,
        refresh_clicked,
        collapse_all_clicked: collapse_all,
        more_response,
    }
}

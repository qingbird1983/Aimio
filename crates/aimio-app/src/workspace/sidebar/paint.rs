//! 侧栏行：行模型 → 行描述 → 官方基础控件组合行（图标/文字/折叠箭头/按钮/引导线）。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cpui::{Color, Font, IconName, Painter, Response, Ui, accesskit::Role};

use crate::ui::tokens::{NAV_GAP, NAV_PAD_INNER, NAV_PAD_X, nav_icon_slot};
use crate::workspace::Kind;
use crate::workspace::section::{self, SectionId};
use crate::workspace::sidebar::model::{Row, RowKind};

pub(crate) const ROW_DEPTH_INDENT: f32 = 16.;
pub(crate) const NAV_RIGHT_INSET: f32 = NAV_PAD_X + NAV_PAD_INNER;
/// 折叠箭头槽宽(官方 tree 同款:叶子也留槽使图标对齐)。
const ARROW: f32 = 14.;

/// 单行尾部省略截断（仍被 home / quick_open 的手绘画布复用）。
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

/// 缩进档位：顶部「资料库」分组（depth 0）与二级目录/资料库（depth 1）不缩进，
/// 三级（depth 2）起每级 +16。
fn level_shift(depth: usize) -> usize {
    depth.saturating_sub(1)
}

/// 引导线相对高亮盒左缘的 x：与图标槽中线对齐、左偏 1px。
fn guide_rel(depth: usize, icon_slot: f32) -> f32 {
    NAV_PAD_INNER + level_shift(depth) as f32 * ROW_DEPTH_INDENT + ARROW + icon_slot / 2. - 1.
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
    pub(crate) home_selected: bool,
    pub(crate) library_roots_selected: bool,
    pub(crate) library_current: bool,
    pub(crate) library_turn: f32,
}

pub(crate) struct PaintRow {
    pub(crate) label: String,
    pub(crate) truncated: bool,
    pub(crate) icon: Option<IconName>,
    pub(crate) depth: usize,
    /// 可展开行（资料库/工作区/目录）：展开进度 turn（0 收起、1 展开）。
    pub(crate) merge_turn: Option<f32>,
    /// 祖先展开的二级及更深目录：(depth, 展开进度)，画左侧发丝竖线。
    pub(crate) guides: Vec<(usize, f32)>,
    pub(crate) selected: bool,
    pub(crate) current_section: bool,
    pub(crate) plus: bool,
    pub(crate) empty: bool,
}

pub(crate) fn turn_of(shown: &HashMap<PathBuf, f32>, path: &Path, expanded: bool) -> f32 {
    shown
        .get(path)
        .copied()
        .unwrap_or(if expanded { 1. } else { 0. })
        .clamp(0., 1.)
}

pub(crate) fn paint_row(row: &Row, ctx: &PaintContext<'_>) -> PaintRow {
    match &row.kind {
        RowKind::SectionHome => PaintRow {
            label: section::title(SectionId::Home).to_owned(),
            truncated: false,
            icon: Some(section::icon(SectionId::Home)),
            depth: 0,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: ctx.home_selected,
            current_section: ctx.home_selected,
            plus: false,
            empty: false,
        },
        RowKind::SectionLibrary => PaintRow {
            label: section::title(SectionId::Library).to_owned(),
            truncated: false,
            icon: Some(IconName::ShoppingBag),
            depth: 0,
            merge_turn: Some(ctx.library_turn),
            guides: row.guides.clone(),
            selected: ctx.library_roots_selected,
            current_section: ctx.library_current,
            plus: true,
            empty: false,
        },
        RowKind::LibraryEmpty => PaintRow {
            label: t!("sidebar-library-empty").to_owned(),
            truncated: false,
            icon: None,
            depth: row.depth,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
        },
        RowKind::LibraryFormatEmpty => PaintRow {
            label: t!("sidebar-library-formats-empty").to_owned(),
            truncated: false,
            icon: None,
            depth: row.depth,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
        },
        RowKind::Workspace {
            root,
            label,
            expanded,
            truncated,
        } => PaintRow {
            label: label.clone(),
            truncated: *truncated,
            icon: Some(if *expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            }),
            depth: row.depth,
            merge_turn: Some(turn_of(ctx.shown, root, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(root),
            current_section: false,
            plus: false,
            empty: false,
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
                IconName::FileText
            }),
            depth: row.depth,
            merge_turn: (*kind == Kind::Directory).then(|| turn_of(ctx.shown, path, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(path),
            current_section: false,
            plus: false,
            empty: false,
        },
    }
}

/// 一行渲染结果：外层满宽行的响应（TreeItem 角色/名称）与行尾 `+` 是否被点击。
pub(crate) struct RowView {
    pub(crate) response: Response,
    pub(crate) plus_clicked: bool,
}

/// 用官方基础控件组合一行：外层裁剪/响应，内层高亮盒（官方 hover 过渡）+ 图标/文字/
/// 箭头/`+` 按钮，展开引导线用绝对定位的 1px 色条。
pub(crate) fn render_row(
    ui: &mut Ui<'_>,
    row: &PaintRow,
    full_height: f32,
    row_h: f32,
    plus_hint: &str,
) -> RowView {
    let theme = ui.theme();
    let icon_slot = nav_icon_slot(&theme);
    let row_h = row_h.clamp(0., full_height);
    let label = row.label.clone();
    let width = ui.available_width();
    let (plus_clicked, response) = ui
        .column()
        .w_fill()
        .h(row_h)
        .overflow_hidden()
        .children(|ui| {
            let mut plus = false;
            // 无障碍节点：透明满行 canvas 暴露 TreeItem 角色与名称（不接收指针）。
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w(width)
                .h(row_h)
                .children(|ui| {
                    ui.canvas(width, row_h)
                        .pointer_events_none()
                        .aria_role(Role::TreeItem)
                        .aria_label(label)
                        .paint(|_| {});
                });
            let fill = if row.selected {
                theme.muted
            } else {
                theme.muted.alpha(0.)
            };
            let mut highlight = ui
                .column()
                .w_fill()
                .h((full_height - 2.).max(0.))
                .my(1.)
                .mx(NAV_PAD_X)
                .rounded(theme.radius_sm)
                .bg(fill);
            if !row.selected {
                highlight = highlight.hover(|s| s.bg(theme.muted.alpha(0.5)));
            }
            let (plus, response) = highlight.children_with_response(|ui| {
                let icon_color = if row.selected || row.current_section {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                let shift = level_shift(row.depth) as f32 * ROW_DEPTH_INDENT;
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
                                .w_fill()
                                .truncate();
                        });
                } else {
                    ui.row()
                        .w_fill()
                        .h_fill()
                        .items_center()
                        .pl(NAV_PAD_INNER + shift)
                        .pr(NAV_PAD_INNER)
                        .children(|ui| {
                            if let Some(turn) = row.merge_turn {
                                let arrow = if turn > 0.5 {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                };
                                ui.column().w(ARROW).h_fill().items_center().children(|ui| {
                                    crate::ui::icons::icon(ui, arrow, ARROW, icon_color);
                                });
                            } else {
                                ui.column().w(ARROW).children(|_| {});
                            }
                            ui.column()
                                .w(icon_slot)
                                .h_fill()
                                .items_center()
                                .children(|ui| {
                                    if let Some(icon) = row.icon {
                                        crate::ui::icons::icon(ui, icon, icon_slot, icon_color);
                                    }
                                });
                            ui.column().w(NAV_GAP).children(|_| {});
                            ui.text(&row.label)
                                .text_color(theme.foreground)
                                .w_fill()
                                .truncate();
                            if row.truncated {
                                ui.text(t!("workspace-scan-truncated"))
                                    .text_sm()
                                    .text_color(theme.muted_foreground);
                            }
                            if row.plus
                                && crate::ui::buttons::icon_button(ui, IconName::Plus, plus_hint)
                                    .clicked()
                            {
                                plus = true;
                            }
                        });
                }
                // 展开目录的发丝竖线：祖先连续画满行高；父行只从行底接 1px 到子行。
                for &(depth, alpha) in &row.guides {
                    let x = guide_rel(depth, icon_slot);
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
                    let x = guide_rel(row.depth, icon_slot);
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
                plus
            });
            (plus, response)
        });
    RowView {
        response,
        plus_clicked,
    }
}

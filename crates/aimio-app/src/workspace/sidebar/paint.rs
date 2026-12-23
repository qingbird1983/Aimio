//! 侧栏自研行的绘制层：行内几何（缩进/图标槽/发丝竖线）、共享绘制原语与逐行绘制。
//! 行模型与点击分派在 `tree.rs`（交互层），这里只做「Row → 描述 → 画」。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cpui::{Color, Font, IconName, Painter, Rect};

use crate::ui::tokens::{NAV_GAP, NAV_PAD_INNER, NAV_PAD_X, nav_fill, nav_icon_slot};
use crate::workspace::Kind;
use crate::workspace::section::{self, SectionId};
use crate::workspace::sidebar::model::{Row, RowKind};

pub(crate) const ROW_DEPTH_INDENT: f32 = 16.;
/// 首列内容左缘 = 高亮左缘 14 + 内边距 8(与设置页左导航同列)。
pub(crate) const NAV_ICON_LEFT: f32 = NAV_PAD_X + NAV_PAD_INNER;
pub(crate) const NAV_RIGHT_INSET: f32 = NAV_PAD_X + NAV_PAD_INNER;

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
    /// 顶级分组（资料库）固定的左侧箭头。
    pub(crate) leading_chevron: Option<f32>,
    /// 一级资料库 / 目录：常态显示 icon，悬停换成旋转 turn 的三角。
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
            leading_chevron: None,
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
            leading_chevron: None,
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
            leading_chevron: None,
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
            leading_chevron: None,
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
            leading_chevron: None,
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
            leading_chevron: None,
            merge_turn: (*kind == Kind::Directory).then(|| turn_of(ctx.shown, path, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.library_context && ctx.selected_path.as_ref() == Some(path),
            current_section: false,
            plus: false,
            empty: false,
        },
    }
}

pub(crate) fn draw_row(p: &mut Painter<'_>, row: PaintRow, full_height: f32, scale: f32) {
    // 行高由外层裁剪容器控制（展开/折叠动画）；内容按完整行高布局，从顶部露出。
    let w = p.size().0;
    let h = full_height;
    let theme = *p.theme();
    let hovered = p.response().hovered();
    // 高亮与设置页左导航同口径:左右各 14、内高 28(上下各 1)、圆角 radius_sm,
    // 悬停 = 前景 0.036,选中 = 前景 0.072(亮暗一致)。
    if row.selected || hovered {
        let lit = if row.selected { 1. } else { 0.5 };
        p.rounded(
            Rect::new(
                NAV_PAD_X,
                1.,
                (w - NAV_PAD_X * 2.).max(0.),
                (h - 2.).max(0.),
            ),
            theme.radius_sm,
            nav_fill(&theme, lit),
        );
    }
    let icon_slot = nav_icon_slot(&theme);
    // 展开目录左侧的发丝竖线画在高亮之后（悬停/选中底不会盖断它）：祖先连续画满行高；
    // 父行自己不顶到图标下方，只从高亮盒下边接到行底，子行线从行顶接上。
    for &(depth, alpha) in &row.guides {
        let x = guide_x(depth, icon_slot);
        p.rect(Rect::new(x, 0., 1., h), guide_color(&theme, alpha));
    }
    if row.depth >= 1
        && let Some(turn) = row.merge_turn
        && turn > 0.001
    {
        let x = guide_x(row.depth, icon_slot);
        let top = (h - 1.).max(0.);
        p.rect(
            Rect::new(x, top, 1., (h - top).max(0.)),
            guide_color(&theme, turn),
        );
    }
    if row.empty {
        let font = Font::ui(theme.font_size_sm);
        let icon_left = slot_left(row.depth);
        let x = icon_left + icon_slot + NAV_GAP;
        let text = truncate_text(p, font, &row.label, (w - x - NAV_RIGHT_INSET).max(0.));
        p.text(
            font,
            (x, (h - theme.font_size_sm - 3.) / 2.),
            text,
            theme.muted_foreground,
        );
        return;
    }
    let icon_left = slot_left(row.depth);
    let icon_color = if row.selected || hovered || row.current_section {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    if let Some(turn) = row.leading_chevron {
        paint_chevron(p, (icon_left - 6., h / 2.), turn, icon_color);
    }
    if let Some(turn) = row.merge_turn {
        if hovered {
            paint_chevron(p, (icon_left + icon_slot / 2., h / 2.), turn, icon_color);
        } else if let Some(icon) = row.icon {
            crate::ui::icons::paint(
                p,
                icon,
                Rect::new(icon_left, (h - icon_slot) / 2., icon_slot, icon_slot),
                icon_color,
                scale,
            );
        }
    } else if let Some(icon) = row.icon {
        crate::ui::icons::paint(
            p,
            icon,
            Rect::new(icon_left, (h - icon_slot) / 2., icon_slot, icon_slot),
            icon_color,
            scale,
        );
    }
    let label_font = Font::ui(theme.font_size);
    let label_x = icon_left + icon_slot + NAV_GAP;
    let reserve_right = if row.plus {
        NAV_RIGHT_INSET + 24. + NAV_GAP
    } else {
        NAV_RIGHT_INSET
    };
    let max_width = (w - reserve_right - label_x).max(0.);
    let suffix = if row.truncated {
        t!("workspace-scan-truncated")
    } else {
        ""
    };
    let label_y = (h - theme.font_size - 3.) / 2.;
    if suffix.is_empty() {
        let text = truncate_text(p, label_font, &row.label, max_width);
        p.text(label_font, (label_x, label_y), text, theme.foreground);
    } else {
        let suffix_font = Font::ui(theme.font_size_sm);
        let suffix_w = p.measure(suffix_font, suffix);
        let label_max = (max_width - suffix_w - 2.).max(0.);
        let text = truncate_text(p, label_font, &row.label, label_max);
        let drawn_w = p.measure(label_font, &text);
        p.text(label_font, (label_x, label_y), &text, theme.foreground);
        p.text(
            suffix_font,
            (label_x + drawn_w + 2., (h - theme.font_size_sm - 3.) / 2.),
            suffix,
            theme.muted_foreground,
        );
    }
}

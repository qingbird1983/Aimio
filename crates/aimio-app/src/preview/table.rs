//! 表格环节（W5）：自研表格布局——单元格富文本、内容量权重列宽、GFM 对齐、宽表横向滚动。
//!
//! 参考 Trove 的方向：≤ `max_auto_columns`(5) 列按正文列宽铺满，列宽按内容量权重分配
//! （每列取最长单元格字符数，权重 `1 + 5*len/最长`：最长列约 6 份、短列约 1 份）；超过 5 列
//! 后每列保持最小可读宽（9em）并进入横向滚动容器，不压缩不裁切。行间与列间都有 1px 分隔线。

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use aimio_i18n::t;
use aimio_md::{Align as MdAlign, Document, Node, NodeKind};
use cpui::{Align as TextAlign, Font, IconName, Rect, Ui};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::FootnoteIndex;
use crate::preview::inline_text;
use crate::preview::math::{self, MathCache};
use crate::preview::md_inline::{plain_text, render_cell_runs};
use crate::preview::md_view::{LinkClick, click_link};
use crate::preview::typography::TableSpec;

/// 表格复制成功态保持时间（与代码卡 pill 一致）。
const TABLE_COPY_FEEDBACK: Duration = Duration::from_millis(1500);
/// 行数超过该值时按阅读视口只声明可见行；小表仍全量渲染。
const TABLE_VIRTUAL_MIN_ROWS: usize = 120;
/// 虚拟化表格上下预渲染余量（逻辑像素）。
const TABLE_OVERSCAN: f32 = 240.0;

/// 阅读滚动容器的可视区（屏幕坐标 top/height 与内容偏移），由 `panes` 每帧写入。
#[derive(Clone, Copy, Default)]
pub(crate) struct TableViewport {
    pub(crate) top: f32,
    pub(crate) height: f32,
    pub(crate) offset: f32,
}

/// 表格复制反馈与命中矩形（按表格内容哈希记；挂在 `CodeSession` 上，不改配置）。
#[derive(Default)]
pub(crate) struct TableSession {
    entries: HashMap<u64, TableEntry>,
    viewport: Option<TableViewport>,
}

impl TableSession {
    /// 预览视图每帧写入当前阅读视口；译文视图调用 `clear_viewport` 关闭虚拟化。
    pub(crate) fn set_viewport(&mut self, viewport: TableViewport) {
        self.viewport = Some(viewport);
    }

    pub(crate) fn clear_viewport(&mut self) {
        self.viewport = None;
    }
}

#[derive(Default)]
struct TableEntry {
    last_rect: Option<Rect>,
    copied_until: Option<Duration>,
    /// 表格顶在阅读滚动内容坐标中的位置（稳定，不随滚动漂移）。
    content_top: Option<f32>,
    /// 产生上一条 `last_rect` 那一帧的视口。
    rect_viewport: Option<TableViewport>,
    /// 派生量（列宽 / TSV / 行高表）对应的内容+宽度+字号键。
    derived_key: Option<u64>,
    derived: Option<Rc<TableDerived>>,
}

/// 每帧只读的表格派生量：全表扫描/测量一次，内容、可用宽度、字号不变就复用。
struct TableDerived {
    widths: Vec<f32>,
    scroll: bool,
    total: f32,
    tsv: String,
    /// 虚拟化行高前缀和（仅 >120 行的表计算；`spans.len() == row_count + 1`）。
    spans: Vec<f32>,
    total_h: f32,
}

#[allow(clippy::too_many_arguments)]
fn build_derived(
    rows: &[&Node],
    columns: usize,
    available: f32,
    spec: &TableSpec,
    system: &cpui::FontSystem,
) -> TableDerived {
    let mut max_chars = vec![0usize; columns];
    for row in rows {
        for (column, cell) in row.children().iter().enumerate().take(columns) {
            let chars = plain_text(cell).chars().count();
            max_chars[column] = max_chars[column].max(chars);
        }
    }
    let (widths, scroll) = layout_widths(
        &max_chars,
        available,
        spec.max_auto_columns,
        spec.min_col_width,
        spec.border,
    );
    let total = total_width(&widths, spec.border);
    let tsv = table_tsv(rows);
    let row_count = rows.len();
    let mut spans = Vec::new();
    let mut total_h = 0.0f32;
    if row_count > TABLE_VIRTUAL_MIN_ROWS {
        spans.reserve(row_count + 1);
        spans.push(0.0);
        for (row_index, row) in rows.iter().enumerate() {
            let mut height = spec.min_row_height;
            for (column, cell) in row.children().iter().enumerate().take(columns) {
                let inner = (widths[column] - spec.pad_x * 2.0).max(1.0);
                let text = plain_text(cell);
                let width = system.measure(Font::ui(spec.size), &text);
                let lines = (width / inner).ceil().max(1.0);
                height = height.max(lines * spec.line_height + spec.pad_y * 2.0);
            }
            let span = height
                + if row_index + 1 < row_count {
                    spec.border
                } else {
                    0.0
                };
            spans.push(spans[row_index] + span);
        }
        total_h = spans[row_count];
    }
    TableDerived {
        widths,
        scroll,
        total,
        tsv,
        spans,
        total_h,
    }
}

/// 表格内容 → TSV（表头 + 数据行；单元格去标记、制表/换行折成空格）。
pub(crate) fn table_tsv(rows: &[&Node]) -> String {
    rows.iter()
        .map(|row| {
            row.children()
                .iter()
                .map(|cell| {
                    plain_text(cell)
                        .replace(['\t', '\n', '\r'], " ")
                        .trim()
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 每列内容量权重：每列取最长单元格字符数；最长列占 6 份、短列约 1 份。
pub(crate) fn column_weights(max_chars: &[usize]) -> Vec<f32> {
    let longest = max_chars.iter().copied().max().unwrap_or(0);
    max_chars
        .iter()
        .map(|&chars| {
            if longest == 0 {
                1.0
            } else {
                1.0 + 5.0 * chars as f32 / longest as f32
            }
        })
        .collect()
}

/// 列宽：≤ `max_auto_columns` 列按内容权重铺满可用宽（扣除列竖线）；更多列每列最小
/// `min_col_width` 并进入横向滚动。返回（每列宽，是否需要横向滚动）。
pub(crate) fn layout_widths(
    max_chars: &[usize],
    available: f32,
    max_auto_columns: usize,
    min_col_width: f32,
    border: f32,
) -> (Vec<f32>, bool) {
    let columns = max_chars.len();
    if columns == 0 {
        return (Vec::new(), false);
    }
    if columns <= max_auto_columns {
        let weights = column_weights(max_chars);
        let sum: f32 = weights.iter().sum();
        let dividers = border * columns.saturating_sub(1) as f32;
        let inner = (available - dividers).max(1.0);
        let widths = weights
            .into_iter()
            .map(|weight| inner * weight / sum.max(0.001))
            .collect();
        (widths, false)
    } else {
        (vec![min_col_width; columns], true)
    }
}

/// 表格总宽 = 列宽之和 + 列竖线宽。
pub(crate) fn total_width(widths: &[f32], border: f32) -> f32 {
    let dividers = border * widths.len().saturating_sub(1) as f32;
    widths.iter().sum::<f32>() + dividers
}

fn text_align(align: MdAlign) -> TextAlign {
    match align {
        MdAlign::Center => TextAlign::Center,
        MdAlign::Right => TextAlign::End,
        MdAlign::None | MdAlign::Left => TextAlign::Start,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_row(
    ui: &mut Ui<'_>,
    doc: &Document,
    row: &Node,
    row_index: usize,
    row_count: usize,
    columns: usize,
    widths: &[f32],
    aligns: &[MdAlign],
    colors: &ReadingStyle,
    footnotes: &FootnoteIndex,
    links: &mut Option<LinkClick>,
    math: &mut MathCache,
    html_cache: &mut crate::preview::html::HtmlCache,
    spec: &TableSpec,
    total: f32,
) {
    let header = row_index == 0;
    let row_style = ui.row().w(total).min_h(spec.min_row_height).items_stretch();
    let row_style = if header {
        row_style.bg(colors.table_header).rounded_t(spec.radius)
    } else {
        row_style
    };
    row_style.children(|ui| {
        for column in 0..columns {
            if column > 0 {
                ui.column()
                    .w(spec.border)
                    .bg(colors.table_line)
                    .children(|_| {});
            }
            let cell = row.children().get(column);
            let inner_width = (widths[column] - spec.pad_x * 2.0).max(1.0);
            ui.column()
                .w(widths[column])
                .px(spec.pad_x)
                .py(spec.pad_y)
                .justify_center()
                .children(|ui| {
                    let Some(cell) = cell else {
                        return;
                    };
                    if math::has_inline_math(cell) {
                        // 含行内公式的单元格：自绘混排，行高由实测内容撑开。
                        let cell_style = math::inline::TextStyle {
                            size: spec.size,
                            line_height: spec.line_height,
                            weight: header.then_some(colors.typo.table_header_weight),
                        };
                        ui.row().w(inner_width).overflow_hidden().children(|ui| {
                            let _ = math::inline::render_cell(
                                ui,
                                doc,
                                cell,
                                colors,
                                cell_style,
                                text_align(aligns[column]),
                                inner_width,
                                footnotes,
                                math,
                            );
                        });
                    } else {
                        // 显式给单元格内宽：`w_fill()` 走 `ui.available_width()`，新声明容器首 pass
                        // 会回退窗口宽，长表格高度逐 pass 收敛并在窗口化回填里来回跳（跳页/弹闪）。
                        let element = inline_text::rich_text(ui, |t| {
                            render_cell_runs(t, doc, cell, colors, header, footnotes, html_cache);
                        })
                        .w(inner_width)
                        .line_height(spec.line_height)
                        .text_size(spec.size)
                        .text_align(text_align(aligns[column]));
                        if !colors.still
                            && let Some(url) = element.selectable().clicked_key()
                        {
                            click_link(&url, links);
                        }
                    }
                });
        }
    });
    if row_index + 1 < row_count {
        ui.column()
            .w(total)
            .h(spec.border)
            .bg(colors.table_line)
            .children(|_| {});
    }
}

/// 渲染一张 GFM 表格（第一行为表头）；超长表按阅读视口只声明可见行。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    ui: &mut Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    footnotes: &FootnoteIndex,
    session: &mut TableSession,
    math: &mut MathCache,
    html_cache: &mut crate::preview::html::HtmlCache,
    max_rows: Option<usize>,
) {
    let spec = &colors.typo.table;
    let mut rows: Vec<&Node> = node.children().iter().collect();
    // 缩略行数预算（审计 16·8）：正文恒 None。截断在派生量计算之前——布局、
    // 缓存与声明的行数全部跟随。
    if let Some(max) = max_rows {
        rows.truncate(max.max(1));
    }
    if rows.is_empty() {
        return;
    }
    let columns = rows
        .iter()
        .map(|row| row.children().len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return;
    }
    let row_count = rows.len();
    let aligns: Vec<MdAlign> = match node.kind() {
        NodeKind::Table { align } => (0..columns)
            .map(|index| align.get(index).copied().unwrap_or(MdAlign::None))
            .collect(),
        _ => vec![MdAlign::None; columns],
    };

    let available = if colors.content_width > 0.0 {
        colors.content_width
    } else {
        ui.available_width()
    }
    .max(1.0);
    let system = ui.font_system().clone();
    let mut key_hasher = DefaultHasher::new();
    doc.slice(node).hash(&mut key_hasher);
    let key = key_hasher.finish();
    let mut derived_hasher = DefaultHasher::new();
    key.hash(&mut derived_hasher);
    available.to_bits().hash(&mut derived_hasher);
    for bits in [
        spec.size,
        spec.line_height,
        spec.min_row_height,
        spec.pad_x,
        spec.pad_y,
        spec.border,
        spec.min_col_width,
    ] {
        bits.to_bits().hash(&mut derived_hasher);
    }
    spec.max_auto_columns.hash(&mut derived_hasher);
    let derived_key = derived_hasher.finish();
    let now = ui.elapsed();
    let (mut copied_until, last_rect, content_top, prev_rect_viewport, cached_derived) = session
        .entries
        .get(&key)
        .map_or((None, None, None, None, None), |entry| {
            let cached = (entry.derived_key == Some(derived_key))
                .then(|| entry.derived.clone())
                .flatten();
            (
                entry.copied_until,
                entry.last_rect,
                entry.content_top,
                entry.rect_viewport,
                cached,
            )
        });
    let derived = match cached_derived {
        Some(derived) => derived,
        None => Rc::new(build_derived(&rows, columns, available, spec, &system)),
    };
    let widths = &derived.widths;
    let scroll = derived.scroll;
    let total = derived.total;
    let tsv = &derived.tsv;
    if copied_until.is_some_and(|until| now >= until) {
        copied_until = None;
    }
    let copied = copied_until.is_some();
    if let Some(until) = copied_until {
        ui.request_repaint_after(until.saturating_sub(now));
    }
    let hovered = !colors.still
        && last_rect.is_some_and(|rect| ui.pointer().is_some_and(|(x, y)| rect.contains(x, y)));
    let show_copy = hovered || copied;
    let code_spec = &colors.typo.code;

    // 超长表虚拟化：按各行估高累加总高；只声明视口内行，其余用占位高度。
    let viewport = session.viewport;
    let virtual_mode = viewport.is_some() && row_count > TABLE_VIRTUAL_MIN_ROWS;
    let spans: &[f32] = &derived.spans;
    let total_h = derived.total_h;
    let mut visible: Option<(usize, usize)> = None;
    if virtual_mode {
        let vp = viewport.expect("virtual mode has viewport");
        visible = content_top.map(|top| {
            let from = vp.offset - top - TABLE_OVERSCAN;
            let to = vp.offset - top + vp.height + TABLE_OVERSCAN;
            let mut start = row_count;
            let mut end = 1usize;
            for index in 1..row_count {
                if spans[index + 1] > from && spans[index] < to {
                    start = start.min(index);
                    end = end.max(index + 1);
                }
            }
            (start, end)
        });
        if visible.is_none() {
            ui.request_repaint();
        }
    }

    let mut measured: Option<Rect> = None;
    let mut content = |ui: &mut Ui<'_>| {
        let (_, response) = ui
            .column()
            .w(total)
            .rounded(spec.radius)
            .children_with_response(|ui| {
                let mut row = |ui: &mut Ui<'_>, row_index: usize| {
                    render_row(
                        ui,
                        doc,
                        rows[row_index],
                        row_index,
                        row_count,
                        columns,
                        widths,
                        &aligns,
                        colors,
                        footnotes,
                        links,
                        math,
                        html_cache,
                        spec,
                        total,
                    );
                };
                if let Some((start, end)) = visible {
                    row(ui, 0);
                    if start >= row_count || start >= end {
                        // 没有数据行进入视口：只放一段整表占位，不能前后两段叠加。
                        let height = total_h - spans[1];
                        if height > 0.5 {
                            ui.column().w(total).h(height).children(|_| {});
                        }
                    } else {
                        if start > 1 {
                            let height = spans[start] - spans[1];
                            if height > 0.5 {
                                ui.column().w(total).h(height).children(|_| {});
                            }
                        }
                        for row_index in start..end {
                            row(ui, row_index);
                        }
                        if end < row_count {
                            let height = total_h - spans[end];
                            if height > 0.5 {
                                ui.column().w(total).h(height).children(|_| {});
                            }
                        }
                    }
                } else {
                    for row_index in 0..row_count {
                        row(ui, row_index);
                    }
                }
                // 外框边线覆盖在表头底色之上（父边框先画会被表头背景盖住）。
                ui.column()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .right(0.)
                    .bottom(0.)
                    .rounded(spec.radius)
                    .border(spec.border, colors.table_line)
                    .children(|_| {});
                if show_copy {
                    ui.row().absolute().right(8.).top(6.).children(|ui| {
                        let (icon, text) = if copied {
                            (IconName::Check, t!("preview-table-copied"))
                        } else {
                            (IconName::Copy, t!("preview-table-copy"))
                        };
                        if crate::preview::code::pill_button(
                            ui, icon, text, false, copied, code_spec, colors,
                        ) {
                            ui.copy_text(tsv.clone());
                            copied_until = Some(now + TABLE_COPY_FEEDBACK);
                        }
                    });
                }
            });
        measured = Some(response.rect());
    };
    if scroll {
        ui.scroll().flex_row().w_fill().children(&mut content);
    } else {
        ui.column().w_fill().children(&mut content);
    }
    let new_content_top = measured
        .filter(|rect| rect.w > 1.0 && rect.h > 1.0)
        .zip(prev_rect_viewport)
        .map(|(rect, vp)| rect.y - vp.top + vp.offset)
        .or(content_top);
    session.entries.insert(
        key,
        TableEntry {
            last_rect: measured,
            copied_until,
            content_top: new_content_top,
            rect_viewport: viewport,
            derived_key: Some(derived_key),
            derived: Some(derived),
        },
    );
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;

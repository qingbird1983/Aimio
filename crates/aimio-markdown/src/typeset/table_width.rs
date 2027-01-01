//! 统一表格列宽计算（GFM/HTML 共用；Phase-12 M3 自 `typeset/blocks_table.rs` 拆出）。

use crate::semantic::InlineNode;
use crate::semantic::image::{ImageNode, ImageSizing};
use crate::semantic::source::LayoutTable;

fn node_chars(node: &InlineNode, out: &mut usize, count_images: bool) {
    match node {
        InlineNode::Text { text, .. } | InlineNode::InlineCode { text } => {
            *out += text.chars().count();
        }
        InlineNode::Break { .. } => *out += 1,
        InlineNode::Image(image) => {
            if count_images {
                *out += image.alt.chars().count();
            }
        }
        InlineNode::WikiLink {
            target,
            alias,
            anchor,
        } => {
            *out += crate::semantic::wiki_link_label(target, alias.as_deref(), anchor.as_deref())
                .chars()
                .count();
        }
        InlineNode::Link { children, .. }
        | InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => {
            for child in children {
                node_chars(child, out, count_images);
            }
        }
        InlineNode::Math { .. }
        | InlineNode::FootnoteRef { .. }
        | InlineNode::InlineUnknown { .. } => {}
    }
}

fn cell_chars(cell: &crate::semantic::source::LayoutCell, count_images: bool) -> usize {
    let mut count = 0usize;
    for inline in &cell.inlines {
        node_chars(&inline.node, &mut count, count_images);
    }
    count
}

/// 表格列宽：≤ `max_auto_columns` 列按内容权重铺满可用宽（图片固定 px 与单元格 `width`
/// 作为列宽下限）；更多列最小可读宽并横向滚动。
pub(super) fn column_widths(
    table: &LayoutTable,
    columns: usize,
    available: f32,
    style: &crate::typeset::style::RenderStyle,
) -> (Vec<f32>, bool) {
    let spec = &style.typo.table;
    let z = if style.still { style.typo.z() } else { 1.0 };
    let mut max_chars = vec![0usize; columns];
    let mut mins = vec![0.0f32; columns];
    let mut pcts: Vec<Option<f32>> = vec![None; columns];
    for row in &table.rows {
        for (column, cell) in row.cells.iter().enumerate().take(columns) {
            max_chars[column] = max_chars[column].max(cell_chars(cell, !table.from_html));
            match cell.width {
                Some(ImageSizing::Px(px)) => mins[column] = mins[column].max(px * z),
                Some(ImageSizing::Percent(p)) => {
                    pcts[column] = Some(p.max(pcts[column].unwrap_or(0.0)));
                }
                _ => {}
            }
            let mut images = Vec::new();
            for inline in &cell.inlines {
                collect_cell_images(&inline.node, &mut images);
            }
            let explicit: f32 = images
                .iter()
                .filter_map(|image| match image.sizing {
                    ImageSizing::Px(px) => Some(px * z),
                    _ => None,
                })
                .sum();
            if explicit > 0.0 {
                // 单元格多图按合计宽度作列宽下限（单行并排可读；窄列再换行）。
                mins[column] = mins[column].max(explicit + spec.pad_x * 2.0);
            }
        }
    }
    let divide = spec.border * columns.saturating_sub(1) as f32;
    if columns > spec.max_auto_columns {
        let widths = (0..columns)
            .map(|column| spec.min_col_width.max(mins[column]))
            .collect();
        return (widths, true);
    }
    let inner_available = (available - divide).max(1.0);
    let char_weights = super::table::column_weights(&max_chars);
    let pct_sum: f32 = pcts.iter().flatten().sum();
    let weights = if pct_sum > 0.0 {
        let remaining_share = (1.0 - pct_sum).max(0.0);
        let free_sum: f32 = (0..columns)
            .filter(|&c| pcts[c].is_none())
            .map(|c| char_weights[c])
            .sum();
        (0..columns)
            .map(|c| match pcts[c] {
                Some(p) => p,
                None if free_sum > 0.0 => remaining_share * char_weights[c] / free_sum,
                None => 0.0,
            })
            .collect::<Vec<f32>>()
    } else {
        char_weights
    };
    let mut fixed = vec![false; columns];
    loop {
        let fixed_sum: f32 = (0..columns).filter(|&c| fixed[c]).map(|c| mins[c]).sum();
        let free_weight: f32 = (0..columns)
            .filter(|&c| !fixed[c])
            .map(|c| weights[c])
            .sum();
        let remaining = (inner_available - fixed_sum).max(0.0);
        let mut promoted = false;
        for c in 0..columns {
            if fixed[c] || mins[c] <= 0.0 {
                continue;
            }
            let share = if free_weight > 0.0 {
                remaining * weights[c] / free_weight
            } else {
                0.0
            };
            if mins[c] > share + 0.5 {
                fixed[c] = true;
                promoted = true;
            }
        }
        if !promoted {
            break;
        }
    }
    let fixed_sum: f32 = (0..columns).filter(|&c| fixed[c]).map(|c| mins[c]).sum();
    let free_weight: f32 = (0..columns)
        .filter(|&c| !fixed[c])
        .map(|c| weights[c])
        .sum();
    if fixed_sum > inner_available + 0.5 {
        let base: Vec<f32> = (0..columns).map(|c| mins[c].max(1.0)).collect();
        let total: f32 = base.iter().sum();
        let scale = inner_available / total.max(1.0);
        return (base.into_iter().map(|w| w * scale).collect(), false);
    }
    let remaining = (inner_available - fixed_sum).max(0.0);
    let widths = (0..columns)
        .map(|c| {
            if fixed[c] {
                mins[c]
            } else if free_weight > 0.0 {
                remaining * weights[c] / free_weight
            } else {
                0.0
            }
        })
        .collect();
    (widths, false)
}

fn collect_cell_images(node: &InlineNode, out: &mut Vec<ImageNode>) {
    match node {
        InlineNode::Image(image) => out.push(image.clone()),
        InlineNode::Link { children, .. }
        | InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => {
            for child in children {
                collect_cell_images(child, out);
            }
        }
        _ => {}
    }
}

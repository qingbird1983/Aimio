//! L3 表格列宽纯函数（原 app `preview/table.rs`，旧预览与 L3 共用同一真源）。

/// 每列内容量权重：每列取最长单元格字符数；最长列占 6 份、短列约 1 份。
pub fn column_weights(max_chars: &[usize]) -> Vec<f32> {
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
pub fn layout_widths(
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
pub fn total_width(widths: &[f32], border: f32) -> f32 {
    let dividers = border * widths.len().saturating_sub(1) as f32;
    widths.iter().sum::<f32>() + dividers
}

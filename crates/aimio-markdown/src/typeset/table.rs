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

/// 表格总宽 = 列宽之和 + 列竖线宽。
pub fn total_width(widths: &[f32], border: f32) -> f32 {
    let dividers = border * widths.len().saturating_sub(1) as f32;
    widths.iter().sum::<f32>() + dividers
}

/// 表格复制载荷：前 `row_count` 行的纯文本 TSV（制表符分列、换行分行）。
pub(super) fn tsv(table: &crate::semantic::source::LayoutTable, row_count: usize) -> String {
    let mut lines = Vec::with_capacity(row_count);
    for row in table.rows.iter().take(row_count) {
        let cells: Vec<String> = row
            .cells
            .iter()
            .map(|cell| {
                let mut text = String::new();
                for inline in &cell.inlines {
                    crate::semantic::source::collect_plain_inline(&inline.node, &mut text);
                }
                text.replace(['\t', '\n', '\r'], " ").trim().to_owned()
            })
            .collect();
        lines.push(cells.join("\t"));
    }
    lines.join("\n")
}

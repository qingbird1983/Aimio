//! 译文视图：唯一路径走 `translate_base`（逐行基座排版 + 阅读覆盖层）；
//! 本模块保留流式块数据与解析失败行的粗估高度。

use std::sync::{Arc, Mutex};

use crate::preview::document_theme::Typography;

/// 在飞段的部分译文:后台线程只追加;UI 150ms 节拍读取上屏。
pub(crate) struct StreamingBlock {
    pub(crate) key: String,
    pub(crate) text: Arc<Mutex<String>>,
}

impl StreamingBlock {
    /// 读出当前缓冲快照(锁粒度极短,复制小字符串)。
    pub(crate) fn snapshot(&self) -> String {
        self.text
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }
}

/// 未测行的高度估计：按字符数估行；表格按行数给更大的下限，减少首次跳转误差。
/// 口径与原文预览一致，消费同一 [`Typography`]（随字号/行距缩放）。
pub(crate) fn estimate_row(markdown: &str, typo: &Typography) -> f32 {
    let z = typo.body.size / 16.;
    let table_lines = markdown
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .count();
    if table_lines >= 2 {
        return (table_lines as f32 * typo.table.row_height() + 24. * z).clamp(120. * z, 640. * z);
    }
    let chars = markdown.chars().count() as f32;
    let per_line = (60. / z).max(8.);
    ((chars / per_line).ceil().max(1.) * typo.body.line_height + 24. * z).clamp(48. * z, 640. * z)
}

/// 对照 / 仅译文视图：唯一实现转交 [`super::translate_base::render`]。
pub(crate) fn render(
    app: &mut crate::app::App,
    ui: &mut cpui::Ui<'_>,
    base: &std::path::Path,
    colors: &crate::preview::document_theme::ReadingStyle,
    geo: crate::workspace::reading_geometry::ReadingGeometry,
) {
    super::translate_base::render(app, ui, base, colors, geo);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_estimate_grows_with_text_and_tables() {
        let typo = Typography::from_reading(16, 1.625);
        assert!(estimate_row("短句", &typo) >= 48.);
        let long = "字".repeat(180);
        assert!(estimate_row(&long, &typo) > estimate_row("短句", &typo));
        let table = "| a | b |\n|---|---|\n| 1 | 2 |";
        assert!(estimate_row(table, &typo) >= 120.);
        // 字号放大后估高跟随同一排版规格（z = 1.5）。
        let large = Typography::from_reading(24, 1.625);
        assert!(estimate_row(&long, &large) > estimate_row(&long, &typo));
        assert!(estimate_row(table, &large) > estimate_row(table, &typo));
    }
}

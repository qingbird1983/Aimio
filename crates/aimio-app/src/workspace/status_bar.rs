//! 阅读区底部状态栏：常驻细条，内容按设置显示字数与行数。

use aimio_i18n::{Text, fill, tr};

use crate::app::App;

/// 状态栏高度（细条；文字 10px）。
pub(crate) const HEIGHT: f32 = 22.;
/// 两项之间的分隔。
const SEPARATOR: &str = " · ";

/// 从原文统计：非空白字符数与行数（空文档为 0 行）。
pub(crate) fn counts(source: &str) -> (usize, usize) {
    let words = source.chars().filter(|c| !c.is_whitespace()).count();
    let lines = source.lines().count();
    (words, lines)
}

/// 常驻细条：无底色、无分隔线，与阅读区同色。内容（字数 / 行数）默认隐藏，
/// 设置 › 外观 › 文档 ›「显示状态栏内容」打开。
pub(crate) fn render(app: &App, ui: &mut cpui::Ui<'_>) {
    let theme = ui.theme();
    ui.row()
        .w_fill()
        .h(HEIGHT)
        .items_center()
        .justify_end()
        .px(12.)
        .children(|ui| {
            if !app.config.show_status_bar {
                return;
            }
            // 字数/行数在内容变更点(apply_source / 切文档 / 清文档)算好缓存,
            // 每帧只读——开启状态栏不再每帧全量扫描正文。
            let (words, lines) = app.source_counts;
            let text = format!(
                "{}{SEPARATOR}{}",
                fill(
                    tr(app.locale, Text::StatusWords),
                    &[("count", &words.to_string())]
                ),
                fill(
                    tr(app.locale, Text::StatusLines),
                    &[("count", &lines.to_string())]
                ),
            );
            ui.text(text)
                .text_size(10.)
                .text_color(theme.muted_foreground);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_whitespace_and_lines() {
        assert_eq!(counts(""), (0, 0));
        assert_eq!(counts("a b\nc\n"), (3, 2));
        assert_eq!(counts("中文 正文\n\n第二行"), (7, 3));
    }
}

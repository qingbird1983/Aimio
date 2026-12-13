//! 阅读区底部状态栏：靠右显示正文字数与行数。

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

/// 一条靠右的细状态栏：`字数 1,234 · 行数 56`（英文 `Words … · Lines …`）。
pub(crate) fn render(app: &App, ui: &mut cpui::Ui<'_>) {
    let (words, lines) = counts(&app.source);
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
    let theme = ui.theme();
    ui.row()
        .w_fill()
        .h(HEIGHT)
        .items_center()
        .justify_end()
        .px(12.)
        .bg(theme.muted)
        .children(|ui| {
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

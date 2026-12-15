//! 代码块环节：W0 保持 mono 源码卡片（取排版规格表）；W1 接自研词法高亮/行号/复制/横滚。

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};

/// 渲染代码块；`lang` 在 W1 用于语言标签与高亮选择，W0 暂不使用。
pub(crate) fn render_block(
    ui: &mut cpui::Ui<'_>,
    lang: Option<&str>,
    value: &str,
    colors: &DocumentColors,
) {
    let _ = lang;
    let spec = &TYPOGRAPHY.code;
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(spec.border, colors.border)
        .rounded(spec.radius)
        .p(spec.padding)
        .children(|ui| {
            ui.text(value.to_owned())
                .mono()
                .text_size(spec.size)
                .line_height(spec.line_height)
                .text_color(colors.text);
        });
}

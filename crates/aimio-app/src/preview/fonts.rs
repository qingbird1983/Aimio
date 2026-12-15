//! 随包字体与文档字体栈：KaTeX 字体（SIL OFL 1.1，见 assets/fonts/katex/OFL.txt）
//! 经 cpui `FontSpec::Bytes` 内置进产物；W0 先接 Main-Regular 验证加载/度量，W2 补齐字体栈。

use cpui::{FontKind, FontSet, FontSpec, FontStack};

/// KaTeX 主字体（正体）。
const KATEX_MAIN_REGULAR: &[u8] = include_bytes!("../../assets/fonts/katex/KaTeX_Main-Regular.ttf");

/// 应用字体集与公式字体种类。
pub(crate) struct DocumentFonts {
    pub(crate) set: FontSet,
    /// 公式专用字体栈（`FontKind::Custom`；W2 公式排版使用）。
    #[allow(dead_code)]
    pub(crate) math: FontKind,
}

/// 构建文档字体集：保留系统默认 UI/等宽字体，另加公式字体栈。
pub(crate) fn document_fonts() -> DocumentFonts {
    let mut set = FontSet::default();
    let math = set.add(FontStack::proportional(vec![FontSpec::Bytes(
        KATEX_MAIN_REGULAR,
    )]));
    DocumentFonts { set, math }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_katex_font_loads_and_measures_in_cpui() {
        let fonts = document_fonts();
        assert!(matches!(fonts.math, FontKind::Custom(_)));
        let system = cpui::FontSystem::new(&fonts.set).expect("font system");
        let font = cpui::Font::new(fonts.math, 16.0);
        let metrics = system.metrics(font);
        assert!(metrics.ascent > 0.0, "metrics: {metrics:?}");
        assert!(metrics.descent >= 0.0, "metrics: {metrics:?}");
        assert!(system.measure(font, "x") > 0.0);
    }
}

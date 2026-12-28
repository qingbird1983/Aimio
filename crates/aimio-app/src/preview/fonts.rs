//! 随包字体与文档字体栈：20 个 KaTeX 字体（SIL OFL 1.1，见 assets/fonts/katex/OFL.txt）
//! 经 cpui `FontSpec::Bytes` 内置进产物，按 8 个自定义堆栈注册；其后追加文档字体栈与
//! 代码字体栈（`Custom(8)` / `Custom(9)`，cpui `FontSet::MAX_STACKS` 10）。
//!
//! 堆栈顺序固定：`FontSet::add` 返回的 `FontKind::Custom(i)` 就是这里的下标，
//! 公式排版按常量 [`MATH_MAIN`]…[`MATH_TYPEWRITER`] 选用，不依赖运行时传参。
//! 文档/代码字体未配置时栈为空，分别继续回退界面字体与等宽字体。

use cpui::{FontKind, FontSet, FontSpec, FontStack};

macro_rules! katex {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/fonts/katex/", $name))
    };
}

const MAIN_REGULAR: &[u8] = katex!("KaTeX_Main-Regular.ttf");
const MAIN_BOLD: &[u8] = katex!("KaTeX_Main-Bold.ttf");
const MAIN_ITALIC: &[u8] = katex!("KaTeX_Main-Italic.ttf");
const MAIN_BOLD_ITALIC: &[u8] = katex!("KaTeX_Main-BoldItalic.ttf");
const MATH_ITALIC_TTF: &[u8] = katex!("KaTeX_Math-Italic.ttf");
const MATH_BOLD_ITALIC_TTF: &[u8] = katex!("KaTeX_Math-BoldItalic.ttf");
const AMS: &[u8] = katex!("KaTeX_AMS-Regular.ttf");
const CALIGRAPHIC_REGULAR: &[u8] = katex!("KaTeX_Caligraphic-Regular.ttf");
const CALIGRAPHIC_BOLD: &[u8] = katex!("KaTeX_Caligraphic-Bold.ttf");
const FRAKTUR_REGULAR: &[u8] = katex!("KaTeX_Fraktur-Regular.ttf");
const FRAKTUR_BOLD: &[u8] = katex!("KaTeX_Fraktur-Bold.ttf");
const SANS_REGULAR: &[u8] = katex!("KaTeX_SansSerif-Regular.ttf");
const SANS_BOLD: &[u8] = katex!("KaTeX_SansSerif-Bold.ttf");
const SANS_ITALIC: &[u8] = katex!("KaTeX_SansSerif-Italic.ttf");
const SCRIPT_REGULAR: &[u8] = katex!("KaTeX_Script-Regular.ttf");
const SIZE1: &[u8] = katex!("KaTeX_Size1-Regular.ttf");
const SIZE2: &[u8] = katex!("KaTeX_Size2-Regular.ttf");
const SIZE3: &[u8] = katex!("KaTeX_Size3-Regular.ttf");
const SIZE4: &[u8] = katex!("KaTeX_Size4-Regular.ttf");
const TYPEWRITER: &[u8] = katex!("KaTeX_Typewriter-Regular.ttf");

/// 公式字体种类（下标 = 注册顺序，见 [`document_fonts`]）。
pub(crate) const MATH_MAIN: FontKind = FontKind::Custom(0);
pub(crate) const MATH_ITALIC: FontKind = FontKind::Custom(1);
pub(crate) const MATH_BOLD: FontKind = FontKind::Custom(2);
pub(crate) const MATH_BOLD_ITALIC: FontKind = FontKind::Custom(3);
pub(crate) const MATH_DOUBLE_STRUCK: FontKind = FontKind::Custom(4);
pub(crate) const MATH_SCRIPT: FontKind = FontKind::Custom(5);
pub(crate) const MATH_FRAKTUR: FontKind = FontKind::Custom(6);
pub(crate) const MATH_TYPEWRITER: FontKind = FontKind::Custom(7);
/// 文档字体栈（Phase-27）：正文/标题/引用/列表/表格/图注等非公式非代码文本。
pub(crate) const DOC_FONT_STACK: FontKind = FontKind::Custom(8);
/// 代码字体栈（Phase-27）：行内代码与代码块正文。
pub(crate) const CODE_FONT_STACK: FontKind = FontKind::Custom(9);

/// 构建文档字体集：系统默认 UI/等宽字体 + 8 个公式字体栈 + 跟随主题的文档/代码字体栈。
pub(crate) fn document_fonts() -> FontSet {
    document_fonts_for(None, None)
}

/// 按配置构建字体集：`doc`/`code` 为 `None` 时对应栈为空（跟随主题）。
pub(crate) fn document_fonts_for(doc: Option<&str>, code: Option<&str>) -> FontSet {
    let stack = |font: Option<&str>| -> Vec<FontSpec> {
        font.map(|name| FontSpec::Name(name.to_owned()))
            .into_iter()
            .collect()
    };
    document_fonts_stacks(stack(doc), stack(code))
}

fn document_fonts_stacks(doc: Vec<FontSpec>, code: Vec<FontSpec>) -> FontSet {
    let mut set = FontSet::default();
    let stacks: [Vec<&'static [u8]>; 8] = [
        // 0 main：正体/数字/运算符/符号；∑ 等缺字回退 Size 字体。
        vec![MAIN_REGULAR, AMS, SIZE1, SIZE2, SIZE3, SIZE4],
        // 1 italic：数学斜体变量 + 正文字斜体回退。
        vec![MATH_ITALIC_TTF, MAIN_ITALIC, MAIN_REGULAR],
        // 2 bold：正体粗体。
        vec![MAIN_BOLD],
        // 3 bold italic：粗斜体。
        vec![MAIN_BOLD_ITALIC, MATH_BOLD_ITALIC_TTF, MAIN_ITALIC],
        // 4 double struck：\mathbb。
        vec![AMS, MAIN_REGULAR],
        // 5 script：\mathcal / \mathscr。
        vec![CALIGRAPHIC_REGULAR, CALIGRAPHIC_BOLD, SCRIPT_REGULAR],
        // 6 fraktur：\mathfrak。
        vec![FRAKTUR_REGULAR, FRAKTUR_BOLD],
        // 7 typewriter：\mathtt（SansSerif 作缺字回退；\mathsf 走系统 UI）。
        vec![TYPEWRITER, SANS_REGULAR, SANS_BOLD, SANS_ITALIC],
    ];
    for fonts in stacks {
        let specs = fonts.into_iter().map(FontSpec::Bytes).collect();
        set.add(FontStack::proportional(specs));
    }
    debug_assert_eq!(
        set.add(FontStack::proportional(doc)),
        DOC_FONT_STACK,
        "document font stack follows the eight math stacks"
    );
    debug_assert_eq!(
        set.add(FontStack::monospaced(code)),
        CODE_FONT_STACK,
        "code font stack follows the document stack"
    );
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_katex_font_loads_and_measures_in_cpui() {
        let fonts = document_fonts();
        let system = cpui::FontSystem::new(&fonts).expect("font system");
        let font = cpui::Font::new(MATH_MAIN, 16.0);
        let metrics = system.metrics(font);
        assert!(metrics.ascent > 0.0, "metrics: {metrics:?}");
        assert!(metrics.descent >= 0.0, "metrics: {metrics:?}");
        assert!(system.measure(font, "x") > 0.0);
        // 各公式栈都能加载并量出字形：∑ 回退 Size 字体；斜体 α；花体/哥特/双线/等宽字母。
        for (kind, sample) in [
            (MATH_MAIN, "∑∞"),
            (MATH_ITALIC, "xα"),
            (MATH_BOLD, "A1"),
            (MATH_BOLD_ITALIC, "xA"),
            (MATH_DOUBLE_STRUCK, "AR"),
            (MATH_SCRIPT, "AB"),
            (MATH_FRAKTUR, "Ag"),
            (MATH_TYPEWRITER, "x0"),
        ] {
            let font = cpui::Font::new(kind, 16.0);
            for c in sample.chars() {
                assert!(
                    system.measure(font, &c.to_string()) > 0.0,
                    "{kind:?} cannot measure {c:?}"
                );
            }
        }
    }

    #[test]
    fn configured_font_stacks_follow_the_math_stacks_and_fall_back_when_missing() {
        let set = document_fonts_for(Some("Arial"), Some("Consolas"));
        assert_eq!(set.stacks.len(), 10);
        assert_eq!(
            set.stacks[8].fonts,
            vec![FontSpec::Name("Arial".into())],
            "document font stack at Custom(8)"
        );
        assert!(!set.stacks[8].monospaced);
        assert_eq!(
            set.stacks[9].fonts,
            vec![FontSpec::Name("Consolas".into())],
            "code font stack at Custom(9)"
        );
        assert!(set.stacks[9].monospaced);

        let unset = document_fonts();
        assert!(unset.stacks[8].fonts.is_empty());
        assert!(unset.stacks[9].fonts.is_empty());

        // Missing configured fonts are skipped and fall back to theme fonts.
        let missing =
            document_fonts_for(Some("NoSuch-Aimio-Font-xyz"), Some("NoSuch-Aimio-Mono-xyz"));
        let system = cpui::FontSystem::new(&missing).expect("fallback font system");
        for kind in [DOC_FONT_STACK, CODE_FONT_STACK] {
            assert!(system.measure(cpui::Font::new(kind, 16.0), "Hello") > 0.0);
        }
    }

    #[test]
    fn runtime_set_fonts_switches_fonts_and_repaints_with_cpui_test() {
        struct Probe {
            switched: bool,
            widths: Vec<f32>,
            set: Option<FontSet>,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                let font = cpui::Font::new(DOC_FONT_STACK, 16.0);
                self.widths.push(ui.font_system().measure(font, "MMMM"));
                if !self.switched {
                    self.switched = true;
                    ui.set_fonts(self.set.take().expect("first frame switches fonts"));
                }
                ui.text("Hello");
            }
        }

        let set = document_fonts_stacks(vec![FontSpec::Bytes(MAIN_BOLD)], Vec::new());
        let probe = Probe {
            switched: false,
            widths: Vec::new(),
            set: Some(set.clone()),
        };
        let mut harness =
            cpui_test::Harness::with(cpui_test::Setup::new().fonts(document_fonts()), probe);
        assert!(
            harness.output().repaint,
            "switching fonts asks for a redraw"
        );
        harness.frame();
        assert_eq!(harness.ctx.current_fonts(), Some(&set));
        assert!(harness.app.widths.len() >= 2);
        assert_ne!(
            *harness.app.widths.last().unwrap(),
            harness.app.widths[0],
            "later frames measure with the switched document stack"
        );
    }
}

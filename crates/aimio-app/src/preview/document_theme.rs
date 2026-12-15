use cpui::Color;

pub(crate) use crate::preview::diagram_theme::{DiagramColors, DiagramSpec};
pub(crate) use crate::preview::typography::{CodeSpec, HeadingSpec, ReadingStyle, Typography};

struct Palette {
    text: u32,
    caption: u32,
    marker: u32,
    border: u32,
    quote_border: u32,
    code_bg: u32,
    divider: u32,
    highlight_bg: u32,
    table_border: u32,
}

const LIGHT: Palette = Palette {
    text: 0x1f2329,
    caption: 0x646a73,
    marker: 0x1456f0,
    border: 0xdee0e3,
    quote_border: 0xbbbfc4,
    code_bg: 0xf5f6f7,
    divider: 0x1f2329,
    // `==高亮==` 底色（亮黄，黑字可读；所有者目测定稿后只改这里）。
    highlight_bg: 0xfff3a3,
    // 表格边线（比通用 border 深一档，保证表头底色上仍清晰可见；2026-12-15 所有者实机验收定稿）。
    table_border: 0xc7ccd4,
};

const DARK: Palette = Palette {
    text: 0xe8e8e8,
    caption: 0xa8adb5,
    marker: 0x4e83fd,
    border: 0x3a3f45,
    quote_border: 0x6b7178,
    code_bg: 0x2b2f36,
    divider: 0x3a3f45,
    // 暗底高亮：暗黄褐，浅字可读。
    highlight_bg: 0x5c4a1a,
    // 暗色表格边线（在暗底与表头底色上都清晰）。
    table_border: 0x4b5563,
};

fn palette(is_dark: bool) -> &'static Palette {
    if is_dark { &DARK } else { &LIGHT }
}

fn color(value: u32) -> Color {
    Color::hex(value)
}

impl Palette {
    fn c(&self, pick: fn(&Palette) -> u32) -> Color {
        color(pick(self))
    }
}

/// 语法高亮 token 色表（亮/暗各一套；W1，见 specs/phase-3/01-w1-code-block.md §4）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct SyntaxColors {
    pub(crate) text: Color,
    pub(crate) keyword: Color,
    pub(crate) builtin: Color,
    pub(crate) r#type: Color,
    pub(crate) string: Color,
    pub(crate) escape: Color,
    pub(crate) number: Color,
    pub(crate) comment: Color,
    pub(crate) function: Color,
    pub(crate) decorator: Color,
    pub(crate) property: Color,
    pub(crate) variable: Color,
    pub(crate) tag: Color,
    pub(crate) attribute: Color,
    pub(crate) heading: Color,
    pub(crate) emphasis: Color,
    pub(crate) strong: Color,
    pub(crate) link: Color,
    pub(crate) inserted: Color,
    pub(crate) deleted: Color,
    pub(crate) warning: Color,
}

struct SyntaxPalette {
    text: u32,
    keyword: u32,
    builtin: u32,
    r#type: u32,
    string: u32,
    escape: u32,
    number: u32,
    comment: u32,
    function: u32,
    decorator: u32,
    property: u32,
    variable: u32,
    tag: u32,
    attribute: u32,
    heading: u32,
    emphasis: u32,
    strong: u32,
    link: u32,
    inserted: u32,
    deleted: u32,
    warning: u32,
}

const LIGHT_SYNTAX: SyntaxPalette = SyntaxPalette {
    text: 0x1f2329,
    keyword: 0xa626a4,
    builtin: 0x986801,
    r#type: 0xc18401,
    string: 0x3a8a3c,
    escape: 0x986801,
    number: 0x986801,
    comment: 0x787c85,
    function: 0x4078f2,
    decorator: 0xc18401,
    property: 0xe45649,
    variable: 0xe45649,
    tag: 0xe45649,
    attribute: 0x986801,
    heading: 0x4078f2,
    emphasis: 0x986801,
    strong: 0xa626a4,
    link: 0x0184bc,
    inserted: 0x3a8a3c,
    deleted: 0xe45649,
    warning: 0x986801,
};

const DARK_SYNTAX: SyntaxPalette = SyntaxPalette {
    text: 0xe8e8e8,
    keyword: 0xc678dd,
    builtin: 0xe5c07b,
    r#type: 0xe5c07b,
    string: 0x98c379,
    escape: 0xd19a66,
    number: 0xd19a66,
    comment: 0x8b9099,
    function: 0x61afef,
    decorator: 0xe5c07b,
    property: 0xe06c75,
    variable: 0xe06c75,
    tag: 0xe06c75,
    attribute: 0xd19a66,
    heading: 0x61afef,
    emphasis: 0xe5c07b,
    strong: 0xc678dd,
    link: 0x56b6c2,
    inserted: 0x98c379,
    deleted: 0xe06c75,
    warning: 0xe5c07b,
};

impl SyntaxPalette {
    fn colors(&self) -> SyntaxColors {
        SyntaxColors {
            text: color(self.text),
            keyword: color(self.keyword),
            builtin: color(self.builtin),
            r#type: color(self.r#type),
            string: color(self.string),
            escape: color(self.escape),
            number: color(self.number),
            comment: color(self.comment),
            function: color(self.function),
            decorator: color(self.decorator),
            property: color(self.property),
            variable: color(self.variable),
            tag: color(self.tag),
            attribute: color(self.attribute),
            heading: color(self.heading),
            emphasis: color(self.emphasis),
            strong: color(self.strong),
            link: color(self.link),
            inserted: color(self.inserted),
            deleted: color(self.deleted),
            warning: color(self.warning),
        }
    }
}

impl SyntaxColors {
    /// `TokenKind` 到语法色的直接映射（21 项逐项对应）。
    pub(crate) fn of(&self, kind: crate::preview::highlight::TokenKind) -> Color {
        use crate::preview::highlight::TokenKind as K;
        match kind {
            K::Text => self.text,
            K::Keyword => self.keyword,
            K::Builtin => self.builtin,
            K::Type => self.r#type,
            K::String => self.string,
            K::Escape => self.escape,
            K::Number => self.number,
            K::Comment => self.comment,
            K::Function => self.function,
            K::Decorator => self.decorator,
            K::Property => self.property,
            K::Variable => self.variable,
            K::Tag => self.tag,
            K::Attribute => self.attribute,
            K::Heading => self.heading,
            K::Emphasis => self.emphasis,
            K::Strong => self.strong,
            K::Link => self.link,
            K::Inserted => self.inserted,
            K::Deleted => self.deleted,
            K::Warning => self.warning,
        }
    }
}

/// 文档区全部颜色(亮/暗由界面主题决定);`md_view` 的单一取色入口。
#[derive(Debug, Clone, Copy)]
pub(crate) struct DocumentColors {
    pub(crate) is_dark: bool,
    pub(crate) text: Color,
    pub(crate) caption: Color,
    pub(crate) marker: Color,
    pub(crate) border: Color,
    pub(crate) quote_border: Color,
    pub(crate) code_bg: Color,
    pub(crate) divider: Color,
    pub(crate) highlight_bg: Color,
    pub(crate) table_border: Color,
    pub(crate) syntax: SyntaxColors,
    pub(crate) diagram: DiagramColors,
}

pub(crate) fn colors(is_dark: bool) -> DocumentColors {
    let p = palette(is_dark);
    let pick = |get: fn(&Palette) -> u32| p.c(get);
    DocumentColors {
        is_dark,
        text: pick(|p| p.text),
        caption: pick(|p| p.caption),
        marker: pick(|p| p.marker),
        border: pick(|p| p.border),
        quote_border: pick(|p| p.quote_border),
        code_bg: pick(|p| p.code_bg),
        // 分割线亮色 1px #1f232926(alpha 0x26 ≈ 0.15);暗色纯 #3a3f45。
        divider: if is_dark {
            pick(|p| p.divider)
        } else {
            pick(|p| p.divider).alpha(0.15)
        },
        highlight_bg: pick(|p| p.highlight_bg),
        table_border: pick(|p| p.table_border),
        syntax: if is_dark {
            DARK_SYNTAX.colors()
        } else {
            LIGHT_SYNTAX.colors()
        },
        diagram: crate::preview::diagram_theme::diagram_colors(is_dark),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::typography::TYPOGRAPHY;

    #[test]
    fn typography_matches_the_w0_spec_table() {
        assert_eq!(TYPOGRAPHY.body.size, 16.);
        assert_eq!(TYPOGRAPHY.body.line_height, 26.);
        assert_eq!(TYPOGRAPHY.block_gap, 8.);
        let h1 = TYPOGRAPHY.heading(1);
        assert_eq!(
            (h1.size, h1.line_height, h1.top, h1.bottom),
            (26., 36.4, 26., 10.)
        );
        let title = TYPOGRAPHY.heading_at(1, true);
        assert_eq!(
            (title.size, title.line_height, title.top, title.bottom),
            (34., 55.25, 0., 22.)
        );
        assert_eq!(TYPOGRAPHY.heading(6).top, 16.);
        assert_eq!(TYPOGRAPHY.table.row_height(), 46.);
        let table = &TYPOGRAPHY.table;
        assert_eq!(
            (
                table.radius,
                table.border,
                table.min_col_width,
                table.max_auto_columns
            ),
            (8., 1., 144., 5)
        );
        assert_eq!(TYPOGRAPHY.list.indent, 24.);
        assert_eq!(TYPOGRAPHY.page.top, 48.);
        let code = &TYPOGRAPHY.code;
        assert_eq!(
            (
                code.header_height,
                code.header_size,
                code.body_pad_top,
                code.gutter_size,
                code.gutter_gap
            ),
            (36., 12., 8., 12., 12.)
        );
        let math = &TYPOGRAPHY.math;
        assert_eq!(
            (math.display_size, math.inline_size, math.pad_y),
            (18., 16., 12.)
        );
        let diagram = &TYPOGRAPHY.diagram;
        assert_eq!(
            (
                diagram.font_size,
                diagram.edge_label_size,
                diagram.node_label_max,
                diagram.pie_radius
            ),
            (14., 12., 140., 72.)
        );
        assert!(!colors(false).is_dark && colors(true).is_dark);
        assert_ne!(
            colors(false).diagram.node_fill,
            colors(true).diagram.node_fill
        );
        assert!(colors(false).highlight_bg.a > 0.0);
        assert!(colors(true).highlight_bg.a > 0.0);
        assert_ne!(colors(false).highlight_bg, colors(true).highlight_bg);
        assert_ne!(colors(false).table_border, colors(false).border);
        assert_ne!(colors(true).table_border, colors(true).border);
    }

    #[test]
    fn syntax_palette_maps_every_token_kind_in_light_and_dark() {
        use crate::preview::highlight::TokenKind as K;
        let kinds = [
            K::Text,
            K::Keyword,
            K::Builtin,
            K::Type,
            K::String,
            K::Escape,
            K::Number,
            K::Comment,
            K::Function,
            K::Decorator,
            K::Property,
            K::Variable,
            K::Tag,
            K::Attribute,
            K::Heading,
            K::Emphasis,
            K::Strong,
            K::Link,
            K::Inserted,
            K::Deleted,
            K::Warning,
        ];
        let light = colors(false);
        let dark = colors(true);
        for kind in kinds {
            assert!(light.syntax.of(kind).a > 0.0, "{kind:?} light");
            assert!(dark.syntax.of(kind).a > 0.0, "{kind:?} dark");
        }
        assert_ne!(light.syntax.keyword, dark.syntax.keyword);
        assert_eq!(light.syntax.keyword, light.syntax.strong);
        assert_ne!(light.syntax.string, light.syntax.comment);
        assert_eq!(light.syntax.text, light.text);
    }
}

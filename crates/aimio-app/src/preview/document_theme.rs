use cpui::Color;

pub(crate) use crate::preview::diagram_theme::{DiagramColors, DiagramSpec};
pub(crate) use crate::preview::typography::{CodeSpec, HeadingSpec, ReadingStyle, Typography};

struct Palette {
    text: u32,
    caption: u32,
    marker: u32,
    border: u32,
    quote_border: u32,
    divider: u32,
    link: u32,
    task_border: u32,
    task_done: u32,
    image_shadow: u32,
    code_fill: u32,
    code_border: u32,
    code_text: u32,
    code_shadow: u32,
    code_inner_rim: u32,
    code_border_hover: u32,
    code_header_fill: u32,
    code_header_divider: u32,
    code_header_ink: u32,
    code_pill_fill: u32,
    code_pill_hover: u32,
    code_active_pill_fill: u32,
    code_active_pill_ink: u32,
    code_copied_fill: u32,
    code_copied_ink: u32,
    code_line_number: u32,
    inline_fill: u32,
    inline_text: u32,
    table_line: u32,
    table_header: u32,
    highlight_bg: u32,
}

// 值按 0xRRGGBBAA 打包（ArcMD 默认纸面派生色，见 Phase-6 W0 设计稿 §2.1/§2.5/§2.6）。
const LIGHT: Palette = Palette {
    text: 0x1f2329ff,
    caption: 0x646a73ff,
    marker: 0x1456f0ff,
    border: 0xdee0e3ff,
    quote_border: 0xbbbfc4ff,
    divider: 0x1f232926,
    link: 0x336df4ff,
    task_border: 0x00000038,
    task_done: 0x646a73b3,
    image_shadow: 0x00000014,
    code_fill: 0xf8f9fbff,
    code_border: 0xe2e5ecff,
    code_text: 0x24292fff,
    code_shadow: 0x0f172a0d,
    code_inner_rim: 0xffffffcc,
    code_border_hover: 0xc8cfd9ff,
    code_header_fill: 0xf1f3f7ff,
    code_header_divider: 0xe3e6eeff,
    code_header_ink: 0x4b5262ff,
    code_pill_fill: 0x1f232908,
    code_pill_hover: 0x1f232912,
    code_active_pill_fill: 0x336df41a,
    code_active_pill_ink: 0x245bdbff,
    code_copied_fill: 0x16a34a17,
    code_copied_ink: 0x15803dff,
    code_line_number: 0x98a0aeff,
    inline_fill: 0xf2f3f5ff,
    inline_text: 0x2b2f36ff,
    table_line: 0xdee0e3ff,
    table_header: 0xf2f3f5ff,
    highlight_bg: 0xfff3a3ff,
};

const DARK: Palette = Palette {
    text: 0xe3e4e7ff,
    caption: 0xa2a5abff,
    marker: 0x4c88ffff,
    border: 0x393b40ff,
    quote_border: 0x9a9fa8ff,
    divider: 0xffffff26,
    link: 0x4c88ffff,
    task_border: 0xffffff4d,
    task_done: 0xbcc0c7ff,
    image_shadow: 0x00000026,
    code_fill: 0x16171bff,
    code_border: 0x2c2f37ff,
    code_text: 0xe5e7ebff,
    code_shadow: 0x00000042,
    code_inner_rim: 0xffffff10,
    code_border_hover: 0x3f4452ff,
    code_header_fill: 0x1c1e24ff,
    code_header_divider: 0x282b34ff,
    code_header_ink: 0xc9cdd6ff,
    code_pill_fill: 0xffffff0a,
    code_pill_hover: 0xffffff14,
    code_active_pill_fill: 0x4c88ff29,
    code_active_pill_ink: 0x79acffff,
    code_copied_fill: 0x22c55e24,
    code_copied_ink: 0x4ade80ff,
    code_line_number: 0x585e6dff,
    inline_fill: 0x303136ff,
    inline_text: 0xd5d7dbff,
    table_line: 0x393b40ff,
    table_header: 0x28292dff,
    highlight_bg: 0x5c4a1aff,
};

fn palette(is_dark: bool) -> &'static Palette {
    if is_dark { &DARK } else { &LIGHT }
}

/// 不透明 RGB（语法色表）。
fn color(value: u32) -> Color {
    Color::hex(value)
}

/// 0xRRGGBBAA 打包色。
fn rgba(value: u32) -> Color {
    Color::hex(value >> 8).alpha((value & 0xff) as f32 / 255.0)
}

impl Palette {
    fn c(&self, pick: fn(&Palette) -> u32) -> Color {
        rgba(pick(self))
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
    pub(crate) divider: Color,
    pub(crate) link: Color,
    pub(crate) task_border: Color,
    pub(crate) task_done: Color,
    pub(crate) image_shadow: Color,
    pub(crate) code_fill: Color,
    pub(crate) code_border: Color,
    pub(crate) code_text: Color,
    pub(crate) code_shadow: Color,
    pub(crate) code_inner_rim: Color,
    pub(crate) code_border_hover: Color,
    pub(crate) code_header_fill: Color,
    pub(crate) code_header_divider: Color,
    pub(crate) code_header_ink: Color,
    pub(crate) code_pill_fill: Color,
    pub(crate) code_pill_hover: Color,
    pub(crate) code_active_pill_fill: Color,
    pub(crate) code_active_pill_ink: Color,
    pub(crate) code_copied_fill: Color,
    pub(crate) code_copied_ink: Color,
    pub(crate) code_line_number: Color,
    pub(crate) inline_fill: Color,
    pub(crate) inline_text: Color,
    pub(crate) table_line: Color,
    pub(crate) table_header: Color,
    pub(crate) highlight_bg: Color,
    pub(crate) syntax: SyntaxColors,
    pub(crate) diagram: DiagramColors,
}

/// GitHub Callout 的五种语气（ArcMD 色板，Phase-6 W4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// Callout 色调：卡片底 / 边框 / 图标与标题墨色。
pub(crate) struct CalloutTone {
    pub(crate) fill: Color,
    pub(crate) border: Color,
    pub(crate) ink: Color,
}

/// 五种语气 × 亮暗（设计稿 Phase-6 W0 §2.10）。
pub(crate) fn callout_tone(kind: CalloutKind, is_dark: bool) -> CalloutTone {
    let (fill, border, ink) = match (kind, is_dark) {
        (CalloutKind::Note, false) => (0xf0f4ff, 0xbacefd, 0x245bdb),
        (CalloutKind::Note, true) => (0x222d44, 0x2f4880, 0x5b93ff),
        (CalloutKind::Tip, false) => (0xf0fbef, 0xb7edb1, 0x2ea121),
        (CalloutKind::Tip, true) => (0x22342a, 0x2f5c38, 0x51c443),
        (CalloutKind::Important, false) => (0xf6f1fe, 0xcdb2fa, 0x6425d0),
        (CalloutKind::Important, true) => (0x2e2640, 0x4b3a76, 0xa57cf5),
        (CalloutKind::Warning, false) => (0xfff5eb, 0xfed4a4, 0xde7802),
        (CalloutKind::Warning, true) => (0x3b2d21, 0x694824, 0xff9a2e),
        (CalloutKind::Caution, false) => (0xfef1f1, 0xfbbfbc, 0xd83931),
        (CalloutKind::Caution, true) => (0x3b2527, 0x6b3435, 0xf76964),
    };
    CalloutTone {
        fill: Color::hex(fill),
        border: Color::hex(border),
        ink: Color::hex(ink),
    }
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
        divider: pick(|p| p.divider),
        link: pick(|p| p.link),
        task_border: pick(|p| p.task_border),
        task_done: pick(|p| p.task_done),
        image_shadow: pick(|p| p.image_shadow),
        code_fill: pick(|p| p.code_fill),
        code_border: pick(|p| p.code_border),
        code_text: pick(|p| p.code_text),
        code_shadow: pick(|p| p.code_shadow),
        code_inner_rim: pick(|p| p.code_inner_rim),
        code_border_hover: pick(|p| p.code_border_hover),
        code_header_fill: pick(|p| p.code_header_fill),
        code_header_divider: pick(|p| p.code_header_divider),
        code_header_ink: pick(|p| p.code_header_ink),
        code_pill_fill: pick(|p| p.code_pill_fill),
        code_pill_hover: pick(|p| p.code_pill_hover),
        code_active_pill_fill: pick(|p| p.code_active_pill_fill),
        code_active_pill_ink: pick(|p| p.code_active_pill_ink),
        code_copied_fill: pick(|p| p.code_copied_fill),
        code_copied_ink: pick(|p| p.code_copied_ink),
        code_line_number: pick(|p| p.code_line_number),
        inline_fill: pick(|p| p.inline_fill),
        inline_text: pick(|p| p.inline_text),
        table_line: pick(|p| p.table_line),
        table_header: pick(|p| p.table_header),
        highlight_bg: pick(|p| p.highlight_bg),
        syntax: if is_dark {
            DARK_SYNTAX.colors()
        } else {
            LIGHT_SYNTAX.colors()
        },
        diagram: crate::preview::diagram_theme::diagram_colors(is_dark),
    }
}

/// 阅读偏好的推导入口挂在 `App` 上（自 `app.rs` 拆出，源文件 600 行上限，
/// standards/08 §4）：与 `Typography`/`ReadingStyle` 的构造同居一处。
impl crate::app::App {
    pub(crate) fn typography(&self) -> Typography {
        Typography::from_reading(
            self.config.reading_font_size,
            self.config.reading_line_height,
        )
    }

    /// 当前配置推导的阅读区渲染上下文（颜色 + 排版）。
    pub(crate) fn reading_style(&self, is_dark: bool) -> ReadingStyle {
        ReadingStyle::new(
            is_dark,
            self.config.reading_font_size,
            self.config.reading_line_height,
        )
    }

    /// 阅读偏好键：字号/行高变化即作废窗口化高度表。
    pub(crate) fn reading_style_key(&self) -> (u8, u32) {
        (
            self.config.reading_font_size,
            self.config.reading_line_height.to_bits(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::typography::TYPOGRAPHY;

    #[test]
    fn typography_matches_the_phase6_spec_table() {
        assert_eq!(TYPOGRAPHY.body.size, 16.);
        assert_eq!(TYPOGRAPHY.body.line_height, 26.);
        assert_eq!(TYPOGRAPHY.block_gap, 8.);
        let h1 = TYPOGRAPHY.heading(1);
        assert_eq!(
            (h1.size, h1.line_height, h1.top, h1.bottom),
            (26., 36.4, 26., 10.)
        );
        let h4 = TYPOGRAPHY.heading(4);
        assert_eq!((h4.size, h4.line_height), (18., 25.2));
        let title = TYPOGRAPHY.heading_at(1, true);
        assert_eq!(
            (title.size, title.line_height, title.top, title.bottom),
            (34., 55.25, 0., 22.)
        );
        assert_eq!(TYPOGRAPHY.heading_weight, 400);
        assert_eq!(TYPOGRAPHY.bold_weight, 600);
        assert_eq!(TYPOGRAPHY.table_header_weight, 500);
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
        assert_eq!(TYPOGRAPHY.list.item_gap, 8.);
        assert_eq!(TYPOGRAPHY.list.marker_size, 16.);
        assert_eq!(TYPOGRAPHY.list.dot_size, 5.5);
        assert_eq!(TYPOGRAPHY.list.square_size, 5.);
        assert_eq!(TYPOGRAPHY.page.top, 48.);
        assert_eq!(TYPOGRAPHY.page.bottom, 140.);
        let code = &TYPOGRAPHY.code;
        assert_eq!(
            (
                code.radius,
                code.border,
                code.header_height,
                code.header_size,
                code.body_pad_top,
                code.gutter_size,
                code.gutter_right,
                code.code_left,
                code.code_right,
                code.code_bottom
            ),
            (12., 1., 36., 12., 12., 12., 38., 56., 18., 14.)
        );
        let math = &TYPOGRAPHY.math;
        assert_eq!(
            (math.display_size, math.inline_size, math.pad_y),
            (19.36, 17.6, 18.)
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
        assert_eq!(colors(false).table_line, colors(false).border);
        assert_eq!(colors(true).table_line, colors(true).border);
        assert_ne!(colors(false).code_fill, colors(true).code_fill);
        assert_ne!(
            colors(false).code_header_fill,
            colors(true).code_header_fill
        );
        assert_ne!(colors(false).table_header, colors(true).table_header);
        assert_ne!(colors(false).link, colors(true).link);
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
    }
}

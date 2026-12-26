//! 文档区主题适配层（Phase-12 M2a）：调色板/规格单一真源已在 `aimio-markdown::render`；
//! 本模块把核心自有 Color 映射为 cpui 颜色，供基座绘制/编辑页/测试调用方使用。

use cpui::Color;

pub(crate) use crate::preview::typography::{ReadingStyle, Typography};
pub(crate) use aimio_markdown::document::callout::CalloutKind;

/// 文档内容区查找当前命中实色（高对比琥珀；亮暗同色，观感对齐原版内置搜索）。
pub(crate) const FIND_HIGHLIGHT_CURRENT: Color = Color::hex(0xfab818);

/// 核心自有 Color → cpui Color（分量逐一照搬，不改变数值）。
pub(crate) fn to_cpui(color: aimio_markdown::scene::Color) -> Color {
    Color {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    }
}

/// 语法高亮 token 色表（cpui 适配副本，来源 `aimio-markdown::render::colors::SyntaxColors`）。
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

impl SyntaxColors {
    fn from_core(core: aimio_markdown::render::colors::SyntaxColors) -> Self {
        let c = to_cpui;
        Self {
            text: c(core.text),
            keyword: c(core.keyword),
            builtin: c(core.builtin),
            r#type: c(core.r#type),
            string: c(core.string),
            escape: c(core.escape),
            number: c(core.number),
            comment: c(core.comment),
            function: c(core.function),
            decorator: c(core.decorator),
            property: c(core.property),
            variable: c(core.variable),
            tag: c(core.tag),
            attribute: c(core.attribute),
            heading: c(core.heading),
            emphasis: c(core.emphasis),
            strong: c(core.strong),
            link: c(core.link),
            inserted: c(core.inserted),
            deleted: c(core.deleted),
            warning: c(core.warning),
        }
    }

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

/// 文档区全部颜色（核心调色板镜像；cpui 适配副本）。
#[allow(dead_code)]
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
    pub(crate) diagram: crate::preview::diagram_theme::DiagramColors,
}

impl DocumentColors {
    fn from_core(core: aimio_markdown::render::colors::DocumentColors) -> Self {
        let c = to_cpui;
        Self {
            is_dark: core.is_dark,
            text: c(core.text),
            caption: c(core.caption),
            marker: c(core.marker),
            border: c(core.border),
            quote_border: c(core.quote_border),
            divider: c(core.divider),
            link: c(core.link),
            task_border: c(core.task_border),
            task_done: c(core.task_done),
            image_shadow: c(core.image_shadow),
            code_fill: c(core.code_fill),
            code_border: c(core.code_border),
            code_text: c(core.code_text),
            code_shadow: c(core.code_shadow),
            code_inner_rim: c(core.code_inner_rim),
            code_border_hover: c(core.code_border_hover),
            code_header_fill: c(core.code_header_fill),
            code_header_divider: c(core.code_header_divider),
            code_header_ink: c(core.code_header_ink),
            code_pill_fill: c(core.code_pill_fill),
            code_pill_hover: c(core.code_pill_hover),
            code_active_pill_fill: c(core.code_active_pill_fill),
            code_active_pill_ink: c(core.code_active_pill_ink),
            code_copied_fill: c(core.code_copied_fill),
            code_copied_ink: c(core.code_copied_ink),
            code_line_number: c(core.code_line_number),
            inline_fill: c(core.inline_fill),
            inline_text: c(core.inline_text),
            table_line: c(core.table_line),
            table_header: c(core.table_header),
            highlight_bg: c(core.highlight_bg),
            syntax: SyntaxColors::from_core(core.syntax),
            diagram: crate::preview::diagram_theme::diagram_colors(core.is_dark),
        }
    }
}

/// Callout 色调（cpui 适配副本）：卡片底 / 边框 / 图标与标题墨色（当前测试断言消费）。
#[allow(dead_code)]
pub(crate) struct CalloutTone {
    pub(crate) fill: Color,
    pub(crate) border: Color,
    pub(crate) ink: Color,
}

/// 五种语气 × 亮暗（调色板单一真源在 `aimio-markdown::render::colors::callout_tone`）。
#[allow(dead_code)]
pub(crate) fn callout_tone(kind: CalloutKind, is_dark: bool) -> CalloutTone {
    let core = aimio_markdown::render::colors::callout_tone(kind, is_dark);
    CalloutTone {
        fill: to_cpui(core.fill),
        border: to_cpui(core.border),
        ink: to_cpui(core.ink),
    }
}

pub(crate) fn colors(is_dark: bool) -> DocumentColors {
    DocumentColors::from_core(aimio_markdown::render::colors::colors(is_dark))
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

    #[test]
    fn app_palette_maps_core_colors_unchanged() {
        let core = aimio_markdown::render::colors::colors(false);
        let app = colors(false);
        assert_eq!(app.text, to_cpui(core.text));
        assert_eq!(app.text, Color::hex(0x1f2329));
        assert_eq!(app.divider, to_cpui(core.divider));
        assert_eq!(app.highlight_bg, to_cpui(core.highlight_bg));
        assert!(!app.is_dark);
        let dark = colors(true);
        assert!(dark.is_dark);
        assert_eq!(dark.text, Color::hex(0xe3e4e7));
        assert_eq!(
            dark.syntax.keyword,
            to_cpui(aimio_markdown::render::colors::colors(true).syntax.keyword)
        );
        assert_eq!(
            dark.diagram.node_fill,
            crate::preview::diagram_theme::diagram_colors(true).node_fill
        );
    }

    #[test]
    fn callout_tones_map_from_core() {
        let core = aimio_markdown::render::colors::callout_tone(CalloutKind::Note, false);
        let tone = callout_tone(CalloutKind::Note, false);
        assert_eq!(tone.fill, to_cpui(core.fill));
        assert_eq!(tone.border, to_cpui(core.border));
        assert_eq!(tone.ink, to_cpui(core.ink));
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
    }
}

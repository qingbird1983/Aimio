//! 编辑页菜单/工具栏的「转换为 / 插入」候选目录：i18n 标签 + 图标 + 核心可用性查询。

use aimio_i18n::t;
use aimio_markdown::document::{BlockTarget, InsertBlock, can_convert_target, can_insert_block};
use cpui::IconName;

use crate::app::App;

pub(crate) struct Choice<T> {
    pub(crate) value: T,
    pub(crate) label: String,
    pub(crate) icon: IconName,
    pub(crate) shortcut: Option<String>,
    pub(crate) disabled: bool,
}

const CONVERT_TARGETS: [BlockTarget; 12] = [
    BlockTarget::Paragraph,
    BlockTarget::Heading(1),
    BlockTarget::Heading(2),
    BlockTarget::Heading(3),
    BlockTarget::Heading(4),
    BlockTarget::Heading(5),
    BlockTarget::Heading(6),
    BlockTarget::BulletList,
    BlockTarget::OrderedList,
    BlockTarget::TaskList,
    BlockTarget::Blockquote,
    BlockTarget::CodeBlock,
];

fn convert_spec(target: BlockTarget) -> (String, IconName, Option<&'static str>) {
    match target {
        BlockTarget::Paragraph => (
            t!("richtext-target-paragraph").to_string(),
            IconName::Text,
            Some("block-paragraph"),
        ),
        BlockTarget::Heading(1) => (
            t!("richtext-target-heading-1").to_string(),
            IconName::Heading1,
            Some("block-heading-1"),
        ),
        BlockTarget::Heading(2) => (
            t!("richtext-target-heading-2").to_string(),
            IconName::Heading2,
            Some("block-heading-2"),
        ),
        BlockTarget::Heading(3) => (
            t!("richtext-target-heading-3").to_string(),
            IconName::Heading3,
            Some("block-heading-3"),
        ),
        BlockTarget::Heading(4) => (
            t!("richtext-target-heading-4").to_string(),
            IconName::Heading3,
            Some("block-heading-4"),
        ),
        BlockTarget::Heading(5) => (
            t!("richtext-target-heading-5").to_string(),
            IconName::Heading3,
            Some("block-heading-5"),
        ),
        BlockTarget::Heading(6) => (
            t!("richtext-target-heading-6").to_string(),
            IconName::Heading3,
            Some("block-heading-6"),
        ),
        BlockTarget::BulletList => (
            t!("richtext-target-bullet-list").to_string(),
            IconName::List,
            None,
        ),
        BlockTarget::OrderedList => (
            t!("richtext-target-ordered-list").to_string(),
            IconName::ListOrdered,
            None,
        ),
        BlockTarget::TaskList => (
            t!("richtext-target-task-list").to_string(),
            IconName::SquareCheck,
            None,
        ),
        BlockTarget::Blockquote => (
            t!("richtext-target-blockquote").to_string(),
            IconName::Quote,
            None,
        ),
        BlockTarget::CodeBlock => (
            t!("richtext-target-code-block").to_string(),
            IconName::Code,
            None,
        ),
        BlockTarget::Heading(_) | BlockTarget::ThematicBreak => {
            unreachable!("not a convert target")
        }
    }
}

pub(crate) fn convert_choices(app: &App) -> Vec<Choice<BlockTarget>> {
    let editor = app.rich_editor.editor.as_ref();
    CONVERT_TARGETS
        .iter()
        .map(|&target| {
            let (label, icon, shortcut_id) = convert_spec(target);
            Choice {
                value: target,
                label,
                icon,
                shortcut: shortcut_id
                    .and_then(|id| crate::shell::menu::shortcut_text(&app.config, id)),
                disabled: !editor.is_some_and(|editor| {
                    can_convert_target(&editor.doc, &editor.doc_selection(), target)
                }),
            }
        })
        .collect()
}

pub(crate) fn insert_choices(app: &App) -> Vec<Choice<InsertBlock>> {
    let can_insert = app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| can_insert_block(&editor.doc, &editor.doc_selection()));
    [
        (
            InsertBlock::Table { cols: 3 },
            t!("richtext-insert-table").to_string(),
            IconName::Table,
        ),
        (
            InsertBlock::CodeBlock,
            t!("richtext-insert-code-block").to_string(),
            IconName::Code,
        ),
        (
            InsertBlock::MathBlock,
            t!("richtext-insert-math-block").to_string(),
            IconName::Sigma,
        ),
        (
            InsertBlock::Callout,
            t!("richtext-insert-callout").to_string(),
            IconName::Lightbulb,
        ),
        (
            InsertBlock::ThematicBreak,
            t!("richtext-insert-thematic-break").to_string(),
            IconName::Minus,
        ),
        (
            InsertBlock::Image,
            t!("richtext-insert-image").to_string(),
            IconName::Image,
        ),
    ]
    .into_iter()
    .map(|(value, label, icon)| Choice {
        value,
        label,
        icon,
        shortcut: None,
        disabled: !can_insert,
    })
    .collect()
}

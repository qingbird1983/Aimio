//! 编辑页右键菜单的「转换为 / 插入」分组：按模型可用性禁用 + 菜单内可展开列表。

use aimio_i18n::t;
use aimio_richtext::{
    Block, BlockKind, BlockTarget, CalloutKind, DocSelection, InsertBlock, OBJECT_CHAR, PlacePath,
    RichDoc,
};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::ui::menu_system::{self, Item};

use super::menu::MenuGroup;

pub(crate) struct Choice<T> {
    pub(crate) value: T,
    pub(crate) label: &'static str,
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

fn convert_spec(target: BlockTarget) -> (&'static str, IconName, Option<&'static str>) {
    match target {
        BlockTarget::Paragraph => (
            t!("richtext-target-paragraph"),
            IconName::Text,
            Some("block_paragraph"),
        ),
        BlockTarget::Heading(1) => (
            t!("richtext-target-heading-1"),
            IconName::Heading1,
            Some("block_heading_1"),
        ),
        BlockTarget::Heading(2) => (
            t!("richtext-target-heading-2"),
            IconName::Heading2,
            Some("block_heading_2"),
        ),
        BlockTarget::Heading(3) => (
            t!("richtext-target-heading-3"),
            IconName::Heading3,
            Some("block_heading_3"),
        ),
        BlockTarget::Heading(4) => (
            t!("richtext-target-heading-4"),
            IconName::Heading3,
            Some("block_heading_4"),
        ),
        BlockTarget::Heading(5) => (
            t!("richtext-target-heading-5"),
            IconName::Heading3,
            Some("block_heading_5"),
        ),
        BlockTarget::Heading(6) => (
            t!("richtext-target-heading-6"),
            IconName::Heading3,
            Some("block_heading_6"),
        ),
        BlockTarget::BulletList => (t!("richtext-target-bullet-list"), IconName::List, None),
        BlockTarget::OrderedList => (
            t!("richtext-target-ordered-list"),
            IconName::ListOrdered,
            None,
        ),
        BlockTarget::TaskList => (t!("richtext-target-task-list"), IconName::SquareCheck, None),
        BlockTarget::Blockquote => (t!("richtext-target-blockquote"), IconName::Quote, None),
        BlockTarget::CodeBlock => (t!("richtext-target-code-block"), IconName::Code, None),
        BlockTarget::Heading(_) | BlockTarget::ThematicBreak => {
            unreachable!("not a convert target")
        }
    }
}

fn top_blocks<'a>(doc: &'a RichDoc, selection: &DocSelection) -> Vec<&'a Block> {
    if doc.blocks.is_empty() {
        return Vec::new();
    }
    let (start, end) = doc.ordered_selection(selection);
    let (Some(a), Some(b)) = (doc.top_index(start.block), doc.top_index(end.block)) else {
        return Vec::new();
    };
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    doc.blocks
        .get(lo..=hi)
        .map(|slice| slice.iter().collect())
        .unwrap_or_default()
}

fn convert_allowed(block: &Block, target: BlockTarget) -> bool {
    let text = &block.text.text;
    let has_object = text.contains(OBJECT_CHAR);
    match target {
        BlockTarget::Paragraph => match &block.kind {
            BlockKind::Paragraph | BlockKind::Heading { .. } => true,
            BlockKind::CodeBlock { .. } => !has_object,
            BlockKind::List { .. } | BlockKind::Blockquote { .. } => true,
            _ => false,
        },
        BlockTarget::Heading(_) => match &block.kind {
            BlockKind::Paragraph
            | BlockKind::Heading { .. }
            | BlockKind::List { .. }
            | BlockKind::Blockquote { .. } => true,
            BlockKind::CodeBlock { .. } => {
                !has_object && !text.contains('\n') && !text.contains('\r')
            }
            _ => false,
        },
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            match &block.kind {
                BlockKind::Paragraph
                | BlockKind::Heading { .. }
                | BlockKind::List { .. }
                | BlockKind::Blockquote { .. } => true,
                BlockKind::CodeBlock { .. } => !has_object,
                _ => false,
            }
        }
        BlockTarget::Blockquote => match &block.kind {
            BlockKind::Paragraph
            | BlockKind::Heading { .. }
            | BlockKind::List { .. }
            | BlockKind::Blockquote { .. } => true,
            BlockKind::CodeBlock { .. } => !has_object,
            _ => false,
        },
        BlockTarget::CodeBlock => match &block.kind {
            BlockKind::Paragraph | BlockKind::Heading { .. } => !has_object,
            BlockKind::Blockquote { .. } => block.children.iter().all(|child| {
                matches!(child.kind, BlockKind::Paragraph) && !child.text.text.contains(OBJECT_CHAR)
            }),
            BlockKind::CodeBlock { .. } => true,
            _ => false,
        },
        BlockTarget::ThematicBreak => false,
    }
}

pub(crate) fn convert_choices(app: &App) -> Vec<Choice<BlockTarget>> {
    let editor = app.rich_editor.editor.as_ref();
    let blocks = editor.map_or_else(Vec::new, |editor| {
        top_blocks(&editor.doc, &editor.selection)
    });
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
                disabled: blocks.is_empty()
                    || !blocks.iter().all(|block| convert_allowed(block, target)),
            }
        })
        .collect()
}

fn insert_allowed(doc: &RichDoc, selection: &DocSelection) -> bool {
    if doc.blocks.is_empty() {
        return true;
    }
    let pos = if selection.is_empty() {
        selection.caret.clone()
    } else {
        doc.ordered_selection(selection).0
    };
    if pos.path != PlacePath::Text {
        return false;
    }
    let Some(index) = doc.top_index(pos.block) else {
        return false;
    };
    doc.blocks
        .get(index)
        .is_some_and(|block| matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading { .. }))
}

pub(crate) fn insert_choices(app: &App) -> Vec<Choice<InsertBlock>> {
    let can_insert = app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| insert_allowed(&editor.doc, &editor.selection));
    [
        (
            InsertBlock::Table { cols: 3 },
            t!("richtext-insert-table"),
            IconName::Table,
        ),
        (
            InsertBlock::CodeBlock,
            t!("richtext-insert-code-block"),
            IconName::Code,
        ),
        (
            InsertBlock::MathBlock,
            t!("richtext-insert-math-block"),
            IconName::Sigma,
        ),
        (
            InsertBlock::Callout,
            t!("richtext-insert-callout"),
            IconName::Lightbulb,
        ),
        (
            InsertBlock::ThematicBreak,
            t!("richtext-insert-thematic-break"),
            IconName::Minus,
        ),
        (
            InsertBlock::Image,
            t!("richtext-insert-image"),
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

/// 普通引用「转为提示块 ▸」类型候选（5 种标准 callout）。
pub(crate) fn callout_choices() -> Vec<Choice<CalloutKind>> {
    [
        (
            CalloutKind::Note,
            t!("richtext-callout-note"),
            IconName::Info,
        ),
        (
            CalloutKind::Tip,
            t!("richtext-callout-tip"),
            IconName::Lightbulb,
        ),
        (
            CalloutKind::Important,
            t!("richtext-callout-important"),
            IconName::Alert,
        ),
        (
            CalloutKind::Warning,
            t!("richtext-callout-warning"),
            IconName::Warning,
        ),
        (
            CalloutKind::Caution,
            t!("richtext-callout-caution"),
            IconName::Stop,
        ),
    ]
    .into_iter()
    .map(|(value, label, icon)| Choice {
        value,
        label,
        icon,
        shortcut: None,
        disabled: false,
    })
    .collect()
}

/// 在 `MenuBuilder::custom` 内渲染一个可展开分组（标题行 + 展开后的子项行）。
pub(crate) fn render_group<T: Copy>(
    ui: &mut Ui<'_>,
    expand: &mut Option<MenuGroup>,
    group: MenuGroup,
    label: &'static str,
    choices: &[Choice<T>],
) -> Option<T> {
    let expanded = *expand == Some(group);
    let width = ui.available_width();
    let header = Item::new(label)
        .icon(if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .disabled(choices.iter().all(|choice| choice.disabled));
    if menu_system::custom_item(ui, header, width, true) {
        *expand = if expanded { None } else { Some(group) };
        ui.request_repaint();
    }
    if !expanded {
        return None;
    }
    for choice in choices {
        let item = Item::new(choice.label)
            .icon(choice.icon)
            .shortcut_if(choice.shortcut.clone())
            .disabled(choice.disabled);
        if menu_system::custom_item(ui, item, width, true) {
            return Some(choice.value);
        }
    }
    None
}

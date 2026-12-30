//! 译文结构保持投影（Phase-23 I6）：把译文作为原 `RichDoc` 对应节点的文本替换，
//! 保留块/子块/HTML 分组/对齐/表格行列/列表/引用结构与全部 `BlockId`；
//! 只有文本与折行高度变化。解析的只是各单元译文片段，不重拼整篇 Markdown 重解析。

use aimio_markdown::document::{
    Block, BlockKind, InlineObject, Marks, OBJECT_CHAR, RichDoc, RichText, import_inline,
    import_table_cells, semantic_hash,
};

use crate::cache::TranslationCache;
use crate::unit::{TranslationUnit, UnitKind};
use crate::view::{TRANSLATE_LINK_PREFIX, ViewMode};

/// 投影一份译文文档。`partial` 为流式在飞段的 `(key, 当前已生成译文)`。
pub fn project_translation(
    doc: &RichDoc,
    units: &[TranslationUnit],
    cache: &TranslationCache,
    mode: ViewMode,
    partial: Option<(&str, &str)>,
    untranslated: &str,
    translate_this: &str,
) -> RichDoc {
    let mut projected = doc.clone();
    if mode == ViewMode::SourceOnly {
        return projected;
    }
    let translatable: Vec<&TranslationUnit> =
        units.iter().filter(|unit| unit.is_translatable()).collect();
    let mut cursor = 0;
    let _ = project_blocks(
        &mut projected.blocks,
        &translatable,
        &mut cursor,
        cache,
        mode,
        partial,
        untranslated,
        translate_this,
    );
    projected
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextSlot {
    Paragraph,
    Heading,
    Table,
}

fn slot_of(kind: &BlockKind) -> Option<TextSlot> {
    match kind {
        BlockKind::Paragraph => Some(TextSlot::Paragraph),
        BlockKind::Heading { .. } => Some(TextSlot::Heading),
        BlockKind::Table { .. } => Some(TextSlot::Table),
        _ => None,
    }
}

fn unit_matches(unit: &TranslationUnit, slot: TextSlot) -> bool {
    matches!(
        (unit.kind(), slot),
        (UnitKind::Paragraph, TextSlot::Paragraph)
            | (UnitKind::Heading, TextSlot::Heading)
            | (UnitKind::Table, TextSlot::Table)
    )
}

fn translation_for(
    unit: &TranslationUnit,
    cache: &TranslationCache,
    partial: Option<(&str, &str)>,
) -> Option<String> {
    if let Some((key, text)) = partial
        && key == unit.key()
        && !text.trim().is_empty()
    {
        return Some(text.to_owned());
    }
    cache
        .get(unit.key())
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

fn push_break(rich: &mut RichText) {
    let marks = Marks {
        inline: Some(InlineObject::Break { hard: true }),
        ..Marks::default()
    };
    rich.push(OBJECT_CHAR.to_string().as_str(), marks);
}

fn placeholder_inline(
    unit: &TranslationUnit,
    untranslated: &str,
    translate_this: &str,
) -> RichText {
    let markdown = format!(
        "{untranslated} · [{translate_this}]({TRANSLATE_LINK_PREFIX}{})",
        unit.key()
    );
    import_inline(&markdown)
}

fn table_shape_matches(
    header: &[RichText],
    rows: &[Vec<RichText>],
    translated_header: &[RichText],
    translated_rows: &[Vec<RichText>],
) -> bool {
    translated_header.len() == header.len()
        && translated_rows.len() == rows.len()
        && translated_rows
            .iter()
            .zip(rows)
            .all(|(translated, original)| translated.len() == original.len())
}

/// 译文表格形状是否与原表一致（视图/导出与投影共用口径；形状不符回退原表）。
pub(crate) fn table_translation_matches(source: &str, translation: &str) -> bool {
    let Some((header, rows)) = import_table_cells(source) else {
        return false;
    };
    let Some((translated_header, translated_rows)) = import_table_cells(translation) else {
        return false;
    };
    table_shape_matches(&header, &rows, &translated_header, &translated_rows)
}

/// 仅含硬换行对象的段落：独占 `<br>` 被 importer 还原成的段落（对应 Verbatim 单元，
/// 不参与译文投影，也不消费 Paragraph 单元——否则后续段落译文整段错位；审计 45·4）。
fn is_break_only_paragraph(block: &Block) -> bool {
    matches!(block.kind, BlockKind::Paragraph)
        && !block.text.text.is_empty()
        && block.text.text.chars().all(|ch| ch == OBJECT_CHAR)
        && block
            .text
            .runs
            .iter()
            .all(|run| matches!(run.marks.inline, Some(InlineObject::Break { .. })))
}

#[allow(clippy::too_many_arguments)]
fn project_blocks(
    blocks: &mut [Block],
    units: &[&TranslationUnit],
    cursor: &mut usize,
    cache: &TranslationCache,
    mode: ViewMode,
    partial: Option<(&str, &str)>,
    untranslated: &str,
    translate_this: &str,
) -> bool {
    let mut any_changed = false;
    for block in blocks.iter_mut() {
        let mut changed = false;
        match &mut block.kind {
            BlockKind::Paragraph | BlockKind::Heading { .. } => {
                // 空容器补的可编辑空段落（无原文范围）不对应单元。
                if block.text.is_empty() && block.source.is_empty() {
                    continue;
                }
                if is_break_only_paragraph(block) {
                    continue;
                }
                let slot = slot_of(&block.kind).expect("text slot");
                let Some(index) = units[*cursor..]
                    .iter()
                    .position(|unit| unit_matches(unit, slot))
                    .map(|offset| *cursor + offset)
                else {
                    continue;
                };
                *cursor = index + 1;
                let unit = units[index];
                let translated = translation_for(unit, cache, partial);
                match mode {
                    ViewMode::SourceOnly => {}
                    ViewMode::TranslationOnly => {
                        if let Some(text) = translated.as_deref() {
                            let inline = import_inline(text);
                            if !inline.text.is_empty() {
                                block.text = inline;
                                changed = true;
                            }
                        }
                    }
                    ViewMode::Both => {
                        let mut rich = block.text.clone();
                        push_break(&mut rich);
                        match translated.as_deref() {
                            Some(text) => rich.append(import_inline(text)),
                            None => {
                                rich.append(placeholder_inline(unit, untranslated, translate_this))
                            }
                        }
                        block.text = rich;
                        changed = true;
                    }
                }
            }
            BlockKind::Table { header, rows, .. } => {
                let Some(index) = units[*cursor..]
                    .iter()
                    .position(|unit| unit_matches(unit, TextSlot::Table))
                    .map(|offset| *cursor + offset)
                else {
                    continue;
                };
                *cursor = index + 1;
                let unit = units[index];
                let translated = translation_for(unit, cache, partial);
                match mode {
                    ViewMode::SourceOnly => {}
                    ViewMode::TranslationOnly => {
                        if let Some(text) = translated.as_deref()
                            && let Some((translated_header, translated_rows)) =
                                import_table_cells(text)
                            && table_shape_matches(
                                header,
                                rows,
                                &translated_header,
                                &translated_rows,
                            )
                        {
                            *header = translated_header;
                            *rows = translated_rows;
                            changed = true;
                        }
                    }
                    ViewMode::Both => {
                        if let Some(text) = translated.as_deref()
                            && let Some((translated_header, translated_rows)) =
                                import_table_cells(text)
                            && table_shape_matches(
                                header,
                                rows,
                                &translated_header,
                                &translated_rows,
                            )
                        {
                            for (cell, translated) in header.iter_mut().zip(translated_header) {
                                push_break(cell);
                                cell.append(translated);
                            }
                            for (row, translated_row) in rows.iter_mut().zip(translated_rows) {
                                for (cell, translated) in row.iter_mut().zip(translated_row) {
                                    push_break(cell);
                                    cell.append(translated);
                                }
                            }
                            changed = true;
                        } else if let Some(cell) = header.first_mut() {
                            push_break(cell);
                            cell.append(placeholder_inline(unit, untranslated, translate_this));
                            changed = true;
                        }
                    }
                }
            }
            BlockKind::Image { .. } => {
                // 图片段落对应的 Paragraph 单元保持原样（不译图片源码），仅推进指针。
                let matched = units.get(*cursor).is_some_and(|unit| {
                    unit.kind() == UnitKind::Paragraph
                        && (unit.source().trim_start().starts_with("![")
                            || (!block.source.is_empty() && unit.range() == block.source))
                });
                if matched {
                    *cursor += 1;
                }
            }
            BlockKind::Blockquote { .. }
            | BlockKind::List { .. }
            | BlockKind::ListItem { .. }
            | BlockKind::FootnoteDefinition { .. } => {
                changed = project_blocks(
                    &mut block.children,
                    units,
                    cursor,
                    cache,
                    mode,
                    partial,
                    untranslated,
                    translate_this,
                );
            }
            _ => {}
        }
        if changed {
            // 容器自身的 origin_hash 覆盖子块文本：子块译文变了，顶层块缓存键也必须失效。
            block.origin_hash = semantic_hash(block);
            any_changed = true;
        }
    }
    any_changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_units;
    use aimio_markdown::document::{BlockId, BlockKind, import};

    fn units(source: &str) -> Vec<TranslationUnit> {
        let doc = aimio_markdown::parse::Document::parse(source).unwrap();
        split_units(&doc)
    }

    #[test]
    fn translation_only_preserves_blocks_ids_and_alignment() {
        let source = "!!\n\n| A | B |\n|---|:--:|\n| 1 | 2 |\n\n- 项一\n- 项二\n";
        let mut doc = import(source).unwrap();
        doc.blocks
            .retain(|block| !matches!(block.kind, BlockKind::HtmlBlock { .. }));
        let units = units(source);
        let mut cache = TranslationCache::new();
        for unit in units.iter().filter(|u| u.is_translatable()) {
            let translated = match unit.kind() {
                UnitKind::Table => "| 甲 | 乙 |\n|---|:--:|\n| 壹 | 贰 |\n",
                _ => "译文",
            };
            cache.insert(unit.key(), translated);
        }
        let before: Vec<BlockId> = collect_ids(&doc);
        let projected = project_translation(
            &doc,
            &units,
            &cache,
            ViewMode::TranslationOnly,
            None,
            "未译",
            "翻译此段",
        );
        assert_eq!(collect_ids(&projected), before);
        assert_eq!(projected.blocks.len(), doc.blocks.len());
        let table = projected
            .blocks
            .iter()
            .find_map(|block| match &block.kind {
                BlockKind::Table {
                    align,
                    header,
                    rows,
                } => Some((align, header, rows)),
                _ => None,
            })
            .expect("table preserved");
        assert_eq!(table.0.len(), 2);
        assert_eq!(table.1[0].text, "甲");
        assert_eq!(table.2[0][1].text, "贰");
    }

    #[test]
    fn nested_list_translation_refreshes_container_origin_hash() {
        let source = "1. Install the crate\n2. Run the example\n";
        let doc = import(source).unwrap();
        let units = units(source);
        let mut cache = TranslationCache::new();
        for (unit, text) in units.iter().zip(["安装 crate", "运行示例"]) {
            cache.insert(unit.key(), text);
        }
        let before = doc.blocks[0].origin_hash;
        let projected = project_translation(
            &doc,
            &units,
            &cache,
            ViewMode::TranslationOnly,
            None,
            "未译",
            "翻译此段",
        );
        let list = &projected.blocks[0];
        assert!(matches!(list.kind, BlockKind::List { ordered: true, .. }));
        let texts: Vec<&str> = list
            .children
            .iter()
            .filter_map(|item| item.children.first())
            .map(|child| child.text.text.as_str())
            .collect();
        assert_eq!(texts, ["安装 crate", "运行示例"]);
        assert_ne!(list.origin_hash, before, "container hash must change");
        assert_eq!(
            list.origin_hash,
            semantic_hash(list),
            "container hash must cover translated children"
        );
    }

    #[test]
    fn both_mode_keeps_structure_and_adds_translation_text() {
        let source = "Hello **world**\n";
        let doc = import(source).unwrap();
        let units = units(source);
        let mut cache = TranslationCache::new();
        for unit in units.iter().filter(|u| u.is_translatable()) {
            cache.insert(unit.key(), "你好世界");
        }
        let projected = project_translation(
            &doc,
            &units,
            &cache,
            ViewMode::Both,
            None,
            "未译",
            "翻译此段",
        );
        assert_eq!(projected.blocks.len(), 1);
        assert_eq!(projected.blocks[0].kind, BlockKind::Paragraph);
        assert!(projected.blocks[0].text.text.contains("Hello"));
        assert!(projected.blocks[0].text.text.contains("你好世界"));
    }

    #[test]
    fn standalone_br_and_callout_body_align_translations() {
        // 审计 45·4：独占 `<br>` 还原成的段落不消费 Paragraph 单元，后续段落不错位。
        let source = "First.\n\n<br>\n\nSecond.\n";
        let doc = import(source).unwrap();
        let unit_list = units(source);
        let mut cache = TranslationCache::new();
        let translatable: Vec<_> = unit_list.iter().filter(|u| u.is_translatable()).collect();
        assert_eq!(translatable.len(), 2);
        cache.insert(translatable[0].key(), "第一。");
        cache.insert(translatable[1].key(), "第二。");
        let projected = project_translation(
            &doc,
            &unit_list,
            &cache,
            ViewMode::TranslationOnly,
            None,
            "未译",
            "翻译此段",
        );
        assert_eq!(projected.blocks[0].text.text, "第一。");
        assert!(
            projected.blocks[1]
                .text
                .runs
                .iter()
                .all(|run| matches!(run.marks.inline, Some(InlineObject::Break { .. }))),
            "<br> block stays a break, not a translation"
        );
        assert_eq!(projected.blocks[2].text.text, "第二。");

        // callout 头行不送译，正文与后续段落按序对齐。
        for source in [
            "> [!NOTE]\n>\n> Body.\n\nNext.\n",
            "> [!NOTE]\n> Body.\n\nNext.\n",
        ] {
            let doc = import(source).unwrap();
            let unit_list = units(source);
            let translatable: Vec<_> = unit_list.iter().filter(|u| u.is_translatable()).collect();
            let sources: Vec<&str> = translatable.iter().map(|u| u.source()).collect();
            assert_eq!(sources, ["Body.", "Next."], "callout head is not a unit");
            let mut cache = TranslationCache::new();
            cache.insert(translatable[0].key(), "正文。");
            cache.insert(translatable[1].key(), "下一段。");
            let projected = project_translation(
                &doc,
                &unit_list,
                &cache,
                ViewMode::TranslationOnly,
                None,
                "未译",
                "翻译此段",
            );
            assert_eq!(
                projected.blocks[0].children[0].text.text, "正文。",
                "callout body gets its own translation"
            );
            assert_eq!(
                projected.blocks[1].text.text, "下一段。",
                "next paragraph keeps its translation"
            );
        }
    }

    fn collect_ids(doc: &RichDoc) -> Vec<BlockId> {
        fn walk(blocks: &[Block], out: &mut Vec<BlockId>) {
            for block in blocks {
                out.push(block.id);
                walk(&block.children, out);
            }
        }
        let mut out = Vec::new();
        walk(&doc.blocks, &mut out);
        out
    }
}

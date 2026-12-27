//! `edit` 的单个 op 解析与执行（Q-205-B）。

use super::*;

fn check_keys(
    obj: &Map<String, Value>,
    allowed: &[&str],
    index: usize,
    op: &str,
) -> Result<(), CliError> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid_op(
                index,
                op,
                format!("unknown field `{key}` for op `{op}`"),
                key,
            ));
        }
    }
    Ok(())
}

fn required_str<'a>(
    obj: &'a Map<String, Value>,
    key: &str,
    index: usize,
    op: &str,
) -> Result<&'a str, CliError> {
    obj.get(key).and_then(Value::as_str).ok_or_else(|| {
        invalid_op(
            index,
            op,
            format!("op `{op}` requires string field `{key}`"),
            key,
        )
    })
}

fn optional_str<'a>(
    obj: &'a Map<String, Value>,
    key: &str,
    index: usize,
    op: &str,
) -> Result<Option<&'a str>, CliError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(invalid_op(
            index,
            op,
            format!("field `{key}` must be a string or null"),
            key,
        )),
    }
}

fn required_block(obj: &Map<String, Value>, index: usize, op: &str) -> Result<BlockId, CliError> {
    obj.get("block").and_then(Value::as_u64).ok_or_else(|| {
        invalid_op(
            index,
            op,
            "op requires integer field `block` (top-level block id)",
            "block",
        )
    })
}

fn parse_u32_value(value: &Value, field: &str, index: usize, op: &str) -> Result<u32, CliError> {
    let raw = value.as_u64().ok_or_else(|| {
        invalid_op(
            index,
            op,
            format!("field `{field}` must be a non-negative integer"),
            field,
        )
    })?;
    u32::try_from(raw)
        .map_err(|_| invalid_op(index, op, format!("field `{field}` out of range"), field))
}

fn parse_position(value: &Value, index: usize, op: &str, field: &str) -> Result<DocPos, CliError> {
    let obj = value
        .as_object()
        .ok_or_else(|| invalid_op(index, op, format!("`{field}` must be an object"), field))?;
    for key in obj.keys() {
        if !["block", "offset", "children", "cell"].contains(&key.as_str()) {
            return Err(invalid_op(
                index,
                op,
                format!("unknown position field `{key}` in `{field}`"),
                field,
            ));
        }
    }
    let block = obj
        .get("block")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_op(index, op, "position requires integer `block`", field))?;
    let offset_raw = obj
        .get("offset")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_op(index, op, "position requires integer `offset`", field))?;
    let offset = usize::try_from(offset_raw)
        .map_err(|_| invalid_op(index, op, "position offset out of range", field))?;
    let cell = match obj.get("cell") {
        None | Some(Value::Null) => None,
        Some(value) => Some(parse_u32_value(value, "cell", index, op)?),
    };
    let children: Vec<u32> = match obj.get("children") {
        None | Some(Value::Null) => Vec::new(),
        Some(value) => {
            let array = value.as_array().ok_or_else(|| {
                invalid_op(index, op, "position `children` must be an array", field)
            })?;
            array
                .iter()
                .map(|item| parse_u32_value(item, "children", index, op))
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    let mut path = match cell {
        Some(cell) => PlacePath::Cell(cell),
        None => PlacePath::Text,
    };
    for child in children.into_iter().rev() {
        path = PlacePath::Child(child, Box::new(path));
    }
    Ok(DocPos {
        block,
        path,
        offset,
    })
}

fn parse_selection(value: &Value, index: usize, op: &str) -> Result<DocSelection, CliError> {
    let obj = value
        .as_object()
        .ok_or_else(|| invalid_op(index, op, "`selection` must be an object", "selection"))?;
    for key in obj.keys() {
        if !["anchor", "caret"].contains(&key.as_str()) {
            return Err(invalid_op(
                index,
                op,
                format!("unknown selection field `{key}`"),
                "selection",
            ));
        }
    }
    let anchor = parse_position(
        obj.get("anchor").ok_or_else(|| {
            invalid_op(
                index,
                op,
                "selection requires `anchor` position",
                "selection",
            )
        })?,
        index,
        op,
        "selection.anchor",
    )?;
    let caret = parse_position(
        obj.get("caret").ok_or_else(|| {
            invalid_op(
                index,
                op,
                "selection requires `caret` position",
                "selection",
            )
        })?,
        index,
        op,
        "selection.caret",
    )?;
    Ok(DocSelection::new(anchor, caret))
}

fn required_selection(
    obj: &Map<String, Value>,
    index: usize,
    op: &str,
) -> Result<DocSelection, CliError> {
    parse_selection(
        obj.get("selection").ok_or_else(|| {
            invalid_op(
                index,
                op,
                format!("op `{op}` requires `selection`"),
                "selection",
            )
        })?,
        index,
        op,
    )
}

/// 块级 op 的定位选区：取该块内第一个可编辑叶起点（容器块也能定位）。
fn selection_for_block(doc: &RichDoc, block: BlockId) -> DocSelection {
    let start = doc
        .editable_leaves()
        .into_iter()
        .find(|(start, _)| start.block == block)
        .map(|(start, _)| start)
        .unwrap_or_else(|| DocPos {
            block,
            path: PlacePath::Text,
            offset: 0,
        });
    DocSelection::caret(start)
}

/// 块级 op 的选区锚点：选区校验只认顶层块（`DocPos.block` 是顶层 id），
/// 目标是子块时锚定到包含它的宿主顶层块。
fn selection_anchor_for(
    doc: &RichDoc,
    block: BlockId,
    index: usize,
    op: &str,
) -> Result<BlockId, CliError> {
    if doc.top_index(block).is_some() {
        return Ok(block);
    }
    fn contains(top: &Block, id: BlockId) -> bool {
        top.id == id || top.children.iter().any(|child| contains(child, id))
    }
    doc.blocks
        .iter()
        .find(|top| contains(top, block))
        .map(|top| top.id)
        .ok_or_else(|| invalid_op(index, op, format!("unknown block id {block}"), "block"))
}

fn parse_format_mark(raw: &str, index: usize, op: &str) -> Result<FormatMark, CliError> {
    match raw {
        "bold" => Ok(FormatMark::Bold),
        "italic" => Ok(FormatMark::Italic),
        "delete" | "strikethrough" => Ok(FormatMark::Delete),
        "highlight" => Ok(FormatMark::Highlight),
        "code" | "inline-code" => Ok(FormatMark::Code),
        other => Err(invalid_op(
            index,
            op,
            format!("unknown mark `{other}` (expected bold|italic|delete|highlight|code)"),
            "mark",
        )),
    }
}

fn parse_block_target(raw: &str, index: usize, op: &str) -> Result<BlockTarget, CliError> {
    let target = match raw {
        "paragraph" => BlockTarget::Paragraph,
        "heading-1" => BlockTarget::Heading(1),
        "heading-2" => BlockTarget::Heading(2),
        "heading-3" => BlockTarget::Heading(3),
        "heading-4" => BlockTarget::Heading(4),
        "heading-5" => BlockTarget::Heading(5),
        "heading-6" => BlockTarget::Heading(6),
        "bullet-list" => BlockTarget::BulletList,
        "ordered-list" => BlockTarget::OrderedList,
        "task-list" => BlockTarget::TaskList,
        "blockquote" => BlockTarget::Blockquote,
        "code-block" => BlockTarget::CodeBlock,
        other => {
            return Err(invalid_op(
                index,
                op,
                format!(
                    "unknown block target `{other}` (expected paragraph|heading-1..6|bullet-list|ordered-list|task-list|blockquote|code-block)"
                ),
                "target",
            ));
        }
    };
    Ok(target)
}

fn parse_align(
    raw: &str,
    index: usize,
    op: &str,
) -> Result<aimio_markdown::document::Align, CliError> {
    match raw {
        "none" => Ok(aimio_markdown::document::Align::None),
        "left" => Ok(aimio_markdown::document::Align::Left),
        "right" => Ok(aimio_markdown::document::Align::Right),
        "center" => Ok(aimio_markdown::document::Align::Center),
        other => Err(invalid_op(
            index,
            op,
            format!("unknown align `{other}` (expected none|left|right|center)"),
            "align",
        )),
    }
}

fn parse_table_action(raw: &str, index: usize, op: &str) -> Result<TableEdit, CliError> {
    match raw {
        "insert-row-above" => Ok(TableEdit::InsertRowAbove),
        "insert-row-below" => Ok(TableEdit::InsertRowBelow),
        "delete-row" => Ok(TableEdit::DeleteRow),
        "insert-col-left" => Ok(TableEdit::InsertColLeft),
        "insert-col-right" => Ok(TableEdit::InsertColRight),
        "delete-col" => Ok(TableEdit::DeleteCol),
        other => Err(invalid_op(
            index,
            op,
            format!(
                "unknown table action `{other}` (expected insert-row-above|insert-row-below|delete-row|insert-col-left|insert-col-right|delete-col|set-align)"
            ),
            "action",
        )),
    }
}

pub(super) fn apply_op(state: &mut State, index: usize, raw: &Value) -> Result<bool, CliError> {
    let obj = raw
        .as_object()
        .ok_or_else(|| invalid_op(index, "?", "each op must be a JSON object", "op"))?;
    let op = required_str(obj, "op", index, "?")?;
    // before 用上一个 op 缓存的哈希（审计 39 Nice 16）：全文档 semantic_hash 每个
    // op 只算一次（在后端 finish_plan 里），不再 before/after 各来一次全量遍历。
    let before = state.last_hash.unwrap_or_else(|| state.doc.semantic_hash());
    let mut outputs = Map::new();
    let plan = match op {
        "block_markdown" => {
            check_keys(obj, &["op", "block"], index, op)?;
            let block = required_block(obj, index, op)?;
            let markdown = block_markdown(&state.doc, block).map_err(|error| {
                CliError::new(
                    ErrorCode::InvalidInput,
                    format!("edit op #{index} `{op}` failed: {error}"),
                )
                .with_details(json!({ "op_index": index, "op": op, "reason": error.to_string() }))
            })?;
            outputs.insert("markdown".to_owned(), json!(markdown));
            None
        }
        "replace_all" => {
            check_keys(obj, &["op", "query", "replacement"], index, op)?;
            let query = required_str(obj, "query", index, op)?;
            let replacement = required_str(obj, "replacement", index, op)?;
            Some(replace_all(&state.doc, query, replacement))
        }
        "toggle_format" => {
            check_keys(obj, &["op", "mark", "selection"], index, op)?;
            let mark = parse_format_mark(required_str(obj, "mark", index, op)?, index, op)?;
            let selection = required_selection(obj, index, op)?;
            Some(toggle_format(&state.doc, &selection, mark))
        }
        "set_link" => {
            check_keys(obj, &["op", "url", "selection"], index, op)?;
            let selection = required_selection(obj, index, op)?;
            let url = optional_str(obj, "url", index, op)?;
            Some(set_link(&state.doc, &selection, url))
        }
        "apply_link" => {
            check_keys(obj, &["op", "text", "url", "title", "selection"], index, op)?;
            let selection = required_selection(obj, index, op)?;
            let text = optional_str(obj, "text", index, op)?;
            let url = optional_str(obj, "url", index, op)?;
            let title = optional_str(obj, "title", index, op)?;
            Some(apply_link(&state.doc, &selection, text, url, title))
        }
        "insert_text" => {
            check_keys(obj, &["op", "text", "selection"], index, op)?;
            let selection = required_selection(obj, index, op)?;
            let text = required_str(obj, "text", index, op)?;
            Some(insert_text(&state.doc, &selection, text, EditKind::Other))
        }
        "delete_selection" => {
            check_keys(obj, &["op", "selection"], index, op)?;
            let selection = required_selection(obj, index, op)?;
            Some(delete_selection(&state.doc, &selection, EditKind::Deleting))
        }
        "paste" => {
            check_keys(obj, &["op", "text", "selection"], index, op)?;
            let selection = required_selection(obj, index, op)?;
            let text = required_str(obj, "text", index, op)?;
            Some(paste(&state.doc, &selection, text))
        }
        "set_block_kind" => {
            check_keys(
                obj,
                &[
                    "op",
                    "block",
                    "target",
                    "ordered_start",
                    "task_checked",
                    "code_lang",
                ],
                index,
                op,
            )?;
            let block = required_block(obj, index, op)?;
            let target = parse_block_target(required_str(obj, "target", index, op)?, index, op)?;
            let ordered_start = match obj.get("ordered_start") {
                None | Some(Value::Null) => None,
                Some(value) => Some(parse_u32_value(value, "ordered_start", index, op)?),
            };
            let task_checked = match obj.get("task_checked") {
                None | Some(Value::Null) => None,
                Some(Value::Bool(checked)) => Some(*checked),
                Some(_) => {
                    return Err(invalid_op(
                        index,
                        op,
                        "field `task_checked` must be boolean or null",
                        "task_checked",
                    ));
                }
            };
            let code_lang = optional_str(obj, "code_lang", index, op)?.map(str::to_owned);
            let options = ConvertOptions {
                ordered_start,
                task_checked,
                code_lang,
            };
            let selection = selection_for_block(&state.doc, block);
            Some(set_block_kind_with(
                &state.doc, &selection, None, target, options,
            ))
        }
        "move_block" => {
            check_keys(obj, &["op", "block", "direction"], index, op)?;
            let block = required_block(obj, index, op)?;
            let dir = match required_str(obj, "direction", index, op)? {
                "up" => BlockMove::Up,
                "down" => BlockMove::Down,
                other => {
                    return Err(invalid_op(
                        index,
                        op,
                        format!("unknown direction `{other}` (expected up|down)"),
                        "direction",
                    ));
                }
            };
            let selection = selection_for_block(&state.doc, block);
            Some(move_block(&state.doc, &selection, block, dir))
        }
        "delete_block" => {
            check_keys(obj, &["op", "block"], index, op)?;
            let block = required_block(obj, index, op)?;
            let selection = selection_for_block(&state.doc, block);
            Some(delete_block(&state.doc, block, &selection))
        }
        "edit_source_block" => {
            check_keys(obj, &["op", "block", "text", "offset"], index, op)?;
            let block = required_block(obj, index, op)?;
            let text = required_str(obj, "text", index, op)?;
            let offset = match obj.get("offset") {
                None | Some(Value::Null) => text.len(),
                Some(value) => {
                    let raw = value.as_u64().ok_or_else(|| {
                        invalid_op(
                            index,
                            op,
                            "field `offset` must be a non-negative integer",
                            "offset",
                        )
                    })?;
                    usize::try_from(raw)
                        .map_err(|_| invalid_op(index, op, "offset out of range", "offset"))?
                }
            };
            Some(set_source_block(
                &state.doc,
                block,
                text,
                offset,
                EditKind::Other,
            ))
        }
        "set_code_language" => {
            check_keys(obj, &["op", "block", "lang"], index, op)?;
            let block = required_block(obj, index, op)?;
            let lang = optional_str(obj, "lang", index, op)?;
            let selection = selection_for_block(&state.doc, block);
            Some(set_code_language(&state.doc, block, lang, &selection))
        }
        "set_callout_head" => {
            check_keys(obj, &["op", "block", "kind", "title"], index, op)?;
            let block = required_block(obj, index, op)?;
            let title = optional_str(obj, "title", index, op)?;
            // `kind` 省略 / null = 清除 callout 头（审计 39 Nice 17：批量修文档
            // 不再绕道 paste；后端 `set_callout_head` 本就接受 `None`）。
            let head = match optional_str(obj, "kind", index, op)? {
                None => None,
                Some(kind_raw) => {
                    let kind = CalloutKind::parse(kind_raw).ok_or_else(|| {
                        invalid_op(
                            index,
                            op,
                            format!("unknown callout kind `{kind_raw}` (expected note|tip|important|warning|caution)"),
                            "kind",
                        )
                    })?;
                    Some((kind, title))
                }
            };
            let selection = selection_for_block(&state.doc, block);
            Some(set_callout_head(&state.doc, block, head, &selection))
        }
        "toggle_task" => {
            check_keys(obj, &["op", "block"], index, op)?;
            let block = required_block(obj, index, op)?;
            // 后端 `toggle_task` 一直有、op 集此前无入口（审计 39 Nice 17）；
            // 目标块全树查找（task item 是 list 的子块），选区锚定宿主顶层块。
            let anchor = selection_anchor_for(&state.doc, block, index, op)?;
            let selection = selection_for_block(&state.doc, anchor);
            Some(toggle_task(&state.doc, block, &selection))
        }
        "table_edit" => {
            check_keys(
                obj,
                &["op", "block", "row", "col", "action", "align"],
                index,
                op,
            )?;
            let block = required_block(obj, index, op)?;
            let row = obj.get("row").and_then(Value::as_u64).ok_or_else(|| {
                invalid_op(index, op, "op `table_edit` requires integer `row`", "row")
            })?;
            let col = obj.get("col").and_then(Value::as_u64).ok_or_else(|| {
                invalid_op(index, op, "op `table_edit` requires integer `col`", "col")
            })?;
            let action_raw = required_str(obj, "action", index, op)?;
            let table_edit = if action_raw == "set-align" {
                let align = parse_align(required_str(obj, "align", index, op)?, index, op)?;
                TableEdit::SetAlign(align)
            } else {
                parse_table_action(action_raw, index, op)?
            };
            let selection = selection_for_block(&state.doc, block);
            // 行/列越 usize 时诚实报错,不再用 usize::MAX 静默兜底(审计 39 未编号
            // 项:那是 32 位平台的失真路径,64 位永不触发——两种形状都不该存在)。
            let row = usize::try_from(row)
                .map_err(|_| invalid_op(index, op, "field `row` is out of range", "row"))?;
            let col = usize::try_from(col)
                .map_err(|_| invalid_op(index, op, "field `col` is out of range", "col"))?;
            Some(edit_table(
                &state.doc, block, row, col, table_edit, &selection,
            ))
        }
        other => {
            return Err(CliError::new(
                ErrorCode::InvalidArgument,
                format!("unknown edit op `{other}`"),
            )
            .with_details(json!({ "op_index": index, "op": other })));
        }
    };
    let plan = match plan {
        Some(result) => {
            result.map_err(|error| map_edit_error(error, index, op, state.results.len()))?
        }
        None => {
            let changed = false;
            state.results.push(json!({
                "index": index,
                "op": op,
                "changed": changed,
                "outputs": Value::Object(outputs)
            }));
            return Ok(changed);
        }
    };
    let after_hash = plan.doc_hash;
    state.doc = plan.doc_after;
    let changed = after_hash != before;
    state.last_hash = Some(after_hash);
    state.changed |= changed;
    state.results.push(json!({
        "index": index,
        "op": op,
        "changed": changed,
        "outputs": Value::Object(outputs)
    }));
    Ok(changed)
}

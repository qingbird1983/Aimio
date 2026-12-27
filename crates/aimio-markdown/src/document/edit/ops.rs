use super::*;

/// 在非代码块文本叶/表格单元格光标处插入硬换行 `Break`（段落用）。
pub fn insert_line_break(doc: &RichDoc, selection: &DocSelection) -> Result<EditPlan, EditError> {
    insert_break(doc, selection, true)
}

/// 在表格单元格光标处插入硬换行 `Break`（导出按上下文输出 `<br>`）。
pub fn insert_cell_break(doc: &RichDoc, selection: &DocSelection) -> Result<EditPlan, EditError> {
    insert_break(doc, selection, false)
}

fn insert_break(
    doc: &RichDoc,
    selection: &DocSelection,
    paragraph_only: bool,
) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::Unsupported(
            "hard break requires an editable text leaf".into(),
        ));
    }
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let caret = if selection.is_empty() {
        selection.caret.clone()
    } else {
        let caret = delete_selection_in_work(&mut work, selection)?;
        if work.blocks.is_empty() {
            return Err(EditError::Unsupported(
                "hard break requires an editable text leaf".into(),
            ));
        }
        caret
    };
    validate_pos(&work, &caret)?;
    let is_cell = matches!(caret.path, PlacePath::Cell(_));
    if is_cell != paragraph_only {
        return Err(EditError::Unsupported(if paragraph_only {
            "hard break target is not a paragraph leaf".into()
        } else {
            "cell break target is not a table cell".into()
        }));
    }
    if paragraph_only {
        let kind = leaf_block_ref(&work, &caret)
            .map(|block| block.kind.clone())
            .ok_or_else(|| EditError::InvalidPosition("break target missing".into()))?;
        if !matches!(kind, BlockKind::Paragraph) {
            return Err(EditError::Unsupported(
                "hard break requires a paragraph".into(),
            ));
        }
    }
    let marks = Marks {
        inline: Some(InlineObject::Break { hard: true }),
        ..Marks::default()
    };
    let rich = work
        .text_at_mut(&caret)
        .ok_or_else(|| EditError::InvalidPosition("break target missing".into()))?;
    rich.insert_text(caret.offset, &OBJECT_CHAR.to_string(), marks);
    let after = DocPos {
        offset: caret.offset + OBJECT_CHAR.len_utf8(),
        ..caret
    };
    finish_plan(doc, work, EditKind::Structure, DocSelection::caret(after))
}

/// 给单叶非代码块选区设置/清除行内链接（`url` 为 `None` 或空白时清除；首尾空白外移）。
pub fn set_link(
    doc: &RichDoc,
    selection: &DocSelection,
    url: Option<&str>,
) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(doc, selection)?;
    let (start, end) = doc.ordered_selection(selection);
    if start == end {
        return Err(EditError::EmptySelection);
    }
    if start.block != end.block || start.path != end.path {
        return Err(EditError::Unsupported(
            "link requires a single-leaf selection".into(),
        ));
    }
    let kind = leaf_block_ref(doc, &start)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
    if matches!(kind, BlockKind::CodeBlock { .. }) {
        return Err(EditError::Unsupported(
            "links are not allowed in code blocks".into(),
        ));
    }
    let (trim_start, trim_end) = trim_selection_range(doc, &start, end.offset)?;
    {
        let text = doc
            .text_at(&start)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        let overlapping: Vec<&Run> = text
            .runs
            .iter()
            .filter(|run| run.range.end > trim_start && run.range.start < trim_end)
            .collect();
        if overlapping.is_empty() {
            return Err(EditError::EmptySelection);
        }
        if overlapping.iter().any(|run| run.marks.inline.is_some()) {
            return Err(EditError::Unsupported(
                "link across an inline object".into(),
            ));
        }
    }
    if url.is_some_and(|value| invalid_link_field(value.trim())) {
        return Err(EditError::InvalidText(
            "link url contains invalid characters".into(),
        ));
    }
    let target = url
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(|url| LinkTarget::Inline {
            url: url.to_owned(),
            title: None,
        });
    let mut work = doc.clone();
    let text = work
        .text_at_mut(&start)
        .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
    text.edit_marks(trim_start..trim_end, |marks| {
        marks.link = target.clone();
    });
    finish_plan(doc, work, EditKind::Format, selection.clone())
}

fn clamp_text_offset(text: &str, offset: usize) -> usize {
    let mut at = offset.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn prev_char_start(text: &str, at: usize) -> usize {
    if at == 0 {
        return 0;
    }
    let mut pos = at.min(text.len()) - 1;
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// 光标前一个字符所在文本 run 的 5 位文本样式（不含 link/inline；对象/段首 = plain）。
fn inherited_text_marks(text: &RichText, offset: usize) -> Marks {
    if offset == 0 || text.text.is_empty() {
        return Marks::default();
    }
    let prev = prev_char_start(&text.text, offset);
    let marks = text.marks_at(prev);
    if marks.inline.is_some() {
        Marks::default()
    } else {
        marks.text_style()
    }
}

fn invalid_link_text(text: &str) -> bool {
    text.contains('\n') || text.contains('\r') || text.contains(OBJECT_CHAR)
}

/// 链接 url/title 拒绝换行（审计 27·5）：原样写出会在投影中制造真实换行，
/// 重解析断链且 roundtrip 兜底失效；与 `invalid_link_text` 对文本侧的校验对称。
fn invalid_link_field(value: &str) -> bool {
    value.contains('\n') || value.contains('\r')
}

/// 链接编辑统一入口（非空选区 / 光标在链接内 / 光标处新建链接）。
pub fn apply_link(
    doc: &RichDoc,
    selection: &DocSelection,
    text: Option<&str>,
    url: Option<&str>,
    title: Option<&str>,
) -> Result<EditPlan, EditError> {
    if url.is_some_and(|value| invalid_link_field(value.trim())) {
        return Err(EditError::InvalidText(
            "link url contains invalid characters".into(),
        ));
    }
    if title.is_some_and(|value| invalid_link_field(value.trim())) {
        return Err(EditError::InvalidText(
            "link title contains invalid characters".into(),
        ));
    }
    let url_owned = url
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let title_owned = title
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    if doc.blocks.is_empty() {
        return apply_link_empty_doc(doc, selection, text, url_owned, title_owned);
    }

    validate_selection(doc, selection)?;
    let (start, end) = doc.ordered_selection(selection);

    // 1) 非空选区：单叶、非代码块、不跨行内对象；可改文字、设/改/清链接。
    if start != end {
        return apply_link_range(doc, selection, &start, &end, text, url_owned, title_owned);
    }

    // 2) 空选区：光标在链接 run 内（含起止边界）→ 编辑整段链接。
    let caret = &selection.caret;
    let Some(leaf_text) = doc.text_at(caret) else {
        return Err(EditError::Unsupported("link requires editable text".into()));
    };
    let kind = leaf_block_ref(doc, caret)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
    if matches!(kind, BlockKind::CodeBlock { .. }) {
        return Err(EditError::Unsupported(
            "links are not allowed in code blocks".into(),
        ));
    }
    let link_run = leaf_text.runs.iter().enumerate().find_map(|(index, run)| {
        (run.marks.link.is_some()
            && run.marks.inline.is_none()
            && run.range.start <= caret.offset
            && caret.offset <= run.range.end)
            .then_some(index)
    });
    if let Some(run_index) = link_run {
        return apply_link_caret_run(
            doc,
            caret,
            leaf_text,
            run_index,
            text,
            url_owned,
            title_owned,
        );
    }

    // 3) 空选区且不在链接内：text 非空则插入文字并设链接。
    let Some(new_text) = text.filter(|value| !value.is_empty()) else {
        return Err(EditError::Unsupported("link requires text".into()));
    };
    if invalid_link_text(new_text) {
        return Err(EditError::InvalidText(
            "link text contains invalid characters".into(),
        ));
    }
    let Some(url) = url_owned else {
        return Err(EditError::Unsupported("new link requires url".into()));
    };
    let inherited = inherited_text_marks(leaf_text, caret.offset);
    let mut work = doc.clone();
    let end_caret = insert_text_in_work(&mut work, selection, new_text, &inherited)?;
    let start_offset = end_caret.offset - new_text.len();
    let target = LinkTarget::Inline {
        url,
        title: title_owned,
    };
    {
        let rich = work
            .text_at_mut(&end_caret)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        rich.edit_marks(start_offset..end_caret.offset, |marks| {
            marks.link = Some(target.clone());
        });
    }
    finish_plan(doc, work, EditKind::Format, DocSelection::caret(end_caret))
}

fn apply_link_empty_doc(
    doc: &RichDoc,
    selection: &DocSelection,
    text: Option<&str>,
    url_owned: Option<String>,
    title_owned: Option<String>,
) -> Result<EditPlan, EditError> {
    if selection.anchor != DocPos::start() || selection.caret != DocPos::start() {
        return Err(EditError::InvalidPosition(
            "empty document only accepts sentinel caret".into(),
        ));
    }
    let Some(new_text) = text.filter(|value| !value.is_empty()) else {
        return Err(EditError::Unsupported("new link requires text".into()));
    };
    if invalid_link_text(new_text) {
        return Err(EditError::InvalidText(
            "link text contains invalid characters".into(),
        ));
    }
    let Some(url) = url_owned else {
        return Err(EditError::Unsupported("new link requires url".into()));
    };
    let mut work = doc.clone();
    let end = insert_text_in_work(&mut work, selection, new_text, &Marks::default())?;
    let start = end.offset - new_text.len();
    let target = LinkTarget::Inline {
        url,
        title: title_owned,
    };
    if let Some(rich) = work.text_at_mut(&end) {
        rich.edit_marks(start..end.offset, |marks| {
            marks.link = Some(target.clone());
        });
    }
    finish_plan(doc, work, EditKind::Format, DocSelection::caret(end))
}

#[allow(clippy::too_many_arguments)]
fn apply_link_range(
    doc: &RichDoc,
    selection: &DocSelection,
    start: &DocPos,
    end: &DocPos,
    text: Option<&str>,
    url_owned: Option<String>,
    title_owned: Option<String>,
) -> Result<EditPlan, EditError> {
    if start.block != end.block || start.path != end.path {
        return Err(EditError::Unsupported(
            "link requires a single-leaf selection".into(),
        ));
    }
    let Some(leaf_text) = doc.text_at(start) else {
        return Err(EditError::Unsupported("link requires editable text".into()));
    };
    let kind = leaf_block_ref(doc, start)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
    if matches!(kind, BlockKind::CodeBlock { .. }) {
        return Err(EditError::Unsupported(
            "links are not allowed in code blocks".into(),
        ));
    }
    let (trim_start, trim_end) = trim_selection_range(doc, start, end.offset)?;
    {
        let overlapping: Vec<&Run> = leaf_text
            .runs
            .iter()
            .filter(|run| run.range.end > trim_start && run.range.start < trim_end)
            .collect();
        if overlapping.is_empty() {
            return Err(EditError::EmptySelection);
        }
        if overlapping.iter().any(|run| run.marks.inline.is_some()) {
            return Err(EditError::Unsupported(
                "link across an inline object".into(),
            ));
        }
    }
    let selected = leaf_text.text[trim_start..trim_end].to_owned();
    let replacement = match text {
        Some(value) if value != selected => {
            if value.is_empty() {
                return Err(EditError::Unsupported("link text is empty".into()));
            }
            if invalid_link_text(value) {
                return Err(EditError::InvalidText(
                    "link text contains invalid characters".into(),
                ));
            }
            Some(value.to_owned())
        }
        _ => None,
    };
    let mut work = doc.clone();
    let final_range = {
        let rich = work
            .text_at_mut(start)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        if let Some(new_text) = &replacement {
            let mut base = rich.marks_at(trim_start);
            base.link = None;
            base.inline = None;
            rich.replace_range(trim_start..trim_end, new_text, base);
            trim_start..trim_start + new_text.len()
        } else {
            trim_start..trim_end
        }
    };
    let target_link = url_owned.map(|url| LinkTarget::Inline {
        url,
        title: title_owned,
    });
    {
        let rich = work
            .text_at_mut(start)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        rich.edit_marks(final_range, |marks| {
            marks.link = target_link.clone();
        });
    }
    let selection_after = {
        let rich = work
            .text_at(start)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        let anchor = DocPos {
            offset: clamp_text_offset(&rich.text, selection.anchor.offset),
            ..selection.anchor.clone()
        };
        let caret = DocPos {
            offset: clamp_text_offset(&rich.text, selection.caret.offset),
            ..selection.caret.clone()
        };
        DocSelection::new(anchor, caret)
    };
    finish_plan(doc, work, EditKind::Format, selection_after)
}

#[allow(clippy::too_many_arguments)]
fn apply_link_caret_run(
    doc: &RichDoc,
    caret: &DocPos,
    leaf_text: &RichText,
    run_index: usize,
    text: Option<&str>,
    url_owned: Option<String>,
    title_owned: Option<String>,
) -> Result<EditPlan, EditError> {
    let run_range = leaf_text.runs[run_index].range.clone();
    let existing_text = leaf_text.text[run_range.clone()].to_owned();
    let new_text = match text {
        Some(value) if value != existing_text => {
            if value.is_empty() {
                return Err(EditError::Unsupported("link text is empty".into()));
            }
            if invalid_link_text(value) {
                return Err(EditError::InvalidText(
                    "link text contains invalid characters".into(),
                ));
            }
            value.to_owned()
        }
        _ => existing_text.clone(),
    };
    let mut work = doc.clone();
    let target_link = url_owned.map(|url| LinkTarget::Inline {
        url,
        title: title_owned,
    });
    let target_range = {
        let rich = work
            .text_at_mut(caret)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        let range = if new_text != existing_text {
            let mut base = rich.marks_at(run_range.start);
            base.link = None;
            base.inline = None;
            rich.replace_range(run_range.clone(), &new_text, base);
            run_range.start..run_range.start + new_text.len()
        } else {
            run_range
        };
        rich.edit_marks(range.clone(), |marks| {
            marks.link = target_link.clone();
        });
        range
    };
    let selection_after = {
        let rich = work
            .text_at(caret)
            .ok_or_else(|| EditError::InvalidPosition("link target missing".into()))?;
        let offset = clamp_text_offset(&rich.text, caret.offset).min(target_range.end);
        DocSelection::caret(DocPos {
            offset,
            ..caret.clone()
        })
    };
    finish_plan(doc, work, EditKind::Format, selection_after)
}

/// 粘贴纯文本（W3）：单换行在段内转硬换行、空行分段；代码块保留原始换行；
/// 独立撤销步（`EditKind::Paste` 不合并）。
pub fn paste(doc: &RichDoc, selection: &DocSelection, text: &str) -> Result<EditPlan, EditError> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.is_empty() {
        return Err(EditError::InvalidText("empty text".into()));
    }
    if normalized.contains(OBJECT_CHAR) {
        return Err(EditError::InvalidText("text contains U+FFFC".into()));
    }
    let mut work = doc.clone();
    if !work.blocks.is_empty() {
        validate_selection(&work, selection)?;
    }
    let caret = crate::document::paste::paste_in_work(&mut work, selection, &normalized)?;
    finish_plan(doc, work, EditKind::Paste, DocSelection::caret(caret))
}

/// 切换任务列表项勾选状态（仅 `ListItem { checked: Some(_) }`）。
pub fn toggle_task(
    doc: &RichDoc,
    block_id: BlockId,
    selection: &DocSelection,
) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let block = work
        .find_block_mut(block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    let BlockKind::ListItem {
        checked: Some(flag),
    } = &mut block.kind
    else {
        return Err(EditError::Unsupported(
            "block is not a task list item".into(),
        ));
    };
    *flag = !*flag;
    finish_plan(doc, work, EditKind::Structure, selection.clone())
}

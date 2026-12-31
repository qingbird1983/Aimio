//! 纯函数编辑规则与事务（Phase-10 设计稿 §4.3）。
//!
//! 每个操作接收旧文档与选区，返回 [`EditPlan`]（应用后的完整文档 + 源区间补丁 + 新选区），
//! 不修改入参；所有修改经 `EditPlanner::apply` 落位并产出 `TextEdit`（撤销历史归 `TextDoc`）。
//! 非法位置/字符边界/结构边界在规划阶段拒绝，不产生半成品状态。

use std::fmt;
use std::ops::Range;

use crate::document::export::ExportError;
#[cfg(debug_assertions)]
use crate::document::invariants::check_invariants;
use crate::document::model::*;
use crate::document::mutation::{delete_selection_in_work, insert_text_in_work};
use crate::document::sync::resync_diff;

mod ops;
pub use ops::{apply_link, insert_cell_break, insert_line_break, paste, set_link, toggle_task};

/// 事务种类（决定历史合并：仅连续 Typing / Deleting 合并一步）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditKind {
    Typing,
    Deleting,
    Ime,
    Structure,
    Format,
    Paste,
    ReplaceAll,
    Other,
}

impl EditKind {
    pub fn mergeable(self) -> bool {
        matches!(self, Self::Typing | Self::Deleting)
    }
}

/// 源区间补丁：`source[range]` 替换为 `replacement`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePatch {
    pub range: Range<usize>,
    pub replacement: String,
}

/// 一次编辑规划的结果（应用后完整状态 + 补丁 + 新选区）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPlan {
    pub kind: EditKind,
    pub patches: Vec<SourcePatch>,
    pub selection_after: DocSelection,
    pub doc_after: RichDoc,
    /// `doc_after` 的语义哈希：apply 用它 O(1) 判定「文档是否变化」，
    /// 免去每次按键全文档深比较（审计 27·11；哈希相同才回退深比较兜冲突）。
    /// CLI op 循环同样直接消费它做 changed 判定（审计 39 Nice 16），不再自算。
    pub doc_hash: u64,
}

/// 编辑拒绝原因（事务失败时文档保持不变）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    InvalidPosition(String),
    InvalidRange(String),
    EmptySelection,
    Unsupported(String),
    InvalidText(String),
    Serialize(String),
    Invariant(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPosition(m) => write!(f, "invalid position: {m}"),
            Self::InvalidRange(m) => write!(f, "invalid range: {m}"),
            Self::EmptySelection => f.write_str("selection is empty"),
            Self::Unsupported(m) => write!(f, "unsupported edit: {m}"),
            Self::InvalidText(m) => write!(f, "invalid text: {m}"),
            Self::Serialize(m) => write!(f, "serialize failed: {m}"),
            Self::Invariant(m) => write!(f, "invariant violated: {m}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<ExportError> for EditError {
    fn from(error: ExportError) -> Self {
        Self::Serialize(error.0)
    }
}

/// 可切换的行内样式（链接由 W3 的链接命令处理）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormatMark {
    Bold,
    Italic,
    Delete,
    Highlight,
    Code,
}

// ---------------------------------------------------------------------------
// 校验与几何辅助
// ---------------------------------------------------------------------------

pub(crate) fn validate_pos(doc: &RichDoc, pos: &DocPos) -> Result<(), EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    if doc.top_index(pos.block).is_none() {
        return Err(EditError::InvalidPosition(format!(
            "unknown top-level block id {}",
            pos.block
        )));
    }
    let Some(text) = doc.text_at(pos) else {
        // 源码框块（公式/HTML/frontmatter/定义/raw；可嵌套）的 Text 位置按源字符串校验。
        if let Some(source) = crate::document::source::source_text_at(doc, pos) {
            if pos.offset > source.len() || !source.is_char_boundary(pos.offset) {
                return Err(EditError::InvalidPosition(format!(
                    "source offset {} invalid for length {}",
                    pos.offset,
                    source.len()
                )));
            }
            return Ok(());
        }
        return Err(EditError::InvalidPosition(format!(
            "path {:?} does not resolve to an editable leaf",
            pos.path
        )));
    };
    if pos.offset > text.text.len() || !text.text.is_char_boundary(pos.offset) {
        return Err(EditError::InvalidPosition(format!(
            "offset {} invalid for text length {}",
            pos.offset,
            text.text.len()
        )));
    }
    Ok(())
}

pub(crate) fn validate_selection(doc: &RichDoc, selection: &DocSelection) -> Result<(), EditError> {
    validate_pos(doc, &selection.anchor)?;
    validate_pos(doc, &selection.caret)?;
    Ok(())
}

pub(crate) fn leaf_block_ref<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a Block> {
    let top = doc.find_block(pos.block)?;
    leaf_block_in(top, &pos.path)
}

fn leaf_block_in<'a>(block: &'a Block, path: &PlacePath) -> Option<&'a Block> {
    match path {
        PlacePath::Child(index, rest) => leaf_block_in(block.children.get(*index as usize)?, rest),
        _ => Some(block),
    }
}

fn bump_last_child_index(path: &PlacePath) -> Option<PlacePath> {
    match path {
        PlacePath::Child(index, rest) if matches!(**rest, PlacePath::Text) => {
            Some(PlacePath::Child(index + 1, rest.clone()))
        }
        PlacePath::Child(index, rest) => Some(PlacePath::Child(
            *index,
            Box::new(bump_last_child_index(rest)?),
        )),
        _ => None,
    }
}

fn insert_sibling_after(
    children: &mut Vec<Block>,
    path: &PlacePath,
    new_block: Block,
) -> Result<(), EditError> {
    match path {
        PlacePath::Child(index, rest) if matches!(**rest, PlacePath::Text) => {
            let at = *index as usize;
            if at >= children.len() {
                return Err(EditError::InvalidPosition(
                    "child index out of bounds".into(),
                ));
            }
            children.insert(at + 1, new_block);
            Ok(())
        }
        PlacePath::Child(index, rest) => {
            let child = children
                .get_mut(*index as usize)
                .ok_or_else(|| EditError::InvalidPosition("child index out of bounds".into()))?;
            insert_sibling_after(&mut child.children, rest, new_block)
        }
        _ => Err(EditError::Unsupported(
            "split target is not a nested text leaf".into(),
        )),
    }
}

fn mark_get(marks: &Marks, mark: FormatMark) -> bool {
    match mark {
        FormatMark::Bold => marks.bold,
        FormatMark::Italic => marks.italic,
        FormatMark::Delete => marks.delete,
        FormatMark::Highlight => marks.highlight,
        FormatMark::Code => marks.code,
    }
}

fn mark_set(marks: &mut Marks, mark: FormatMark, value: bool) {
    match mark {
        FormatMark::Bold => marks.bold = value,
        FormatMark::Italic => marks.italic = value,
        FormatMark::Delete => marks.delete = value,
        FormatMark::Highlight => marks.highlight = value,
        FormatMark::Code => marks.code = value,
    }
}

fn trim_selection_range(
    doc: &RichDoc,
    start: &DocPos,
    end: usize,
) -> Result<(usize, usize), EditError> {
    let text = doc
        .text_at(start)
        .ok_or_else(|| EditError::InvalidPosition("format target missing".into()))?;
    let slice = &text.text[start.offset..end];
    let trimmed = slice.trim();
    if trimmed.is_empty() {
        return Err(EditError::Unsupported(
            "selection contains only whitespace".into(),
        ));
    }
    let leading = slice.len() - slice.trim_start().len();
    let trailing = slice.len() - slice.trim_end().len();
    Ok((start.offset + leading, end - trailing))
}

fn validate_selection_after(work: &RichDoc, selection: &DocSelection) -> Result<(), EditError> {
    if work.blocks.is_empty() {
        if selection.anchor != DocPos::start() || selection.caret != DocPos::start() {
            return Err(EditError::InvalidPosition(
                "selection must be sentinel on empty document".into(),
            ));
        }
        Ok(())
    } else {
        validate_selection(work, selection)
    }
}

pub(crate) fn finish_plan(
    old: &RichDoc,
    mut work: RichDoc,
    kind: EditKind,
    selection_after: DocSelection,
) -> Result<EditPlan, EditError> {
    let patches = resync_diff(&mut work, old)?;
    #[cfg(debug_assertions)]
    if let Err(message) = check_invariants(&work) {
        return Err(EditError::Invariant(message));
    }
    validate_selection_after(&work, &selection_after)?;
    Ok(EditPlan {
        doc_hash: work.semantic_hash(),
        kind,
        patches,
        selection_after,
        doc_after: work,
    })
}

// ---------------------------------------------------------------------------
// 公开纯函数操作
// ---------------------------------------------------------------------------

/// 在选区处插入文本（有选区先删除选区；空文档自动建段落块）。
pub fn insert_text(
    doc: &RichDoc,
    selection: &DocSelection,
    text: &str,
    kind: EditKind,
) -> Result<EditPlan, EditError> {
    insert_text_styled(doc, selection, text, kind, None)
}

/// 同 [`insert_text`]，新文本写入指定的文本样式（`None` = 无样式）；链接/行内对象位忽略。
pub fn insert_text_styled(
    doc: &RichDoc,
    selection: &DocSelection,
    text: &str,
    kind: EditKind,
    marks: Option<&Marks>,
) -> Result<EditPlan, EditError> {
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
    let marks = marks.map(Marks::text_style).unwrap_or_default();
    let caret = insert_text_in_work(&mut work, selection, &normalized, &marks)?;
    finish_plan(doc, work, kind, DocSelection::caret(caret))
}

/// 删除选区文本；同叶/同表跨格/顶层文本块跨块（并入首块）支持。
pub fn delete_selection(
    doc: &RichDoc,
    selection: &DocSelection,
    kind: EditKind,
) -> Result<EditPlan, EditError> {
    let mut work = doc.clone();
    let caret = delete_selection_in_work(&mut work, selection)?;
    finish_plan(doc, work, kind, DocSelection::caret(caret))
}

/// 空文档回车/拆分的共享建段：两个空段落（占位、无投影），返回 (首段, 次段)。
pub(crate) fn empty_doc_two_paragraphs(work: &mut RichDoc) -> (BlockId, BlockId) {
    let first = work.alloc_id();
    let mut first_block = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
    first_block.id = first;
    let second = work.alloc_id();
    let mut second_block = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
    second_block.id = second;
    work.blocks.push(first_block);
    work.blocks.push(second_block);
    (first, second)
}

/// 在段落/标题块内部或段尾拆分（`at.offset` 须在文本中间或段尾；空段允许 0）；
/// 新块同级插在其后（标题拆出的新块/段尾新块恒为段落）。
pub fn split_block(doc: &RichDoc, at: &DocPos) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        if at != &DocPos::start() {
            return Err(EditError::InvalidPosition(
                "empty document only accepts sentinel caret".into(),
            ));
        }
        // 空文档虚拟空段回车：建两个空段落（占位、无投影），光标落第二段。
        let mut work = doc.clone();
        let (_, second) = empty_doc_two_paragraphs(&mut work);
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(DocPos {
                block: second,
                path: PlacePath::Text,
                offset: 0,
            }),
        );
    }
    validate_pos(doc, at)?;
    let mut work = doc.clone();
    let caret = split_block_in_work(&mut work, at)?;
    finish_plan(doc, work, EditKind::Structure, DocSelection::caret(caret))
}

/// 在既有文档（非空）的工作副本上执行段落/标题拆分，返回新选区 caret。
pub(crate) fn split_block_in_work(work: &mut RichDoc, at: &DocPos) -> Result<DocPos, EditError> {
    validate_pos(work, at)?;
    // 只有段落/标题可拆分；其余块种类（含表格/代码）统一拒绝。
    let kind = leaf_block_ref(work, at)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("split target missing".into()))?;
    if !matches!(kind, BlockKind::Paragraph | BlockKind::Heading { .. }) {
        return Err(EditError::Unsupported(
            "only paragraph/heading blocks can be split".into(),
        ));
    }
    let len = work.text_at(at).map(|text| text.text.len()).unwrap_or(0);
    if at.offset > len {
        return Err(EditError::InvalidRange(
            "split offset must lie inside or at the end of a non-empty text block".into(),
        ));
    }
    if len > 0 && at.offset == 0 {
        // 顶层段首拆分 = 上方插空段、光标落空段首（审计 27·16，与通用编辑器
        // 一致——此前「按了没反应」的观感等同数据丢失类故障）；嵌套路径维持
        // 拒绝（列表/引用内的段首回车由各自专项处理）。
        if at.path == PlacePath::Text {
            let top_index = work
                .top_index(at.block)
                .ok_or_else(|| EditError::InvalidPosition("split target missing".into()))?;
            let new_id = work.alloc_id();
            let mut blank = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
            blank.id = new_id;
            work.blocks.insert(top_index, blank);
            return Ok(DocPos {
                block: new_id,
                path: PlacePath::Text,
                offset: 0,
            });
        }
        return Err(EditError::InvalidRange(
            "split offset must lie inside or at the end of a non-empty text block".into(),
        ));
    }
    // 嵌套段落暂不拆空尾段（列表项内空段落无投影表示，列表续行留后续/列表专项）。
    if at.path != PlacePath::Text && at.offset == len {
        return Err(EditError::Unsupported(
            "tail split inside nested block".into(),
        ));
    }
    let tail = {
        let text = work
            .text_at_mut(at)
            .ok_or_else(|| EditError::InvalidPosition("split target missing".into()))?;
        let mut tail = text.split_off(at.offset);
        tail.trim_edge_breaks();
        text.trim_edge_breaks();
        tail
    };
    let new_kind = BlockKind::Paragraph;
    let new_id = work.alloc_id();
    let mut new_block = Block::new(new_kind, tail, Vec::new());
    new_block.id = new_id;
    if at.path == PlacePath::Text {
        let top_index = work
            .top_index(at.block)
            .ok_or_else(|| EditError::InvalidPosition("split target missing".into()))?;
        work.blocks.insert(top_index + 1, new_block);
        Ok(DocPos {
            block: new_id,
            path: PlacePath::Text,
            offset: 0,
        })
    } else {
        let top_index = work
            .top_index(at.block)
            .ok_or_else(|| EditError::InvalidPosition("split target missing".into()))?;
        let children = &mut work.blocks[top_index].children;
        insert_sibling_after(children, &at.path, new_block)?;
        let path = bump_last_child_index(&at.path)
            .ok_or_else(|| EditError::Unsupported("split path is not nested text".into()))?;
        Ok(DocPos {
            block: at.block,
            path,
            offset: 0,
        })
    }
}

/// 切换选区行内样式（跨可编辑叶按叶应用，跳过代码块与行内对象；混合归一全开/全关）。
pub fn toggle_format(
    doc: &RichDoc,
    selection: &DocSelection,
    mark: FormatMark,
) -> Result<EditPlan, EditError> {
    use std::cmp::Ordering;

    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(doc, selection)?;
    let (start, end) = doc.ordered_selection(selection);
    if start == end {
        return Err(EditError::EmptySelection);
    }
    let single_leaf = start.block == end.block && start.path == end.path;
    let mut targets: Vec<(DocPos, usize, usize)> = Vec::new();
    for (leaf_start, leaf_end) in doc.editable_leaves() {
        if doc.cmp_pos(&leaf_end, &start) != Ordering::Greater
            || doc.cmp_pos(&leaf_start, &end) != Ordering::Less
        {
            continue;
        }
        let Some(text) = doc.text_at(&leaf_start) else {
            continue;
        };
        let kind = leaf_block_ref(doc, &leaf_start)
            .map(|block| block.kind.clone())
            .ok_or_else(|| EditError::InvalidPosition("format target missing".into()))?;
        if matches!(kind, BlockKind::CodeBlock { .. }) {
            continue;
        }
        let len = text.text.len();
        let from = if start.block == leaf_start.block && start.path == leaf_start.path {
            start.offset.min(len)
        } else {
            0
        };
        let to = if end.block == leaf_start.block && end.path == leaf_start.path {
            end.offset.min(len)
        } else {
            len
        };
        if from >= to {
            continue;
        }
        // 样式范围两端空白外移（Markdown 强调定界符不能贴着空白）。
        let slice = &text.text[from..to];
        let trimmed = slice.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lead = slice.len() - slice.trim_start().len();
        let trail = slice.len() - slice.trim_end().len();
        let ts = from + lead;
        let te = to - trail;
        if mark == FormatMark::Code && slice.contains('\n') {
            return Err(EditError::Unsupported(
                "code mark requires single-line text".into(),
            ));
        }
        let overlapping: Vec<&Run> = text
            .runs
            .iter()
            .filter(|run| run.range.end > ts && run.range.start < te)
            .collect();
        if overlapping.is_empty() {
            continue;
        }
        // 单叶选区跨行内对象保持既有拒绝（不改链接/对象周边语义）；跨叶跳过对象 run。
        if single_leaf && overlapping.iter().any(|run| run.marks.inline.is_some()) {
            return Err(EditError::Unsupported(
                "format across an inline object".into(),
            ));
        }
        if overlapping.iter().all(|run| run.marks.inline.is_some()) {
            continue;
        }
        targets.push((leaf_start, ts, te));
    }
    if targets.is_empty() {
        let message = if single_leaf {
            "selection contains only whitespace or non-formattable runs"
        } else {
            "selection has no formattable text"
        };
        return Err(EditError::Unsupported(message.into()));
    }
    let mut all_true = true;
    for (leaf_start, ts, te) in &targets {
        let text = doc
            .text_at(leaf_start)
            .ok_or_else(|| EditError::InvalidPosition("format target missing".into()))?;
        for run in text.runs.iter().filter(|run| {
            run.marks.inline.is_none() && run.range.end > *ts && run.range.start < *te
        }) {
            if !mark_get(&run.marks, mark) {
                all_true = false;
            }
        }
    }
    let mut work = doc.clone();
    for (leaf_start, ts, te) in &targets {
        let text = work
            .text_at_mut(leaf_start)
            .ok_or_else(|| EditError::InvalidPosition("format target missing".into()))?;
        text.edit_text_marks(*ts..*te, |marks| mark_set(marks, mark, !all_true));
    }
    finish_plan(doc, work, EditKind::Format, selection.clone())
}

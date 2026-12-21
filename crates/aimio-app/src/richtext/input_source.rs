//! 编辑页公式/图表源码框文本输入与删除：仅 MathBlock 与 Mermaid 代码块保留源码框编辑；
//! 通过 `RichEditor::edit_source_block` 事务更新块源文本（可撤销），不涉及自造排版。

use aimio_markdown::query;
use aimio_richtext::{BlockId, BlockKind, EditKind, PlacePath};

use crate::app::App;

use super::command::with_editor;

struct SourceCtx {
    block: BlockId,
    text: String,
    caret: usize,
    selection: Option<(usize, usize)>,
}

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
}

/// 当前光标是否位于可编辑的公式/图表源码框（含源码框选择范围校验）。
fn source_ctx(app: &App) -> Option<SourceCtx> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let caret = &editor.selection.caret;
    if caret.path != PlacePath::Text {
        return None;
    }
    let block = query::caret::resolve_block(&editor.doc, caret)?;
    let text = match &block.kind {
        BlockKind::MathBlock { tex } => tex.clone(),
        BlockKind::CodeBlock { lang } if is_mermaid(lang.as_deref()) => block.text.text.clone(),
        BlockKind::Frontmatter { raw } | BlockKind::HtmlBlock { raw } | BlockKind::Raw { raw } => {
            raw.clone()
        }
        _ => return None,
    };
    let len = text.len();
    let caret_offset = caret.offset.min(len);
    let selection = if editor.selection.is_empty() {
        None
    } else {
        let (start, end) = editor.doc.ordered_selection(&editor.selection);
        if start.block == caret.block
            && end.block == caret.block
            && start.path == caret.path
            && end.path == caret.path
        {
            let lo = start.offset.min(len);
            let hi = end.offset.min(len);
            Some((lo.min(hi), lo.max(hi)))
        } else {
            None
        }
    };
    Some(SourceCtx {
        block: block.id,
        text,
        caret: caret_offset,
        selection,
    })
}

pub(crate) fn caret_in_source(app: &App) -> bool {
    source_ctx(app).is_some()
}

fn source_apply(app: &mut App, block: BlockId, text: &str, caret: usize, kind: EditKind) -> bool {
    let ok = with_editor(app, |editor| {
        editor.edit_source_block(block, text, caret, kind).is_ok()
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

pub(crate) fn normalize_newlines(raw: &str) -> String {
    if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.to_owned()
    }
}

pub(crate) fn source_insert(app: &mut App, raw: &str, kind: EditKind) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    let text = normalize_newlines(raw);
    let (lo, hi) = ctx.selection.unwrap_or((ctx.caret, ctx.caret));
    let lo = lo.min(ctx.text.len());
    let hi = hi.min(ctx.text.len()).max(lo);
    if !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
        return false;
    }
    let mut next = String::with_capacity(ctx.text.len() + text.len());
    next.push_str(&ctx.text[..lo]);
    next.push_str(&text);
    next.push_str(&ctx.text[hi..]);
    source_apply(app, ctx.block, &next, lo + text.len(), kind)
}

pub(crate) fn source_backspace(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return source_apply(app, ctx.block, &next, lo, EditKind::Deleting);
    }
    if ctx.caret == 0 {
        return false;
    }
    let mut prev = ctx.caret - 1;
    while prev > 0 && !ctx.text.is_char_boundary(prev) {
        prev -= 1;
    }
    let mut next = ctx.text.clone();
    next.replace_range(prev..ctx.caret, "");
    source_apply(app, ctx.block, &next, prev, EditKind::Deleting)
}

pub(crate) fn source_delete(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return source_apply(app, ctx.block, &next, lo, EditKind::Deleting);
    }
    if ctx.caret >= ctx.text.len() {
        return false;
    }
    let mut next = ctx.caret + 1;
    while next < ctx.text.len() && !ctx.text.is_char_boundary(next) {
        next += 1;
    }
    let mut text = ctx.text.clone();
    text.replace_range(ctx.caret..next, "");
    source_apply(app, ctx.block, &text, ctx.caret, EditKind::Deleting)
}

/// 剪切源码框内选区（命中则返回 Some(结果)；未命中返回 None 回落普通路径）。
pub(crate) fn source_cut_selection(app: &mut App) -> Option<bool> {
    let ctx = source_ctx(app)?;
    let (lo, hi) = ctx.selection?;
    if lo >= hi {
        return None;
    }
    let mut next = ctx.text.clone();
    next.replace_range(lo..hi, "");
    Some(source_apply(app, ctx.block, &next, lo, EditKind::Deleting))
}

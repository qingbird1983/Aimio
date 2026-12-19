//! 富编辑页源码框（公式/HTML/图片/frontmatter 展开）文本输入与删除。

use aimio_richtext::{BlockId, EditKind};

use crate::app::App;

use super::command::with_editor;
use super::geometry;

struct SourceCtx {
    /// 源码框块自身 id（嵌套块也可按自己的 id 定位）。
    block: BlockId,
    text: String,
    caret: usize,
    selection: Option<(usize, usize)>,
}

fn source_ctx(app: &App) -> Option<SourceCtx> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    let block = state.blocks.get(index)?;
    if !block.kind.is_source() {
        return None;
    }
    let caret = editor.selection.caret.offset.min(block.text.len());
    let selection = if editor.selection.is_empty() {
        None
    } else {
        let (start, end) = editor.doc.ordered_selection(&editor.selection);
        if start.block == block.id
            && end.block == block.id
            && start.path == block.path
            && end.path == block.path
        {
            let lo = start.offset.min(block.text.len());
            let hi = end.offset.min(block.text.len());
            Some((lo.min(hi), lo.max(hi)))
        } else {
            None
        }
    };
    Some(SourceCtx {
        block: block.own_id,
        text: block.text.clone(),
        caret,
        selection,
    })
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

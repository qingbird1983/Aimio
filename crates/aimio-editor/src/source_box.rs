//! 编辑页源码框文本输入与删除的纯计算（公式/Mermaid/HTML/frontmatter/Raw/Definition 等源块）；
//! 更新经 `RichEditor::edit_source_block` 事务（App 负责执行）。

use aimio_markdown::document::{BlockId, BlockKind, PlacePath, RichEditor};
use aimio_markdown::query;

/// 当前光标所在的源码框上下文（块 id、源文本、光标与选区字节范围）。
pub struct SourceContext {
    pub block: BlockId,
    pub text: String,
    pub caret: usize,
    pub selection: Option<(usize, usize)>,
}

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
}

/// 解析当前光标是否位于可编辑的公式/图表源码框（含源码框选择范围校验）。
pub fn source_context(editor: &RichEditor) -> Option<SourceContext> {
    let selection = editor.doc_selection();
    let caret = &selection.caret;
    if caret.path != PlacePath::Text {
        return None;
    }
    let block = query::caret::resolve_block(&editor.doc, caret)?;
    let text = match &block.kind {
        BlockKind::Image { source } => source.clone(),
        BlockKind::CodeBlock { lang } if is_mermaid(lang.as_deref()) => block.text.text.clone(),
        BlockKind::Frontmatter { raw }
        | BlockKind::HtmlBlock { raw }
        | BlockKind::Raw { raw }
        | BlockKind::Definition { raw } => raw.clone(),
        _ => return None,
    };
    let len = text.len();
    let caret_offset = caret.offset.min(len);
    let selection = if selection.is_empty() {
        None
    } else {
        let (start, end) = editor.doc.ordered_selection(&selection);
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
    Some(SourceContext {
        block: block.id,
        text,
        caret: caret_offset,
        selection,
    })
}

/// 统一换行：`\r\n` / `\r` → `\n`。
pub fn normalize_newlines(raw: &str) -> String {
    if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.to_owned()
    }
}

/// 在源码框内插入文本（替换选区或光标处），返回新源文本与新光标。
pub fn source_insert(ctx: &SourceContext, raw: &str) -> Option<(String, usize)> {
    let text = normalize_newlines(raw);
    let (lo, hi) = ctx.selection.unwrap_or((ctx.caret, ctx.caret));
    let lo = lo.min(ctx.text.len());
    let hi = hi.min(ctx.text.len()).max(lo);
    if !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
        return None;
    }
    let mut next = String::with_capacity(ctx.text.len() + text.len());
    next.push_str(&ctx.text[..lo]);
    next.push_str(&text);
    next.push_str(&ctx.text[hi..]);
    Some((next, lo + text.len()))
}

/// 源码框内退格：有选区删选区，否则删光标前一个字符（按 UTF-8 边界）。
pub fn source_backspace(ctx: &SourceContext) -> Option<(String, usize)> {
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        // 与 `source_insert` 同款边界校验（审计 43·22）：调用方传入的偏移
        // 必须落在字符边界，越界/半字符直接拒绝而非 panic。
        if !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
            return None;
        }
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return Some((next, lo));
    }
    if ctx.caret == 0 || !ctx.text.is_char_boundary(ctx.caret) {
        return None;
    }
    let mut prev = ctx.caret - 1;
    while prev > 0 && !ctx.text.is_char_boundary(prev) {
        prev -= 1;
    }
    let mut next = ctx.text.clone();
    next.replace_range(prev..ctx.caret, "");
    Some((next, prev))
}

/// 源码框内删除键：有选区删选区，否则删光标后一个字符（按 UTF-8 边界）。
pub fn source_delete(ctx: &SourceContext) -> Option<(String, usize)> {
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        if !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
            return None;
        }
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return Some((next, lo));
    }
    if ctx.caret >= ctx.text.len() || !ctx.text.is_char_boundary(ctx.caret) {
        return None;
    }
    let mut next = ctx.caret + 1;
    while next < ctx.text.len() && !ctx.text.is_char_boundary(next) {
        next += 1;
    }
    let mut text = ctx.text.clone();
    text.replace_range(ctx.caret..next, "");
    Some((text, ctx.caret))
}

/// 源码框内剪切选区：无选区返回 None（交普通剪贴板路径处理）。
pub fn source_cut_selection(ctx: &SourceContext) -> Option<(String, usize)> {
    let (lo, hi) = ctx.selection?;
    if lo >= hi || !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
        return None;
    }
    let mut next = ctx.text.clone();
    next.replace_range(lo..hi, "");
    Some((next, lo))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(text: &str, caret: usize, selection: Option<(usize, usize)>) -> SourceContext {
        SourceContext {
            block: 0,
            text: text.to_owned(),
            caret,
            selection,
        }
    }

    #[test]
    fn normalize_newlines_unifies_crlf_and_cr() {
        assert_eq!(normalize_newlines("a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!(normalize_newlines("plain"), "plain");
    }

    #[test]
    fn insert_backspace_delete_and_cut_respect_char_boundaries() {
        let base = ctx("中文abc", 6, None);
        let (text, caret) = source_insert(&base, "X").unwrap();
        assert_eq!(text, "中文Xabc");
        assert_eq!(caret, 7);

        let (text, caret) = source_insert(&ctx("abc", 0, Some((0, 2))), "XY").unwrap();
        assert_eq!(text, "XYc");
        assert_eq!(caret, 2);

        let (text, caret) = source_backspace(&ctx("中文", 6, None)).unwrap();
        assert_eq!(text, "中");
        assert_eq!(caret, 3);
        assert!(source_backspace(&ctx("a", 0, None)).is_none());

        let (text, caret) = source_delete(&ctx("中文", 0, None)).unwrap();
        assert_eq!(text, "文");
        assert_eq!(caret, 0);
        assert!(source_delete(&ctx("a", 1, None)).is_none());

        let cut = source_cut_selection(&ctx("abcdef", 0, Some((1, 4)))).unwrap();
        assert_eq!(cut, ("aef".to_owned(), 1));
        assert!(source_cut_selection(&ctx("abc", 0, None)).is_none());
    }
}

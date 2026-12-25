//! HTML 容器定位（Phase-22 统一媒体域）：HTML 块 raw 与行内 RawHtml run 的图序定位 / 写回。
//! 行内 `<a><img></a>` 可能被拆成 `<a>` / `<img>` / `</a>` 多个 run，需按 run 序列配对。

use crate::document::edit::EditError;
use crate::document::image_link_html as html_link;
use crate::document::model::*;

/// HTML 顶层块的 raw（`Pos.offset` 占位 0；图序由 `index` 携带）。
pub(super) fn block_raw<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a str> {
    if !matches!(pos.path, PlacePath::Text) {
        return None;
    }
    match &doc.find_block(pos.block)?.kind {
        BlockKind::HtmlBlock { raw } => Some(raw.as_str()),
        _ => None,
    }
}

pub(super) fn replace_block_raw(
    work: &mut RichDoc,
    block: BlockId,
    raw: String,
) -> Result<(), EditError> {
    if let Some(target) = work.find_block_mut(block)
        && let BlockKind::HtmlBlock { raw: field } = &mut target.kind
    {
        *field = raw;
        return Ok(());
    }
    Err(EditError::Unsupported("html block target missing".into()))
}

/// 行内 `InlineObject::RawHtml` run（`Pos.offset` 为 run 起点）：返回 raw。
pub(super) fn inline_raw<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a str> {
    let text = doc.text_at(pos)?;
    let run = text.runs.iter().find(|run| {
        matches!(run.marks.inline, Some(InlineObject::RawHtml { .. }))
            && run.range.start <= pos.offset
            && pos.offset < run.range.end
    })?;
    raw_html_of(run)
}

fn raw_html_run_index(text: &RichText, pos: &DocPos) -> Option<usize> {
    text.runs.iter().position(|run| {
        matches!(run.marks.inline, Some(InlineObject::RawHtml { .. }))
            && run.range.start <= pos.offset
            && pos.offset < run.range.end
    })
}

fn raw_html_of(run: &Run) -> Option<&str> {
    match &run.marks.inline {
        Some(InlineObject::RawHtml { raw }) => Some(raw.as_str()),
        _ => None,
    }
}

fn set_run_raw(text: &mut RichText, index: usize, raw: String) -> Result<(), EditError> {
    let Some(run) = text.runs.get_mut(index) else {
        return Err(EditError::InvalidPosition("inline html run missing".into()));
    };
    match &mut run.marks.inline {
        Some(InlineObject::RawHtml { raw: field }) => {
            *field = raw;
            Ok(())
        }
        _ => Err(EditError::Unsupported("inline run is not raw html".into())),
    }
}

/// 单个 RawHtml run 内的 `<a>` 开 / 闭标签事件（`true` = 开标签）。
fn anchor_events(raw: &str) -> Vec<bool> {
    let bytes = raw.as_bytes();
    let mut events = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = raw[i..].find('<') else {
            break;
        };
        let start = i + rel;
        let mut end = start + 1;
        let mut quote = 0u8;
        let mut found = false;
        while end < bytes.len() {
            let byte = bytes[end];
            if quote != 0 {
                if byte == quote {
                    quote = 0;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = byte;
            } else if byte == b'>' {
                end += 1;
                found = true;
                break;
            }
            end += 1;
        }
        if !found {
            break;
        }
        let inner = raw[start + 1..end - 1].trim_start();
        let closing = inner.starts_with('/');
        let name_part = if closing {
            inner[1..].trim_start()
        } else {
            inner
        };
        let name_end = name_part
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .unwrap_or(name_part.len());
        if name_part[..name_end].eq_ignore_ascii_case("a") {
            events.push(!closing);
        }
        i = end;
    }
    events
}

/// 扫描 run 序列，返回包裹目标 `<img>` run 的开 / 闭 `<a>` run 下标。
fn inline_anchor_runs(text: &RichText, target: usize) -> (Option<usize>, Option<usize>) {
    let mut stack: Vec<usize> = Vec::new();
    let mut open = None;
    let mut close = None;
    for (ri, run) in text.runs.iter().enumerate() {
        let Some(raw) = raw_html_of(run) else {
            continue;
        };
        if ri == target {
            open = stack.last().copied();
        }
        for is_open in anchor_events(raw) {
            if is_open {
                stack.push(ri);
            } else {
                let popped = stack.pop();
                if ri > target && close.is_none() && popped == open && open.is_some() {
                    close = Some(ri);
                }
            }
        }
    }
    (open, close)
}

/// 读取行内 HTML 图片的（alt，外层 href）；非 RawHtml 位置返回 `None`。
pub(super) fn inline_context(
    doc: &RichDoc,
    pos: &DocPos,
    index: u32,
) -> Result<Option<(String, String)>, EditError> {
    let Some(raw) = inline_raw(doc, pos) else {
        return Ok(None);
    };
    let (name, own_url) = html_link::info(raw, index as usize, false)
        .ok_or_else(|| EditError::Unsupported("html image target missing".into()))?;
    let url = match own_url {
        Some(url) => url,
        None => {
            let text = doc
                .text_at(pos)
                .ok_or_else(|| EditError::Unsupported("image target has no text".into()))?;
            let target = raw_html_run_index(text, pos)
                .ok_or_else(|| EditError::InvalidPosition("inline html run missing".into()))?;
            let open = inline_anchor_runs(text, target)
                .0
                .ok_or_else(|| EditError::Unsupported("image has no link".into()))?;
            let anchor_raw = raw_html_of(&text.runs[open])
                .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?;
            html_link::anchor_href(anchor_raw)
                .ok_or_else(|| EditError::Unsupported("image has no link".into()))?
        }
    };
    Ok(Some((name, url)))
}

/// 写回行内 HTML 图片的 alt 与外层链接；返回目标 run 的起始偏移（caret 落点）。
pub(super) fn set_inline_link(
    work: &mut RichDoc,
    pos: &DocPos,
    index: u32,
    alt: Option<&str>,
    url: &str,
) -> Result<usize, EditError> {
    let (target, raw, own_anchor, open) = {
        let text = work
            .text_at(pos)
            .ok_or_else(|| EditError::InvalidPosition("inline html target missing".into()))?;
        let target = raw_html_run_index(text, pos)
            .ok_or_else(|| EditError::InvalidPosition("inline html run missing".into()))?;
        let raw = raw_html_of(&text.runs[target])
            .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?
            .to_owned();
        let own_anchor = html_link::image_has_anchor(&raw, index as usize, false);
        let open = if own_anchor {
            None
        } else {
            inline_anchor_runs(text, target).0
        };
        (target, raw, own_anchor, open)
    };
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("inline html target missing".into()))?;
    let start = text.runs[target].range.start;
    if own_anchor {
        let next = html_link::edit(
            &raw,
            index as usize,
            false,
            alt,
            html_link::LinkChange::Set(url),
        )?;
        set_run_raw(text, target, next)?;
    } else if let Some(open_run) = open {
        if alt.is_some() {
            let next = html_link::edit(
                &raw,
                index as usize,
                false,
                alt,
                html_link::LinkChange::Keep,
            )?;
            set_run_raw(text, target, next)?;
        }
        let anchor_raw = raw_html_of(&text.runs[open_run])
            .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?
            .to_owned();
        let next_anchor = html_link::set_anchor_href(&anchor_raw, url)?;
        set_run_raw(text, open_run, next_anchor)?;
    } else {
        let next = html_link::edit(
            &raw,
            index as usize,
            false,
            alt,
            html_link::LinkChange::Set(url),
        )?;
        set_run_raw(text, target, next)?;
    }
    Ok(start)
}

/// 移除行内 HTML 图片的外层链接（清空包裹它的 `<a>` / `</a>` run 内容）。
pub(super) fn remove_inline_link(
    work: &mut RichDoc,
    pos: &DocPos,
    index: u32,
) -> Result<usize, EditError> {
    let (target, raw, own_anchor, anchors) = {
        let text = work
            .text_at(pos)
            .ok_or_else(|| EditError::InvalidPosition("inline html target missing".into()))?;
        let target = raw_html_run_index(text, pos)
            .ok_or_else(|| EditError::InvalidPosition("inline html run missing".into()))?;
        let raw = raw_html_of(&text.runs[target])
            .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?
            .to_owned();
        let own_anchor = html_link::image_has_anchor(&raw, index as usize, false);
        let anchors = if own_anchor {
            (None, None)
        } else {
            inline_anchor_runs(text, target)
        };
        (target, raw, own_anchor, anchors)
    };
    let (open, close) = anchors;
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("inline html target missing".into()))?;
    let start = text.runs[target].range.start;
    if own_anchor {
        let next = html_link::edit(
            &raw,
            index as usize,
            false,
            None,
            html_link::LinkChange::Remove,
        )?;
        set_run_raw(text, target, next)?;
    } else if let Some(open_run) = open {
        let anchor_raw = raw_html_of(&text.runs[open_run])
            .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?
            .to_owned();
        set_run_raw(text, open_run, html_link::remove_anchor_tag(&anchor_raw)?)?;
        if let Some(close_run) = close {
            let close_raw = raw_html_of(&text.runs[close_run])
                .ok_or_else(|| EditError::Unsupported("inline run is not raw html".into()))?
                .to_owned();
            set_run_raw(text, close_run, html_link::remove_anchor_tag(&close_raw)?)?;
        }
    } else {
        return Err(EditError::Unsupported("image has no link".into()));
    }
    Ok(start)
}

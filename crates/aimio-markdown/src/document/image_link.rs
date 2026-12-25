//! 链接图片 / 徽标的外层链接读取与写回（Phase-22）：只改目标图片对象 run 的
//! `marks.link` 与 `alt`，不动同段其它徽标与图片本体。

use std::ops::Range;

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_pos};
use crate::document::image_link_html as html_link;
use crate::document::image_link_runs as runs;
use crate::document::meta::{doc_meta, normalize_label};
use crate::document::model::*;

/// 链接图片 / 徽标的浮层预填字段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageLinkContext {
    /// 图片 alt（面板「链接名称」）。
    pub name: String,
    /// 外层链接解析后的 URL（Inline 或 Ref 定义）。
    pub url: String,
    /// 外层链接 title（面板不暴露，写回时保留）。
    pub title: Option<String>,
    /// 引用式链接标识（应用时转为内联）。
    pub ref_target: Option<String>,
}

fn object_run_at(text: &RichText, offset: usize) -> Option<Range<usize>> {
    text.runs.iter().find_map(|run| {
        let hit = matches!(
            run.marks.inline,
            Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
        ) && run.range.start <= offset
            && offset < run.range.end;
        hit.then(|| run.range.clone())
    })
}

fn image_alt(object: &InlineObject) -> Option<&str> {
    match object {
        InlineObject::Image { alt, .. } | InlineObject::ImageRef { alt, .. } => Some(alt),
        _ => None,
    }
}

fn set_image_alt(object: &mut InlineObject, name: &str) {
    match object {
        InlineObject::Image { alt, .. } | InlineObject::ImageRef { alt, .. } => {
            *alt = name.to_owned();
        }
        _ => {}
    }
}

fn target_pos(doc: &RichDoc, pos: &DocPos) -> Result<(Range<usize>, String), EditError> {
    let text = doc
        .text_at(pos)
        .ok_or_else(|| EditError::Unsupported("image target has no text".into()))?;
    let range = object_run_at(text, pos.offset)
        .ok_or_else(|| EditError::Unsupported("caret is not on an image object".into()))?;
    let alt = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .and_then(|run| run.marks.inline.as_ref())
        .and_then(image_alt)
        .ok_or_else(|| EditError::Unsupported("inline object is not an image".into()))?
        .to_owned();
    Ok((range, alt))
}

/// 读取图片对象的外层链接（`marks.link`）；引用式链接按文档定义解析为 URL。
pub fn image_link_context(doc: &RichDoc, pos: &DocPos) -> Result<ImageLinkContext, EditError> {
    image_link_context_at(doc, pos, 0)
}

/// 同 [`image_link_context`]，并指定 HTML 容器内图序（HTML 块 / RawHtml run 第 `index` 张图）。
pub fn image_link_context_at(
    doc: &RichDoc,
    pos: &DocPos,
    index: u32,
) -> Result<ImageLinkContext, EditError> {
    validate_pos(doc, pos)?;
    if let Some(raw) = runs::block_raw(doc, pos) {
        let (name, url) = html_link::info(raw, index as usize, false)
            .ok_or_else(|| EditError::Unsupported("html image target missing".into()))?;
        let url = url.ok_or_else(|| EditError::Unsupported("image has no link".into()))?;
        return Ok(ImageLinkContext {
            name,
            url,
            title: None,
            ref_target: None,
        });
    }
    if let Some((name, url)) = runs::inline_context(doc, pos, index)? {
        return Ok(ImageLinkContext {
            name,
            url,
            title: None,
            ref_target: None,
        });
    }
    let (range, name) = target_pos(doc, pos)?;
    let text = doc
        .text_at(pos)
        .ok_or_else(|| EditError::Unsupported("image target has no text".into()))?;
    let link = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .and_then(|run| run.marks.link.clone())
        .ok_or_else(|| EditError::Unsupported("image has no link".into()))?;
    match link {
        LinkTarget::Inline { url, title } => Ok(ImageLinkContext {
            name,
            url,
            title,
            ref_target: None,
        }),
        LinkTarget::Ref { identifier, .. } => {
            let defs = doc_meta(doc).definitions;
            let url = defs
                .get(&normalize_label(&identifier))
                .cloned()
                .ok_or_else(|| {
                    EditError::Unsupported("image link reference is unresolved".into())
                })?;
            Ok(ImageLinkContext {
                name,
                url,
                title: None,
                ref_target: Some(identifier),
            })
        }
    }
}

fn invalid_field(value: &str) -> bool {
    value.contains('\n') || value.contains('\r')
}

fn invalid_alt(value: &str) -> bool {
    value.contains('\n') || value.contains('\r') || value.contains(OBJECT_CHAR)
}

/// 写回图片名称（alt）与外层链接地址；保留图片本体 url/title/identifier 与既有链接 title。
pub fn set_image_link(
    doc: &RichDoc,
    pos: &DocPos,
    name: &str,
    url: &str,
) -> Result<EditPlan, EditError> {
    set_image_link_at(doc, pos, 0, name, url)
}

/// 同 [`set_image_link`]，并指定 HTML 容器内图序（HTML 块 / RawHtml run 第 `index` 张图）。
pub fn set_image_link_at(
    doc: &RichDoc,
    pos: &DocPos,
    index: u32,
    name: &str,
    url: &str,
) -> Result<EditPlan, EditError> {
    let name = name.trim();
    let url = url.trim();
    if name.is_empty() || url.is_empty() {
        return Err(EditError::InvalidText(
            "image link name and url are required".into(),
        ));
    }
    if invalid_alt(name) || invalid_field(url) {
        return Err(EditError::InvalidText(
            "image link contains invalid characters".into(),
        ));
    }
    validate_pos(doc, pos)?;
    if let Some(raw) = runs::block_raw(doc, pos) {
        let next = html_link::edit(
            raw,
            index as usize,
            false,
            Some(name),
            html_link::LinkChange::Set(url),
        )?;
        let mut work = doc.clone();
        runs::replace_block_raw(&mut work, pos.block, next)?;
        return finish_plan(
            doc,
            work,
            EditKind::Format,
            DocSelection::caret(pos.clone()),
        );
    }
    if runs::inline_raw(doc, pos).is_some() {
        let mut work = doc.clone();
        let start = runs::set_inline_link(&mut work, pos, index, Some(name), url)?;
        return finish_plan(
            doc,
            work,
            EditKind::Format,
            DocSelection::caret(DocPos {
                block: pos.block,
                path: pos.path.clone(),
                offset: start,
            }),
        );
    }
    let (range, _) = target_pos(doc, pos)?;
    let mut work = doc.clone();
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("image target missing".into()))?;
    let Some(run) = text.runs.iter_mut().find(|run| run.range == range) else {
        return Err(EditError::InvalidPosition("image run missing".into()));
    };
    let title = match &run.marks.link {
        Some(LinkTarget::Inline { title, .. }) => title.clone(),
        _ => None,
    };
    let Some(object) = run.marks.inline.as_mut() else {
        return Err(EditError::Unsupported(
            "inline object is not an image".into(),
        ));
    };
    if image_alt(object).is_none() {
        return Err(EditError::Unsupported(
            "inline object is not an image".into(),
        ));
    }
    set_image_alt(object, name);
    run.marks.link = Some(LinkTarget::Inline {
        url: url.to_owned(),
        title,
    });
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            block: pos.block,
            path: pos.path.clone(),
            offset: range.start,
        }),
    )
}

/// 移除图片外层链接，保留图片本体与 alt；同段其它徽标不动。
pub fn remove_image_link(doc: &RichDoc, pos: &DocPos) -> Result<EditPlan, EditError> {
    remove_image_link_at(doc, pos, 0)
}

/// 同 [`remove_image_link`]，并指定 HTML 容器内图序（HTML 块 / RawHtml run 第 `index` 张图）。
pub fn remove_image_link_at(
    doc: &RichDoc,
    pos: &DocPos,
    index: u32,
) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    if let Some(raw) = runs::block_raw(doc, pos) {
        let next = html_link::edit(
            raw,
            index as usize,
            false,
            None,
            html_link::LinkChange::Remove,
        )?;
        let mut work = doc.clone();
        runs::replace_block_raw(&mut work, pos.block, next)?;
        return finish_plan(
            doc,
            work,
            EditKind::Format,
            DocSelection::caret(pos.clone()),
        );
    }
    if runs::inline_raw(doc, pos).is_some() {
        let mut work = doc.clone();
        let start = runs::remove_inline_link(&mut work, pos, index)?;
        return finish_plan(
            doc,
            work,
            EditKind::Format,
            DocSelection::caret(DocPos {
                block: pos.block,
                path: pos.path.clone(),
                offset: start,
            }),
        );
    }
    let (range, _) = target_pos(doc, pos)?;
    let mut work = doc.clone();
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("image target missing".into()))?;
    let Some(run) = text.runs.iter_mut().find(|run| run.range == range) else {
        return Err(EditError::InvalidPosition("image run missing".into()));
    };
    if run.marks.link.is_none() {
        return Err(EditError::Unsupported("image has no link".into()));
    }
    run.marks.link = None;
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            block: pos.block,
            path: pos.path.clone(),
            offset: range.start,
        }),
    )
}

impl crate::document::RichEditor {
    /// 写回链接图片 / 徽标的名称（alt）与外层链接地址（一步撤销，Phase-22）。
    pub fn set_image_link(&mut self, pos: &DocPos, name: &str, url: &str) -> Result<(), EditError> {
        self.set_image_link_at(pos, 0, name, url)
    }

    /// 写回链接图片 / 徽标的名称与外层链接（HTML 容器内第 `index` 张图）。
    pub fn set_image_link_at(
        &mut self,
        pos: &DocPos,
        index: u32,
        name: &str,
        url: &str,
    ) -> Result<(), EditError> {
        let plan = set_image_link_at(&self.doc, pos, index, name, url)?;
        self.apply(plan);
        Ok(())
    }

    /// 移除链接图片 / 徽标的外层链接（一步撤销，Phase-22）。
    pub fn remove_image_link(&mut self, pos: &DocPos) -> Result<(), EditError> {
        self.remove_image_link_at(pos, 0)
    }

    /// 移除链接图片 / 徽标的外层链接（HTML 容器内第 `index` 张图）。
    pub fn remove_image_link_at(&mut self, pos: &DocPos, index: u32) -> Result<(), EditError> {
        let plan = remove_image_link_at(&self.doc, pos, index)?;
        self.apply(plan);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::export::export_markdown;
    use crate::document::import;

    fn image_pos(doc: &RichDoc, block_index: usize, run_index: usize) -> DocPos {
        let block = &doc.blocks[block_index];
        let run = block
            .text
            .runs
            .iter()
            .filter(|run| run.marks.inline.is_some())
            .nth(run_index)
            .expect("image run");
        DocPos {
            block: block.id,
            path: PlacePath::Text,
            offset: run.range.start,
        }
    }

    #[test]
    fn context_and_set_only_touch_the_target_badge() {
        let doc = import("[![a](a.svg)](https://e.com/a \"T\") [![b](b.svg)](https://e.com/b)\n")
            .unwrap();
        let first = image_pos(&doc, 0, 0);
        let ctx = image_link_context(&doc, &first).unwrap();
        assert_eq!(ctx.name, "a");
        assert_eq!(ctx.url, "https://e.com/a");
        assert_eq!(ctx.title.as_deref(), Some("T"));

        let plan = set_image_link(&doc, &first, "第一", "https://e.com/x").unwrap();
        let markdown = export_markdown(&plan.doc_after).unwrap();
        assert!(markdown.contains("[![第一](a.svg)](https://e.com/x \"T\")"));
        assert!(markdown.contains("[![b](b.svg)](https://e.com/b)"));

        let other = image_pos(&plan.doc_after, 0, 1);
        let plan = remove_image_link(&plan.doc_after, &other).unwrap();
        let markdown = export_markdown(&plan.doc_after).unwrap();
        assert!(markdown.contains("[![第一](a.svg)](https://e.com/x \"T\")"));
        assert!(markdown.contains("![b](b.svg)"));
    }

    #[test]
    fn reference_link_resolves_and_converts_to_inline_on_apply() {
        let doc = import(
            "[![a](a.svg)][site] [![b](b.svg)](https://e.com/b)\n\n[site]: https://e.com/site\n",
        )
        .unwrap();
        let first = image_pos(&doc, 0, 0);
        let ctx = image_link_context(&doc, &first).unwrap();
        assert_eq!(ctx.url, "https://e.com/site");
        assert_eq!(ctx.ref_target.as_deref(), Some("site"));
        let plan = set_image_link(&doc, &first, "A", "https://e.com/new").unwrap();
        let markdown = export_markdown(&plan.doc_after).unwrap();
        assert!(markdown.contains("[![A](a.svg)](https://e.com/new)"));
        assert!(markdown.contains("[![b](b.svg)](https://e.com/b)"));
    }

    #[test]
    fn missing_or_invalid_fields_are_rejected() {
        let doc = import("[![a](a.svg)](https://e.com/a)\n").unwrap();
        let pos = image_pos(&doc, 0, 0);
        assert!(set_image_link(&doc, &pos, "", "https://e.com").is_err());
        assert!(set_image_link(&doc, &pos, "a", " ").is_err());
        assert!(set_image_link(&doc, &pos, "a", "https://e.com\nb").is_err());
    }
}

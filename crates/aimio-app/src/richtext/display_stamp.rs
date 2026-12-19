//! 展示项修订戳：`key`（叶身份）与 `rev`（内容/标记/元信息哈希），从 `display` 拆出守体量上限。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use aimio_richtext::PlacePath;

use crate::preview::document_theme::CalloutKind;

use super::display::DisplayBlock;

fn hash_path(path: &PlacePath, hasher: &mut DefaultHasher) {
    match path {
        PlacePath::Text => 0u8.hash(hasher),
        PlacePath::Cell(cell) => {
            1u8.hash(hasher);
            cell.hash(hasher);
        }
        PlacePath::Child(index, rest) => {
            2u8.hash(hasher);
            index.hash(hasher);
            hash_path(rest, hasher);
        }
    }
}

fn callout_kind_code(kind: CalloutKind) -> u8 {
    match kind {
        CalloutKind::Note => 1,
        CalloutKind::Tip => 2,
        CalloutKind::Important => 3,
        CalloutKind::Warning => 4,
        CalloutKind::Caution => 5,
    }
}

pub(crate) fn stamp(item: &mut DisplayBlock) {
    let mut identity = DefaultHasher::new();
    item.id.hash(&mut identity);
    hash_path(&item.path, &mut identity);
    item.key = identity.finish();
    let mut revision = DefaultHasher::new();
    item.kind.hash(&mut revision);
    item.text.hash(&mut revision);
    for run in &item.runs {
        run.range.hash(&mut revision);
        run.marks.hash(&mut revision);
    }
    item.editable.hash(&mut revision);
    item.quote_depth.hash(&mut revision);
    item.list_depth.hash(&mut revision);
    item.marker.hash(&mut revision);
    item.table.hash(&mut revision);
    item.image.hash(&mut revision);
    item.code_lang.hash(&mut revision);
    item.task_done.hash(&mut revision);
    item.extra_left.to_bits().hash(&mut revision);
    item.extra_right.to_bits().hash(&mut revision);
    item.callout_kind.map(callout_kind_code).hash(&mut revision);
    item.first_doc.hash(&mut revision);
    if !item.footnote_refs.is_empty() {
        let mut refs: Vec<(&String, &u32)> = item.footnote_refs.iter().collect();
        refs.sort_by(|a, b| a.0.cmp(b.0));
        refs.hash(&mut revision);
    }
    item.rev = revision.finish();
}

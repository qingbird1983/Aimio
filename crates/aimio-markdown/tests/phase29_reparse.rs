//! Phase-29 M3 增量重解析：局部块重解析 + `SourceMap` 拼接与整篇重解析对拍。

use std::ops::Range;

use aimio_markdown::document::{
    DocPos, RichDoc, import, plan_reparse, reparse_blocks, reparse_preserving_ids,
};

fn reassemble(source: &str, old_range: Range<usize>, insert: &str) -> String {
    let mut next = String::with_capacity(source.len() + insert.len());
    next.push_str(&source[..old_range.start]);
    next.push_str(insert);
    next.push_str(&source[old_range.end..]);
    next
}

fn assert_same_structure(a: &RichDoc, b: &RichDoc) {
    assert_eq!(a.export(), b.export(), "export text");
    assert_eq!(a.semantic_hash(), b.semantic_hash(), "semantic hash");
    assert_eq!(a.blocks.len(), b.blocks.len(), "top block count");
    for (index, (x, y)) in a.blocks.iter().zip(&b.blocks).enumerate() {
        assert_eq!(
            format!("{:?}", x.kind),
            format!("{:?}", y.kind),
            "block {index} kind"
        );
        assert_eq!(x.source, y.source, "block {index} source range");
        assert_eq!(x.text.text, y.text.text, "block {index} text");
        assert_eq!(
            x.children.len(),
            y.children.len(),
            "block {index} child count"
        );
    }
}

fn assert_same_source_map(a: &RichDoc, b: &RichDoc) {
    let leaves_a = a.editable_leaves();
    let leaves_b = b.editable_leaves();
    assert_eq!(leaves_a.len(), leaves_b.len(), "editable leaf count");
    for ((start, _), _) in leaves_a.iter().zip(&leaves_b) {
        let len = a.text_at(start).map_or(0, |text| text.text.len());
        for offset in [0, len / 2, len] {
            let pos = DocPos {
                offset,
                ..start.clone()
            };
            assert_eq!(
                a.source_map().to_source(a, &pos),
                b.source_map().to_source(b, &pos),
                "to_source at {pos:?}"
            );
        }
    }
    let bytes: Vec<usize> = a
        .source
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(a.source.len()))
        .collect();
    for byte in bytes {
        assert_eq!(
            a.source_map().from_source(a, byte),
            b.source_map().from_source(b, byte),
            "from_source at byte {byte}"
        );
    }
}

#[test]
fn paragraph_edit_reparses_single_block_and_shifts_later_blocks() {
    let markdown = "# Title\n\nAlpha beta gamma\n\nTail paragraph\n";
    let doc = import(markdown).unwrap();
    let at = markdown.find("beta").unwrap() + 4;
    let old_range = at..at;
    let plan = plan_reparse(&doc, old_range.clone(), "!");
    assert!(!plan.full, "plain paragraph typing stays local");
    assert_eq!(plan.block, Some(1));
    let source = reassemble(markdown, old_range, "!");
    let incremental = reparse_blocks(&doc, &source, &plan).unwrap();
    let full = reparse_preserving_ids(&source, &doc).unwrap();
    assert_same_structure(&incremental, &full);
    assert_same_source_map(&incremental, &full);
    assert_eq!(incremental.blocks[1].id, doc.blocks[1].id);
    assert_eq!(incremental.blocks[2].id, doc.blocks[2].id);
    assert!(
        incremental.blocks[1].text.text.contains("beta!"),
        "edited paragraph keeps the inserted text: {}",
        incremental.blocks[1].text.text
    );
    assert_eq!(incremental.blocks[2].source.end, full.blocks[2].source.end);
}

#[test]
fn structural_edits_fall_back_to_full_reparse() {
    let markdown = "Alpha beta\n\nTail\n";
    let doc = import(markdown).unwrap();
    let at = markdown.find("beta").unwrap();

    // 段落内增删换行属于结构敏感：计划直接整篇。
    assert!(plan_reparse(&doc, at..at, "\n\n").full);
    assert!(plan_reparse(&doc, at..at, "\n").full);
    assert!(!plan_reparse(&doc, at..at + 4, "").full);

    // 段首加块标记：计划可为局部，但局部校验失败后回退整篇，结果与全量一致。
    let plan = plan_reparse(&doc, 0..0, "# ");
    let source = reassemble(markdown, 0..0, "# ");
    let incremental = reparse_blocks(&doc, &source, &plan).unwrap();
    let full = reparse_preserving_ids(&source, &doc).unwrap();
    assert_same_structure(&incremental, &full);
    assert_same_source_map(&incremental, &full);

    // 跨顶层块的替换区间：计划直接整篇。
    let span = doc.blocks[0].source.end..doc.blocks[1].source.end;
    assert!(plan_reparse(&doc, span, "X").full);
}

#[test]
fn code_block_line_edit_stays_local_and_matches_full() {
    let markdown = "```rust\nfn main() {}\n```\n\nTail\n";
    let doc = import(markdown).unwrap();
    let at = markdown.find("main").unwrap() + 4;
    let old_range = at..at;
    let insert = "\nlet x = 1;";
    let plan = plan_reparse(&doc, old_range.clone(), insert);
    assert!(!plan.full, "code block line insert stays local");
    let source = reassemble(markdown, old_range, insert);
    let incremental = reparse_blocks(&doc, &source, &plan).unwrap();
    let full = reparse_preserving_ids(&source, &doc).unwrap();
    assert_same_structure(&incremental, &full);
    assert_same_source_map(&incremental, &full);
    assert_eq!(incremental.blocks[0].id, doc.blocks[0].id);
    assert!(incremental.blocks[0].text.text.contains("let x = 1;"));
}

#[test]
fn randomized_edits_match_full_reparse() {
    let base = "# Title\n\nAlpha **bold** omega and `code`.\n\n```rust\nfn a() {}\n```\n\n- item one\n- item two\n\n> quote\n\nTail paragraph.\n";
    let mut doc = import(base).unwrap();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let next = |state: &mut u64| -> usize {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*state >> 33) as usize
    };
    let inserts = ["x", "!", " ", "中", "**", "\n", "\n\n", "# ", "`", "~2~"];
    for _ in 0..300 {
        let source = doc.source.clone();
        if source.is_empty() {
            break;
        }
        let mut positions: Vec<usize> = source.char_indices().map(|(index, _)| index).collect();
        positions.push(source.len());
        let start = positions[next(&mut state) % positions.len()];
        let ends: Vec<usize> = positions.iter().copied().filter(|&p| p >= start).collect();
        let end = ends[next(&mut state) % ends.len()];
        let insert = inserts[next(&mut state) % inserts.len()];
        let plan = plan_reparse(&doc, start..end, insert);
        let new_source = reassemble(&source, start..end, insert);
        let Ok(full) = reparse_preserving_ids(&new_source, &doc) else {
            continue;
        };
        let incremental = reparse_blocks(&doc, &new_source, &plan)
            .unwrap_or_else(|err| panic!("incremental reparse failed: {err}"));
        assert_same_structure(&incremental, &full);
        assert_same_source_map(&incremental, &full);
        doc = incremental;
    }
}

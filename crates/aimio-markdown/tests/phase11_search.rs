//! Phase-11 W0 查找/替换测试（模型层）。

use aimio_markdown::document::search::{FIND_MATCH_LIMIT, FindMatch, find, find_ranges};
use aimio_markdown::document::{
    BlockKind, DocSelection, EditError, EditKind, PlacePath, RichEditor, check_invariants, import,
    replace_all, replace_match,
};

fn roundtrip(doc: &aimio_markdown::document::RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let exported = doc.export();
    let reimported = import(exported).unwrap_or_else(|error| panic!("{context}: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: export={exported:?}"
    );
}

#[test]
fn find_ranges_matches_source_algorithm_contract() {
    assert_eq!(
        find_ranges("Hello hello HELLO", "hello"),
        vec![0..5, 6..11, 12..17]
    );
    assert_eq!(find_ranges("文字abc文字", "abc"), vec![6..9]);
    assert_eq!(find_ranges("aaaa", "aa"), vec![0..2, 2..4]);
    assert_eq!(find_ranges("ababa", "aba"), vec![0..3]);
    assert_eq!(find_ranges("一二一二一", "一二一"), vec![0..9]);
    assert_eq!(find_ranges("天天天天", "天天"), vec![0..6, 6..12]);
    assert!(find_ranges("abc", "").is_empty());
    assert!(find_ranges("", "a").is_empty());
}

#[test]
fn find_scans_model_visible_leaves_and_skips_markers_objects_sources() {
    let source = "# 标题 target\n\n段落 **target** 与 $target$ 及 <kbd>target</kbd>。\n\n```rust\nlet target = 1;\n```\n\n| 表头 | target |\n| --- | --- |\n| target | x |\n\n> [!NOTE] target 标题\n> 引用 TARGET\n\n$$\ntarget\n$$\n";
    let doc = import(source).unwrap();
    let results = find(&doc, "target");
    assert!(!results.truncated);
    // 命中：标题、段落文字 target（粗体），不跨/不匹配公式 TeX、行内 HTML、callout 头、源码框
    // 也命中代码块、表头单元格、表体单元格、引用正文（TARGET 大小写不敏感）。
    let paths: Vec<u32> = results
        .matches
        .iter()
        .map(|m| match &m.path {
            PlacePath::Text => 0,
            PlacePath::Cell(cell) => 100 + *cell,
            PlacePath::Child(..) => 200,
        })
        .collect();
    // 至少包含标题/段落/代码块/表格 3 格/引用正文命中
    assert!(paths.contains(&0));
    assert!(paths.contains(&101)); // 表头 cell1 (target)
    assert!(paths.contains(&102)); // 表体 row1 col0 (target)
    assert!(!paths.contains(&100)); // 表头 cell0 是「表头」

    // 公式源码 `target` 不在结果里（MathBlock 不在 editable_leaves）
    let math_id = doc.blocks.last().unwrap().id;
    assert!(results.matches.iter().all(|m| m.block != math_id));
    // callout 头文本不是可编辑叶
    let quote = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Blockquote { .. }))
        .unwrap();
    assert!(
        results
            .matches
            .iter()
            .filter(|m| m.block == quote.id)
            .all(|m| matches!(m.path, PlacePath::Child(..)))
    );
    // 引用正文命中为 TARGET（不匹配标题里的 target？标题是 callout 头无叶；正文只有 TARGET 一处）
    assert_eq!(
        results
            .matches
            .iter()
            .filter(|m| m.block == quote.id)
            .count(),
        1
    );
    // 段落里的可见文本：粗体 target 与 <kbd>target</kbd> 内文字命中（行内 HTML 标签本身是对象占位）
    let para = &doc.blocks[1];
    let para_hits: Vec<&FindMatch> = results
        .matches
        .iter()
        .filter(|m| m.block == para.id)
        .collect();
    assert_eq!(para_hits.len(), 2);
    for hit in &para_hits {
        assert_eq!(&para.text.text[hit.range.clone()], "target");
    }

    // 不跨叶：标题末尾与段落开头不相邻
    let doc2 = import("# ab\n\ncd\n").unwrap();
    assert!(find(&doc2, "bc").matches.is_empty());
    // 不跨表格单元格
    let table = import("| ab | cd |\n| --- | --- |\n| ef | gh |\n").unwrap();
    assert!(find(&table, "bc").matches.is_empty());
    assert_eq!(find(&table, "cd").matches.len(), 1);
    assert_eq!(find(&table, "cd").matches[0].path, PlacePath::Cell(1));
    // 可匹配代码块与引用内段落
    let code = import("```\nTarget\n```\n").unwrap();
    let hits = find(&code, "target");
    assert_eq!(hits.matches.len(), 1);
    assert_eq!(
        &code.blocks[0].text.text[hits.matches[0].range.clone()],
        "Target"
    );

    // 空查询无命中
    assert!(find(&doc, "").matches.is_empty());
}

#[test]
fn find_does_not_cross_inline_objects() {
    let doc = import("a $x$ b\n").unwrap();
    let hits = find(&doc, "a ");
    assert_eq!(hits.matches.len(), 1);
    assert_eq!(hits.matches[0].range, 0..2);
    assert!(find(&doc, "a x b").matches.is_empty());
    assert_eq!(find(&doc, " b").matches.len(), 1);
    // 对象占位 U+FFFC 不被查询命中
    let text = &doc.blocks[0].text.text;
    assert!(text.contains('\u{FFFC}'));
    assert!(find(&doc, "\u{FFFC}").matches.is_empty());
}

#[test]
fn find_truncates_at_limit() {
    let source = "x ".repeat(FIND_MATCH_LIMIT + 5);
    let doc = import(&source).unwrap();
    let results = find(&doc, "x");
    assert_eq!(results.matches.len(), FIND_MATCH_LIMIT);
    assert!(results.truncated);
    // 恰好小于上限不标记截断
    let small = import(&"x ".repeat(10)).unwrap();
    let results = find(&small, "x");
    assert_eq!(results.matches.len(), 10);
    assert!(!results.truncated);
}

#[test]
fn replace_match_preserves_marks_and_is_independent_undo_step() {
    let mut editor = RichEditor::from_source("**Hello** hello\n").unwrap();
    let results = find(&editor.doc, "hello");
    assert_eq!(results.matches.len(), 2);
    let first = results.matches[0].clone();
    let second = results.matches[1].clone();
    editor
        .replace_match(&first, "World")
        .expect("replace first match");
    assert_eq!(editor.export(), "**World** hello\n");
    assert_eq!(
        editor.doc_selection().caret.offset,
        first.range.start + "World".len()
    );
    roundtrip(&editor.doc, "replace match bold");
    // 第二次替换仍作用于原始偏移（另一处）且独立撤销步
    let plan = replace_match(&editor.doc, &editor.doc_selection(), &second, "X").unwrap();
    assert_eq!(plan.kind, EditKind::Other);
    editor.apply(plan);
    assert_eq!(editor.export(), "**World** X\n");
    roundtrip(&editor.doc, "replace second match");
    assert!(editor.undo());
    assert_eq!(editor.export(), "**World** hello\n");
    assert!(editor.undo());
    assert_eq!(editor.export(), "**Hello** hello\n");

    // 替换为空 = 删除该命中
    let doc = import("ab\n").unwrap();
    let m = find(&doc, "b").matches.remove(0);
    let plan = replace_match(&doc, &DocSelection::caret(doc.start_pos()), &m, "").unwrap();
    assert_eq!(plan.doc_after.export(), "a\n");
    roundtrip(&plan.doc_after, "replace match empty");

    // 非法替换/范围拒绝
    let doc = import("abc\n").unwrap();
    let m = find(&doc, "b").matches.remove(0);
    let sel = DocSelection::caret(doc.start_pos());
    assert!(matches!(
        replace_match(&doc, &sel, &m, "x\ny"),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        replace_match(&doc, &sel, &m, "\u{FFFC}"),
        Err(EditError::InvalidText(_))
    ));
    let bad = FindMatch {
        block: m.block,
        path: m.path.clone(),
        range: 1..99,
    };
    assert!(matches!(
        replace_match(&doc, &sel, &bad, "x"),
        Err(EditError::InvalidRange(_))
    ));
    let missing = FindMatch {
        block: 9999,
        path: PlacePath::Text,
        range: 0..1,
    };
    assert!(matches!(
        replace_match(&doc, &sel, &missing, "x"),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn replace_all_single_transaction_roundtrip_and_marks() {
    let mut editor = RichEditor::from_source(
        "foo **foo** foo\n\n```\nfoo\n```\n\n| foo | bar |\n| --- | --- |\n| x | foo |\n",
    )
    .unwrap();
    let plan = replace_all(&editor.doc, "foo", "替换X").unwrap();
    assert_eq!(plan.kind, EditKind::ReplaceAll);
    assert_eq!(
        plan.selection_after,
        DocSelection::caret(plan.doc_after.start_pos())
    );
    let after = plan.doc_after.clone();
    assert_eq!(
        after.export(),
        "替换X **替换X** 替换X\n\n```\n替换X\n```\n\n| 替换X | bar |\n| --- | --- |\n| x | 替换X |\n"
    );
    roundtrip(&after, "replace all");
    // 粗体命中起点继承 bold
    let para = &after.blocks[0].text;
    let bold_pos = para.text.find("替换X").unwrap();
    let second =
        para.text[bold_pos + "替换X".len()..].find("替换X").unwrap() + bold_pos + "替换X".len();
    assert!(para.marks_at(second).bold);
    // 一步撤销
    editor.apply(plan);
    assert!(editor.undo());
    assert_eq!(
        editor.export(),
        "foo **foo** foo\n\n```\nfoo\n```\n\n| foo | bar |\n| --- | --- |\n| x | foo |\n"
    );

    // 空替换 = 删除全部命中；中文查询/替换
    let doc = import("你好，世界。你好！\n").unwrap();
    let plan = replace_all(&doc, "你好", "").unwrap();
    assert_eq!(plan.doc_after.export(), "，世界。！\n");
    roundtrip(&plan.doc_after, "replace all delete");
    let doc = import("Hello hello HELLO\n").unwrap();
    let plan = replace_all(&doc, "hello", "世界").unwrap();
    assert_eq!(plan.doc_after.export(), "世界 世界 世界\n");
    roundtrip(&plan.doc_after, "replace all chinese");

    // 跳过行内对象（只替换文本 run 中的命中）
    let doc = import("target $target$ target\n").unwrap();
    let plan = replace_all(&doc, "target", "X").unwrap();
    assert_eq!(plan.doc_after.export(), "X $target$ X\n");
    roundtrip(&plan.doc_after, "replace all skips object");

    // 无命中 / 空查询 / 非法替换
    let doc = import("abc\n").unwrap();
    assert!(matches!(
        replace_all(&doc, "zzz", "x"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        replace_all(&doc, "", "x"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        replace_all(&doc, "b", "x\ny"),
        Err(EditError::InvalidText(_))
    ));
    // 随机编辑保持不变量与往返
    let doc = import("# 标题 target\n\n段落 target 与 *target*\n").unwrap();
    let plan = replace_all(&doc, "TARGET", "新").unwrap();
    check_invariants(&plan.doc_after).unwrap();
    roundtrip(&plan.doc_after, "replace all heading");
}

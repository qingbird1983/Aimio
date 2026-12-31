//! Phase-11 W0 选区 Markdown 复制切片测试。

use aimio_markdown::document::clipboard::{rich_text_slice_markdown, selection_markdown};
use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditPlanner, Eol, InlineObject, Marks, PlacePath, RichDoc,
    RichText, check_invariants, import, serialize_block,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let exported = doc.export();
    let reimported = import(exported).unwrap_or_else(|error| panic!("{context}: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: export={exported:?}"
    );
}

fn text_sel(doc: &RichDoc, block_index: usize, from: usize, to: usize) -> DocSelection {
    let id = doc.blocks[block_index].id;
    DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: from,
        },
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: to,
        },
    )
}

fn select_all(doc: &RichDoc) -> DocSelection {
    DocSelection::new(doc.start_pos(), doc.end_pos())
}

#[test]
fn slice_markdown_keeps_marks_and_objects() {
    let rich = import("hello **bold** and *it* with [link](https://e.com) and $x^2$ end\n")
        .unwrap()
        .text_at(&DocPos {
            block: 1,
            path: PlacePath::Text,
            offset: 0,
        })
        .unwrap()
        .clone();
    let text = &rich.text;
    let bold_start = text.find("bold").unwrap();
    // 部分覆盖粗体文本 → 仍带粗体定界符
    assert_eq!(
        rich_text_slice_markdown(&rich, bold_start, bold_start + 2, Eol::Lf),
        "**bo**"
    );
    // 跨 plain + 粗体
    let hello_end = text.find("hello").unwrap() + 5;
    assert_eq!(
        rich_text_slice_markdown(&rich, hello_end, bold_start + 4, Eol::Lf),
        "&#32;**bold**"
    );
    // 完整对象保留（链接、公式），以可重解析 Markdown 输出
    let link_start = text.find("link").unwrap();
    let obj_start = text[..link_start].rfind("with ").unwrap();
    let math_start = text.rfind('\u{FFFC}').unwrap();
    let math_end = math_start + '\u{FFFC}'.len_utf8();
    let slice = rich_text_slice_markdown(&rich, obj_start, math_end, Eol::Lf);
    assert!(slice.contains("[link](https://e.com)"), "{slice:?}");
    assert!(slice.contains("$x^2$"), "{slice:?}");
    assert!(!slice.contains('\u{FFFC}'));
    // 切片再导入可还原行内样式
    let fragment = format!("{slice} end");
    let reparsed = import(&fragment).unwrap();
    assert!(
        reparsed.blocks[0]
            .text
            .runs
            .iter()
            .any(|run| run.marks.link.is_some())
    );
    assert!(
        reparsed.blocks[0].text.runs.iter().any(
            |run| matches!(run.marks.inline, Some(InlineObject::Math(ref tex)) if tex == "x^2")
        )
    );

    // 空切片 / 字符边界
    assert_eq!(rich_text_slice_markdown(&rich, 2, 2, Eol::Lf), "");
    // 非字符边界向下/向上对齐（1 落在「中」内→0，4 落在「文」内→6），不 panic
    let zh = RichText::plain("中文abc");
    assert_eq!(rich_text_slice_markdown(&zh, 1, 4, Eol::Lf), "中文");
    // 直接手搓行内对象（图片/引用图/脚注/HTML/换行）
    let mut img = RichText::plain("a ");
    img.insert_text(
        2,
        "\u{FFFC}",
        Marks {
            inline: Some(InlineObject::Image {
                url: "u.png".into(),
                alt: "alt".into(),
                title: Some("T".into()),
            }),
            ..Marks::default()
        },
    );
    assert_eq!(
        rich_text_slice_markdown(&img, 0, img.text.len(), Eol::Lf),
        "a ![alt](u.png \"T\")"
    );
}

#[test]
fn selection_markdown_full_blocks_and_inline_partials() {
    // 完整顶层块按规范序列化：setext 标题也输出 ATX；邻块空行连接、无尾部换行
    let doc = import("Title\n=====\n\npara\n").unwrap();
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "# Title\n\npara"
    );
    assert_eq!(selection_markdown(&doc, &text_sel(&doc, 1, 0, 2)), "pa");
    // 选区只覆盖段落中间跨到下一块：首块部分 + 尾块前缀
    let doc = import("first\n\nsecond\n").unwrap();
    let id0 = doc.blocks[0].id;
    let id1 = doc.blocks[1].id;
    let sel = DocSelection::new(
        DocPos {
            block: id0,
            path: PlacePath::Text,
            offset: 2,
        },
        DocPos {
            block: id1,
            path: PlacePath::Text,
            offset: 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &sel), "rst\n\nsec");

    // 整列表（源用 * 标记）复制为规范 - 列表
    let doc = import("* one\n* two\n  * nested\n").unwrap();
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "- one\n- two\n\n  - nested"
    );
    // 列表项部分文本也带项前缀
    let doc = import("- item one\n- item two\n- item three\n").unwrap();
    let id = doc.blocks[0].id;
    let partial = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Child(0, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text)))),
            offset: 0,
        },
        DocPos {
            block: id,
            path: PlacePath::Child(0, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text)))),
            offset: 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial), "- ite");
    let partial_span = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Child(0, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text)))),
            offset: 5,
        },
        DocPos {
            block: id,
            path: PlacePath::Child(1, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text)))),
            offset: 4,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial_span), "- one\n- item");

    // 有序列表：选中的项保留真实序号
    let doc = import("3. aaaa\n4. bbbb\n5. cccc\n").unwrap();
    let id = doc.blocks[0].id;
    let item1 = PlacePath::Child(1, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text))));
    let full_item = DocSelection::new(
        DocPos {
            block: id,
            path: item1.clone(),
            offset: 0,
        },
        DocPos {
            block: id,
            path: item1,
            offset: 4,
        },
    );
    assert_eq!(selection_markdown(&doc, &full_item), "4. bbbb");

    // 任务列表项前缀与勾选态
    let doc = import("- [ ] todo\n- [x] done\n").unwrap();
    let id = doc.blocks[0].id;
    let task0 = PlacePath::Child(0, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text))));
    let partial = DocSelection::new(
        DocPos {
            block: id,
            path: task0.clone(),
            offset: 0,
        },
        DocPos {
            block: id,
            path: task0,
            offset: 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial), "- [ ] tod");
    let task1 = PlacePath::Child(1, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text))));
    let full = DocSelection::new(
        DocPos {
            block: id,
            path: task1.clone(),
            offset: 0,
        },
        DocPos {
            block: id,
            path: task1,
            offset: 4,
        },
    );
    assert_eq!(selection_markdown(&doc, &full), "- [x] done");

    // 引用部分选区：`> ` 前缀；完整引用含换行符空行
    let doc = import("> first\n>\n> second\n").unwrap();
    let id = doc.blocks[0].id;
    let first = PlacePath::Child(0, Box::new(PlacePath::Text));
    let second = PlacePath::Child(1, Box::new(PlacePath::Text));
    let partial = DocSelection::new(
        DocPos {
            block: id,
            path: first.clone(),
            offset: 1,
        },
        DocPos {
            block: id,
            path: first,
            offset: 4,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial), "> irs");
    let whole = DocSelection::new(
        DocPos {
            block: id,
            path: second.clone(),
            offset: 0,
        },
        DocPos {
            block: id,
            path: second,
            offset: 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &whole), "> sec");
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "> first\n>\n> second"
    );
    // callout 部分只输出正文前缀（无头）；完整块含头
    let doc = import("> [!NOTE] title\n> body\n").unwrap();
    let id = doc.blocks[0].id;
    let body = PlacePath::Child(0, Box::new(PlacePath::Text));
    let partial = DocSelection::new(
        DocPos {
            block: id,
            path: body.clone(),
            offset: 1,
        },
        DocPos {
            block: id,
            path: body,
            offset: 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial), "> od");
    let full = select_all(&doc);
    assert_eq!(selection_markdown(&doc, &full), "> [!NOTE] title\n> body");

    // 代码块partial=纯文本；完整=围栏
    let doc = import("```rust\nlet abc = 1;\n```\n").unwrap();
    let id = doc.blocks[0].id;
    let start = doc.blocks[0].text.text.find("abc").unwrap();
    let partial = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: start,
        },
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: start + 3,
        },
    );
    assert_eq!(selection_markdown(&doc, &partial), "abc");
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "```rust\nlet abc = 1;\n```"
    );

    // 非文本顶层块夹在选区中：完整输出其源码
    let doc = import("before\n\n---\n\npara\n").unwrap();
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "before\n\n---\n\npara"
    );
    let doc = import("before\n\n$$\nx^2\n$$\n\npara\n").unwrap();
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "before\n\n$$\nx^2\n$$\n\npara"
    );
}

#[test]
fn selection_markdown_table_cells_gfm_and_tsv() {
    let doc = import("| **A** | B |\n| :-- | --: |\n| ef | gh |\n").unwrap();
    let id = doc.blocks[0].id;
    let cell = |index: u32, offset: usize| DocPos {
        block: id,
        path: PlacePath::Cell(index),
        offset,
    };
    // 单格内文字选区 → 行内片段（保留 marks）
    let single = DocSelection::new(cell(0, 0), cell(0, 1));
    assert_eq!(selection_markdown(&doc, &single), "**A**");
    // 同一行多格（跨表头两格）→ TSV（去 marks 纯文本）
    let row = DocSelection::new(cell(0, 0), cell(1, 1));
    assert_eq!(selection_markdown(&doc, &row), "A\tB");
    // 部分单元格范围：ef 末字符 + gh 首字符
    let partial = DocSelection::new(cell(2, 1), cell(3, 1));
    assert_eq!(selection_markdown(&doc, &partial), "f\tg");
    // 同列纵向跨行 → 每行一格
    let col = DocSelection::new(cell(0, 0), cell(2, 2));
    assert_eq!(selection_markdown(&doc, &col), "A\nef");
    // 整表完整选区 → GFM 整表（含对齐）
    assert_eq!(
        selection_markdown(&doc, &select_all(&doc)),
        "| **A** | B |\n| :--- | ---: |\n| ef | gh |"
    );
    // 单元格内行内对象在 TSV 中输出可读源码
    let mut rich = RichText::plain("x ");
    rich.insert_text(
        2,
        "\u{FFFC}",
        Marks {
            inline: Some(InlineObject::Math("y".into())),
            ..Marks::default()
        },
    );
    let table = BlockKind::Table {
        align: vec![aimio_markdown::document::Align::None; 2],
        header: vec![rich, RichText::plain("z")],
        rows: vec![vec![RichText::plain("1"), RichText::plain("2")]],
    };
    let mut doc = import("x\n").unwrap();
    doc.edit_block(0, |block| {
        block.kind = table;
        block.text = RichText::default();
    })
    .unwrap();
    let id = doc.blocks[0].id;
    let sel = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Cell(0),
            offset: 0,
        },
        DocPos {
            block: id,
            path: PlacePath::Cell(1),
            offset: 1,
        },
    );
    assert_eq!(
        selection_markdown(&doc, &sel),
        "x $y$\tz\n1\t2".split("\n1\t2").next().unwrap()
    );
}

#[test]
fn selection_markdown_ignores_blank_paragraph_and_empty_selection() {
    let mut editor = EditPlanner::from_markdown("first").unwrap();
    let end = DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    };
    editor.select_caret(end);
    editor.enter(false).unwrap();
    assert_eq!(editor.doc.blocks.len(), 2);
    assert!(matches!(editor.doc.blocks[1].kind, BlockKind::Paragraph));
    // 全选（末尾是空段占位）只输出非空块
    let sel = select_all(&editor.doc);
    assert_eq!(selection_markdown(&editor.doc, &sel), "first");
    // 空选区输出空串
    assert_eq!(
        selection_markdown(&editor.doc, &DocSelection::caret(editor.doc.start_pos())),
        ""
    );
    roundtrip(&editor.doc, "blank paragraph copy");
}

#[test]
fn selection_markdown_roundtrips_like_serialize_block() {
    let doc = import("# H\n\n- list **b**\n- two\n\n> quote\n\n```\ncode\n```\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n").unwrap();
    let copied = selection_markdown(&doc, &select_all(&doc));
    let reparsed = import(&copied).unwrap();
    assert_eq!(reparsed.semantic_hash(), doc.semantic_hash());
    assert!(serialize_block(&doc.blocks[0], doc.eol).is_ok());
}

//! Phase-11 W0 模型规则测试：结构编辑 / 转换插入 / 输入规则 / pending 与链接 / 行内对象 / `<br>`。

use aimio_markdown::document::callout::{CalloutFold, CalloutKind, format_head, parse_head};
use aimio_markdown::document::convert::{BlockTarget, InsertBlock};
use aimio_markdown::document::flow;
use aimio_markdown::document::rules::{RuleTrigger, apply_block_rule, detect_block_rule};
use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditError, EditKind, FormatMark, InlineObject, PlacePath,
    RichDoc, RichEditor, apply_link, check_invariants, detect_block_rule as detect, import,
    insert_block, set_block_kind, set_callout_head, set_inline_image_full, set_inline_image_ref,
    toggle_format,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let exported = doc.export();
    let reimported = import(exported)
        .unwrap_or_else(|error| panic!("{context}: reimport {error}: {exported:?}"));
    check_invariants(&reimported)
        .unwrap_or_else(|error| panic!("{context}: reimport invariants: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic roundtrip mismatch\nexport={exported:?}\nDOC={:#?}\nNEW={:#?}",
        doc.blocks,
        reimported.blocks
    );
}

fn top_pos(doc: &RichDoc, index: usize, offset: usize) -> DocPos {
    let block = &doc.blocks[index];
    DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset,
    }
}

fn caret(pos: DocPos) -> DocSelection {
    DocSelection::caret(pos)
}

fn apply(_doc: &RichDoc, plan: &aimio_markdown::document::EditPlan) -> RichDoc {
    plan.doc_after.clone()
}

fn path(indices: &[u32]) -> PlacePath {
    let mut out = PlacePath::Text;
    for &index in indices.iter().rev() {
        out = PlacePath::Child(index, Box::new(out));
    }
    out
}

fn first_para_of_item(doc: &RichDoc, top: usize, item: usize, offset: usize) -> DocPos {
    let block = &doc.blocks[top];
    DocPos {
        block: block.id,
        path: path(&[item as u32, 0]),
        offset,
    }
}

// ---------------------------------------------------------------------------
// Enter / Shift+Enter
// ---------------------------------------------------------------------------

#[test]
fn enter_list_continuation_split_and_task_new_item() {
    let doc = import("- 第一项\n- 第二项\n").unwrap();
    // 第一项中间拆分
    let mid = first_para_of_item(&doc, 0, 0, "第一".len());
    let plan = flow::enter(&doc, &caret(mid), false).unwrap();
    assert_eq!(plan.kind, EditKind::Structure);
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "- 第一\n- 项\n- 第二项\n");
    assert_eq!(after.blocks[0].children.len(), 3);
    roundtrip(&after, "list split mid");

    // 第一项末尾续空项（任务新项未完成）
    let task = import("- [x] 已完成\n- [ ] 待办\n").unwrap();
    let end = first_para_of_item(&task, 0, 0, "已完成".len());
    let plan = flow::enter(&task, &caret(end), false).unwrap();
    let after = apply(&task, &plan);
    assert_eq!(after.export(), "- [x] 已完成\n- [ ]\n- [ ] 待办\n");
    assert!(matches!(
        after.blocks[0].children[1].kind,
        BlockKind::ListItem {
            checked: Some(false)
        }
    ));
    roundtrip(&after, "task continuation empty item");
}

#[test]
fn enter_empty_list_items_outdent_and_exit() {
    // 嵌套空项回车 → 反缩进为父级同级项
    let doc = import("- a\n  * x\n- b\n").unwrap();
    let nested_start = DocPos {
        block: doc.blocks[0].id,
        path: path(&[0, 1, 0, 0]),
        offset: 0,
    };
    // 在嵌套项首回车把 x 拆到新项，原项首段成为可编辑空段
    let split = flow::enter(&doc, &caret(nested_start.clone()), false).unwrap();
    let with_empty = apply(&doc, &split);
    let plan = flow::enter(&with_empty, &caret(nested_start), false).unwrap();
    let after = apply(&with_empty, &plan);
    assert_eq!(after.blocks[0].children.len(), 3);
    assert!(after.blocks[0].children[1].text.is_empty());
    assert!(matches!(after.blocks[0].kind, BlockKind::List { .. }));
    roundtrip(&after, "nested empty item outdent");

    // 顶层空项回车退出列表：列表拆前后段，中间新空段
    let doc = import("- a\n- \n- c\n").unwrap();
    let empty_pos = first_para_of_item(&doc, 0, 1, 0);
    let plan = flow::enter(&doc, &caret(empty_pos), false).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.blocks.len(), 3);
    assert!(matches!(after.blocks[1].kind, BlockKind::Paragraph));
    assert!(matches!(after.blocks[0].kind, BlockKind::List { .. }));
    assert!(matches!(after.blocks[2].kind, BlockKind::List { .. }));
    assert_eq!(after.export(), "- a\n\n- c\n");
    let caret_pos = plan.selection_after.caret.clone();
    assert_eq!(caret_pos.block, after.blocks[1].id);

    // 末尾空项回车退出（产出的 Markdown 可稳定往返）
    let doc = import("- a\n- b\n").unwrap();
    let end_b = first_para_of_item(&doc, 0, 1, 1);
    let plan = flow::enter(&doc, &caret(end_b), false).unwrap();
    let with_empty = apply(&doc, &plan);
    let plan = flow::enter(&with_empty, &plan.selection_after, false).unwrap();
    let after = apply(&with_empty, &plan);
    assert!(matches!(after.blocks[0].kind, BlockKind::List { .. }));
    assert_eq!(after.blocks[0].children.len(), 2);
    assert!(matches!(after.blocks[1].kind, BlockKind::Paragraph));
    assert_eq!(after.export(), "- a\n- b\n");
    roundtrip(&after, "top empty item exit list at end");
}

#[test]
fn enter_quote_continuation_and_exit() {
    let doc = import("> 第一段\n>\n> 第二段\n").unwrap();
    let p1 = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Text)),
        offset: "第一段".len(),
    };
    let plan = flow::enter(&doc, &caret(p1), false).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.blocks[0].children.len(), 3);
    assert!(matches!(
        after.blocks[0].children[1].kind,
        BlockKind::Paragraph
    ));
    roundtrip(&after, "quote split paragraph");

    // 最后空段回车退出顶层容器
    let doc = import("> x\n").unwrap();
    let end = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Text)),
        offset: 1,
    };
    let plan = flow::enter(&doc, &caret(end), false).unwrap();
    let mut editor = RichEditor::new(doc);
    editor.apply(plan);
    let plan2 = flow::enter(&editor.doc, &editor.doc_selection(), false).unwrap();
    let after = apply(&editor.doc, &plan2);
    assert!(matches!(after.blocks[0].kind, BlockKind::Blockquote { .. }));
    assert!(matches!(after.blocks[1].kind, BlockKind::Paragraph));
    assert!(after.blocks[1].text.is_empty());
    assert_eq!(plan2.selection_after.caret.block, after.blocks[1].id);
    assert_eq!(after.export(), "> x\n");
    roundtrip(&after, "quote exit container");
}

#[test]
fn enter_code_autoindent_and_shift_enter_hard_break() {
    let doc = import("```rust\n  let x = 1;\n```\n").unwrap();
    let code_id = doc.blocks[0].id;
    let end = DocPos {
        block: code_id,
        path: PlacePath::Text,
        offset: "  let x = 1;".len(),
    };
    let plan = flow::enter(&doc, &caret(end), false).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.blocks[0].text.text, "  let x = 1;\n  ");
    roundtrip(&after, "code auto indent");
    // 行内前导空白继承（Tab 缩进）
    let doc = import("```\n\tfoo\n```\n").unwrap();
    let pos = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: "\tfoo".len(),
    };
    let after = apply(&doc, &flow::enter(&doc, &caret(pos), false).unwrap());
    assert_eq!(after.blocks[0].text.text, "\tfoo\n\t");
    roundtrip(&after, "code tab indent");

    // 段落 Shift+Enter 硬换行
    let doc = import("abcdef").unwrap();
    let mid = top_pos(&doc, 0, 3);
    let plan = flow::enter(&doc, &caret(mid), true).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "abc  \ndef");
    assert!(
        after.blocks[0]
            .text
            .runs
            .iter()
            .any(|run| matches!(run.marks.inline, Some(InlineObject::Break { hard: true })))
    );
    assert_eq!(plan.selection_after.caret.offset, 6);
    roundtrip(&after, "shift-enter hard break");

    // 标题内 Shift+Enter 回退普通 Enter（拆出新 Paragraph）
    let doc = import("## title\n").unwrap();
    let pos = top_pos(&doc, 0, 2);
    let plan = flow::enter(&doc, &caret(pos), true).unwrap();
    let after = apply(&doc, &plan);
    assert!(matches!(
        after.blocks[0].kind,
        BlockKind::Heading { level: 2 }
    ));
    assert!(matches!(after.blocks[1].kind, BlockKind::Paragraph));
    assert_eq!(after.export(), "## ti\n\ntle\n");
    roundtrip(&after, "heading shift-enter fallback");
}

#[test]
fn enter_code_newline_inside_leading_indent_only_breaks_line() {
    // 行首（Home 落点，缩进之前）回车：只换行，不叠加缩进、不产生幻影空行（审计 27·1）
    let doc = import("```\n    let x = 1;\n```\n").unwrap();
    let start = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let after = apply(&doc, &flow::enter(&doc, &caret(start), false).unwrap());
    assert_eq!(after.blocks[0].text.text, "\n    let x = 1;");
    roundtrip(&after, "code enter at line start");

    // 缩进中间回车：只换行，剩余缩进随内容下移，不再叠加
    let doc = import("```\n    let x = 1;\n```\n").unwrap();
    let mid_indent = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 2,
    };
    let after = apply(&doc, &flow::enter(&doc, &caret(mid_indent), false).unwrap());
    assert_eq!(after.blocks[0].text.text, "  \n  let x = 1;");

    // 缩进末尾（正文开头）回车：新行继承缩进（既有正确行为，守卫防回归）
    let doc = import("```\n    let x = 1;\n```\n").unwrap();
    let body_start = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 4,
    };
    let after = apply(&doc, &flow::enter(&doc, &caret(body_start), false).unwrap());
    assert_eq!(after.blocks[0].text.text, "    \n    let x = 1;");
    roundtrip(&after, "code enter after indent keeps indent");
}

#[test]
fn hard_break_at_edges_and_lone_paragraph_roundtrip_as_br() {
    // 段尾硬换行无法用 `  \n` 表达 → 输出 `<br>` 仍还原 Break
    let doc = import("abc\n").unwrap();
    let end = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 3,
    };
    let trailing = apply(&doc, &flow::enter(&doc, &caret(end), true).unwrap());
    assert_eq!(trailing.export(), "abc<br>\n");
    assert!(matches!(
        trailing.blocks[0]
            .text
            .runs
            .last()
            .map(|run| &run.marks.inline),
        Some(Some(InlineObject::Break { hard: true }))
    ));
    roundtrip(&trailing, "trailing hard break");

    // 段首硬换行同理
    let start = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let leading = apply(&doc, &flow::enter(&doc, &caret(start), true).unwrap());
    assert_eq!(leading.export(), "<br>abc\n");
    roundtrip(&leading, "leading hard break");

    // 连续硬换行
    let mid = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 1,
    };
    let once = apply(&doc, &flow::enter(&doc, &caret(mid.clone()), true).unwrap());
    let twice_pos = DocPos {
        offset: 4,
        ..mid.clone()
    };
    let twice = apply(&once, &flow::enter(&once, &caret(twice_pos), true).unwrap());
    assert_eq!(twice.export(), "a<br><br>bc\n");
    roundtrip(&twice, "adjacent hard breaks");

    // 仅含单个硬换行的段落（独立 `<br>` 块）也还原为可编辑段落
    let lone = import("<br>").unwrap();
    assert!(matches!(lone.blocks[0].kind, BlockKind::Paragraph));
    assert_eq!(lone.blocks[0].text.text, "\u{FFFC}");
    assert_eq!(lone.export(), "<br>");
    roundtrip(&lone, "lone break paragraph");
}

#[test]
fn table_cell_shift_enter_roundtrips_br() {
    let doc = import("| a | b |\n| --- | --- |\n| xy | z |\n").unwrap();
    let table_id = doc.blocks[0].id;
    let cell = DocPos {
        block: table_id,
        path: PlacePath::Cell(2),
        offset: 1,
    };
    let plan = flow::enter(&doc, &caret(cell), true).unwrap();
    let after = apply(&doc, &plan);
    assert!(
        after.export().contains("| x<br>y | z |"),
        "{}",
        after.export()
    );
    roundtrip(&after, "table cell br");
    let BlockKind::Table { rows, .. } = &after.blocks[0].kind else {
        panic!("table expected");
    };
    assert!(
        rows[0][0]
            .runs
            .iter()
            .any(|run| matches!(run.marks.inline, Some(InlineObject::Break { hard: true })))
    );
    // 表格非 Shift Enter 仍由调用方处理
    assert!(matches!(
        flow::enter(
            &after,
            &caret(DocPos {
                block: table_id,
                path: PlacePath::Cell(2),
                offset: 0
            }),
            false
        ),
        Err(EditError::Unsupported(_))
    ));
}

// ---------------------------------------------------------------------------
// Tab / Shift+Tab / Backspace
// ---------------------------------------------------------------------------

#[test]
fn tab_list_indent_and_outdent_with_caret() {
    let doc = import("- item a\n- item b\n- item c\n").unwrap();
    let pos = first_para_of_item(&doc, 0, 1, 4);
    let plan = flow::tab(&doc, &caret(pos), false).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "- item a\n\n  - item b\n- item c\n");
    assert_eq!(plan.selection_after.caret.offset, 4);
    // 光标仍在 b 项首段
    roundtrip(&after, "list indent");

    // Shift+Tab 反缩进回顶层同级
    let plan = flow::tab(&after, &plan.selection_after, true).unwrap();
    let back = apply(&after, &plan);
    assert_eq!(back.export(), "- item a\n- item b\n- item c\n");
    roundtrip(&back, "list outdent");

    // 顶层中间项 Shift+Tab 退出列表为段落
    let plan = flow::tab(&back, &caret(first_para_of_item(&back, 0, 1, 4)), true).unwrap();
    let dissolved = apply(&back, &plan);
    assert_eq!(dissolved.export(), "- item a\n\nitem b\n\n- item c\n");
    roundtrip(&dissolved, "top item outdent dissolves list");

    // 首项 Tab 不缩进（Unsupported 交给 UI 消费）
    assert!(matches!(
        flow::tab(&back, &caret(first_para_of_item(&back, 0, 0, 0)), false),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn tab_code_single_and_multiline_selection() {
    let doc = import("```\nline1\nline2\n\nlast\n```\n").unwrap();
    let code_id = doc.blocks[0].id;
    // 单行光标 Tab 在光标处插 4 空格
    let start = DocPos {
        block: code_id,
        path: PlacePath::Text,
        offset: 0,
    };
    let plan = flow::tab(&doc, &caret(start), false).unwrap();
    let after = apply(&doc, &plan);
    assert!(after.blocks[0].text.text.starts_with("    line1"));
    assert_eq!(plan.selection_after.caret.offset, 4);
    let undo_sh = flow::tab(
        &after,
        &caret(DocPos {
            block: code_id,
            path: PlacePath::Text,
            offset: 0,
        }),
        true,
    )
    .unwrap();
    let back = apply(&after, &undo_sh);
    assert_eq!(back.export(), doc.export());

    // 跨行选区 Tab：每非空行行首插 4 空格，空行跳过
    let text_len = doc.blocks[0].text.text.len();
    let sel = DocSelection::new(
        DocPos {
            block: code_id,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: code_id,
            path: PlacePath::Text,
            offset: text_len,
        },
    );
    let plan = flow::tab(&doc, &sel, false).unwrap();
    let after = apply(&doc, &plan);
    let code = &after.blocks[0].text.text;
    assert_eq!(code, "    line1\n    line2\n\n    last");
    roundtrip(&after, "code multiline tab");
    let plan = flow::tab(&after, &plan.selection_after, true).unwrap();
    let back = apply(&after, &plan);
    assert_eq!(back.export(), doc.export());
    roundtrip(&back, "code multiline shift-tab");
}

#[test]
fn backspace_list_merge_exit_and_break_removal() {
    // 非首项项首退格并入前项
    let doc = import("- a\n- b\n").unwrap();
    let b = first_para_of_item(&doc, 0, 1, 0);
    let plan = flow::backspace(&doc, &caret(b))
        .unwrap()
        .expect("merge rule");
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "- ab\n");
    assert_eq!(plan.selection_after.caret.offset, 1);
    roundtrip(&after, "list backspace merge");
    // 非项首 offset 不命中结构规则
    let a_mid = first_para_of_item(&doc, 0, 0, 1);
    assert!(flow::backspace(&doc, &caret(a_mid)).unwrap().is_none());

    // 顶层首项退格退出列表为段落
    let plan = flow::backspace(&doc, &caret(first_para_of_item(&doc, 0, 0, 0)))
        .unwrap()
        .expect("exit list");
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a\n\n- b\n");
    assert!(matches!(after.blocks[0].kind, BlockKind::Paragraph));
    roundtrip(&after, "list first item backspace exit");

    // 嵌套项退格反缩进
    let doc = import("- a\n  - b\n- c\n").unwrap();
    // 找嵌套项段落
    let plan = flow::backspace(
        &doc,
        &caret(DocPos {
            block: doc.blocks[0].id,
            path: path(&[0, 1, 0, 0]),
            offset: 0,
        }),
    )
    .unwrap()
    .expect("nested outdent");
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "- a\n- b\n- c\n");
    roundtrip(&after, "nested item backspace outdent");

    // 引用首段段首退格退出顶层容器
    let doc = import("> a\n>\n> b\n").unwrap();
    let first = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Text)),
        offset: 0,
    };
    let plan = flow::backspace(&doc, &caret(first))
        .unwrap()
        .expect("quote exit");
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a\n\n> b\n");
    assert!(matches!(after.blocks[0].kind, BlockKind::Paragraph));
    assert!(matches!(after.blocks[1].kind, BlockKind::Blockquote { .. }));
    roundtrip(&after, "quote backspace exit");

    // 任意块首退格删除前一分隔线
    let doc = import("a\n\n---\n\nb\n").unwrap();
    let b = top_pos(&doc, 2, 0);
    let plan = flow::backspace(&doc, &caret(b))
        .unwrap()
        .expect("remove break");
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a\n\nb\n");
    roundtrip(&after, "backspace removes thematic break");
}

// ---------------------------------------------------------------------------
// 块转换 / 插入块 / 输入规则
// ---------------------------------------------------------------------------

fn convert(doc: &RichDoc, selection: &DocSelection, target: BlockTarget) -> RichDoc {
    let plan = set_block_kind(doc, selection, None, target).unwrap();
    assert_eq!(plan.kind, EditKind::Structure);
    let after = apply(doc, &plan);
    roundtrip(&after, &format!("convert {target:?}"));
    after
}

#[test]
fn convert_text_blocks_matrix() {
    let doc = import("hello **b**\n").unwrap();
    let sel = caret(top_pos(&doc, 0, 3));
    let heading = convert(&doc, &sel, BlockTarget::Heading(2));
    assert_eq!(heading.export(), "## hello **b**\n");
    assert_eq!(
        convert(
            &heading,
            &caret(top_pos(&heading, 0, 0)),
            BlockTarget::Paragraph
        )
        .export(),
        "hello **b**\n"
    );
    assert_eq!(
        convert(&doc, &sel, BlockTarget::BulletList).export(),
        "- hello **b**\n"
    );
    assert_eq!(
        convert(&doc, &sel, BlockTarget::OrderedList).export(),
        "1. hello **b**\n"
    );
    assert_eq!(
        convert(&doc, &sel, BlockTarget::TaskList).export(),
        "- [ ] hello **b**\n"
    );
    assert_eq!(
        convert(&doc, &sel, BlockTarget::Blockquote).export(),
        "> hello **b**\n"
    );
    assert_eq!(
        convert(&doc, &sel, BlockTarget::CodeBlock).export(),
        "```\nhello b\n```\n"
    );

    // 含行内对象不能转代码块
    let doc = import("a $x^2$ b\n").unwrap();
    assert!(matches!(
        set_block_kind(
            &doc,
            &caret(top_pos(&doc, 0, 0)),
            None,
            BlockTarget::CodeBlock
        ),
        Err(EditError::Unsupported(_))
    ));
    // 空段落转换
    let empty_doc = import("").unwrap();
    assert!(
        set_block_kind(
            &empty_doc,
            &caret(DocPos::start()),
            None,
            BlockTarget::Paragraph
        )
        .is_err()
    );
}

#[test]
fn convert_code_list_quote_matrix() {
    let code = import("```rust\na\nb\n```\n").unwrap();
    let sel = caret(top_pos(&code, 0, 0));
    assert_eq!(
        convert(&code, &sel, BlockTarget::Paragraph).export(),
        "a  \nb\n"
    );
    assert!(matches!(
        set_block_kind(&code, &sel, None, BlockTarget::Heading(1)),
        Err(EditError::Unsupported(_))
    ));
    assert_eq!(
        convert(&code, &sel, BlockTarget::BulletList).export(),
        "- a\n- b\n"
    );
    assert_eq!(
        convert(&code, &sel, BlockTarget::OrderedList).export(),
        "1. a\n2. b\n"
    );
    assert_eq!(
        convert(&code, &sel, BlockTarget::Blockquote).export(),
        "> a\n>\n> b\n"
    );
    let same = convert(&code, &sel, BlockTarget::CodeBlock);
    assert_eq!(same.export(), code.export());

    let single = import("```\nhello\n```\n").unwrap();
    assert_eq!(
        convert(
            &single,
            &caret(top_pos(&single, 0, 0)),
            BlockTarget::Heading(3)
        )
        .export(),
        "### hello\n"
    );

    let list = import("- a\n- b\n").unwrap();
    let lsel = caret(first_para_of_item(&list, 0, 0, 0));
    assert_eq!(
        convert(&list, &lsel, BlockTarget::Paragraph).export(),
        "a\n\nb\n"
    );
    assert_eq!(
        convert(&list, &lsel, BlockTarget::OrderedList).export(),
        "1. a\n2. b\n"
    );
    assert_eq!(
        convert(&list, &lsel, BlockTarget::TaskList).export(),
        "- [ ] a\n- [ ] b\n"
    );
    // 其余目标走容器内局部转换（Phase-20 M2）：只改当前项内段落，不脱出容器。
    assert_eq!(
        convert(&list, &lsel, BlockTarget::Heading(2)).export(),
        "-\n  ## a\n- b\n"
    );
    assert_eq!(
        convert(&list, &lsel, BlockTarget::Blockquote).export(),
        "-\n  > a\n- b\n"
    );
    assert_eq!(
        convert(&list, &lsel, BlockTarget::CodeBlock).export(),
        "-\n  ```\n  a\n  ```\n- b\n"
    );

    let tasks = import("- [x] done\n- [ ] todo\n").unwrap();
    let tsel = caret(first_para_of_item(&tasks, 0, 0, 0));
    assert_eq!(
        convert(&tasks, &tsel, BlockTarget::BulletList).export(),
        "- done\n- todo\n"
    );
    assert_eq!(
        convert(&tasks, &tsel, BlockTarget::OrderedList).export(),
        "1. done\n2. todo\n"
    );
    let ordered = import("3. x\n4. y\n").unwrap();
    let osel = caret(first_para_of_item(&ordered, 0, 0, 0));
    assert_eq!(
        convert(&ordered, &osel, BlockTarget::OrderedList).export(),
        "3. x\n4. y\n"
    );
    assert_eq!(
        convert(&ordered, &osel, BlockTarget::BulletList).export(),
        "- x\n- y\n"
    );
}

#[test]
fn convert_quote_callout_matrix() {
    let quote = import("> [!NOTE] 标题\n> a **b**\n>\n> c\n").unwrap();
    let sel = caret(DocPos {
        block: quote.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Text)),
        offset: 0,
    });
    let para = convert(&quote, &sel, BlockTarget::Paragraph);
    assert_eq!(para.export(), "a **b**\n\nc\n");
    assert_eq!(
        convert(&quote, &sel, BlockTarget::Blockquote).export(),
        "> a **b**\n>\n> c\n"
    );
    // 其余目标在容器内局部转换（Phase-20 M2）：只改当前段，不脱出引用。
    assert_eq!(
        convert(&quote, &sel, BlockTarget::Heading(2)).export(),
        "> [!NOTE] 标题\n> ## a **b**\n>\n> c\n"
    );
    assert_eq!(
        convert(&quote, &sel, BlockTarget::BulletList).export(),
        "> [!NOTE] 标题\n> - a **b**\n>\n> c\n"
    );
    assert_eq!(
        convert(&quote, &sel, BlockTarget::CodeBlock).export(),
        "> [!NOTE] 标题\n> ```\n> a b\n> ```\n>\n> c\n"
    );
    let plain = import("> a\n>\n> b\n").unwrap();
    let psel = caret(DocPos {
        block: plain.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Text)),
        offset: 0,
    });
    assert_eq!(
        convert(&plain, &psel, BlockTarget::Paragraph).export(),
        "a\n\nb\n"
    );
}

#[test]
fn multi_block_convert_and_cleanup_single_undo() {
    let mut editor = RichEditor::from_source("第一段\n\n第二段\n").unwrap();
    editor.select_all();
    editor
        .set_block_kind(BlockTarget::BulletList, None)
        .unwrap();
    assert_eq!(editor.export(), "- 第一段\n- 第二段\n");
    assert_eq!(editor.doc.blocks.len(), 1);
    assert!(matches!(editor.doc.blocks[0].kind, BlockKind::List { .. }));
    assert_eq!(editor.doc.blocks[0].children.len(), 2);
    roundtrip(&editor.doc, "multi block list");
    assert!(editor.undo());
    assert_eq!(editor.export(), "第一段\n\n第二段\n");
    assert!(editor.redo());
    editor.set_block_kind(BlockTarget::Paragraph, None).unwrap();
    assert_eq!(editor.export(), "第一段\n\n第二段\n");

    // cleanup + 转换一步事务
    let mut editor = RichEditor::from_source("hello\n").unwrap();
    editor.select_caret(top_pos(&editor.doc, 0, 0));
    editor.type_text("# ").unwrap();
    // 文本现在是 "# hello"，光标 offset 2；cleanup 0..2 转标题
    let caret_pos = editor.doc_selection().caret.clone();
    assert_eq!(caret_pos.offset, 2);
    let cleanup = DocSelection::new(
        DocPos {
            offset: 0,
            ..caret_pos.clone()
        },
        DocPos {
            offset: 2,
            ..caret_pos.clone()
        },
    );
    let plan = set_block_kind(
        &editor.doc,
        &editor.doc_selection(),
        Some(cleanup),
        BlockTarget::Heading(1),
    )
    .unwrap();
    assert_eq!(plan.doc_after.export(), "# hello\n");
    assert_eq!(plan.selection_after.caret.offset, 0);
    editor.apply(plan);
    assert!(matches!(
        editor.doc.blocks[0].kind,
        BlockKind::Heading { level: 1 }
    ));
    roundtrip(&editor.doc, "cleanup convert");
    assert!(editor.undo());
    assert_eq!(editor.export(), "\\# hello\n");
    assert!(matches!(editor.doc.blocks[0].kind, BlockKind::Paragraph));
    assert!(editor.undo());
    assert_eq!(editor.export(), "hello\n");
}

#[test]
fn insert_blocks_shapes_and_carets() {
    // 空文档插入各块
    let empty = import("").unwrap();
    let sentinel = caret(DocPos::start());

    let plan = insert_block(&empty, &sentinel, None, InsertBlock::CodeBlock).unwrap();
    let code = apply(&empty, &plan);
    assert_eq!(code.export(), "```\n\n```");
    assert!(matches!(code.blocks[0].kind, BlockKind::CodeBlock { .. }));
    assert_eq!(plan.selection_after.caret.path, PlacePath::Text);
    roundtrip(&code, "insert empty code");

    let plan = insert_block(&empty, &sentinel, None, InsertBlock::MathBlock).unwrap();
    let math = apply(&empty, &plan);
    assert_eq!(math.export(), "$$\n\n$$");
    assert!(matches!(math.blocks[0].kind, BlockKind::MathBlock { ref tex } if tex.is_empty()));
    roundtrip(&math, "insert empty math");

    let plan = insert_block(&empty, &sentinel, None, InsertBlock::Callout).unwrap();
    let callout = apply(&empty, &plan);
    assert!(matches!(
        callout.blocks[0].kind,
        BlockKind::Blockquote { callout: Some(_) }
    ));
    assert_eq!(callout.blocks[0].children.len(), 1);
    assert_eq!(
        plan.selection_after.caret.path,
        PlacePath::Child(0, Box::new(PlacePath::Text))
    );
    assert_eq!(callout.export(), "> [!NOTE]\n>");
    roundtrip(&callout, "insert empty callout");

    let plan = insert_block(&empty, &sentinel, None, InsertBlock::Image).unwrap();
    let image = apply(&empty, &plan);
    assert!(matches!(image.blocks[0].kind, BlockKind::Image { .. }));
    assert_eq!(image.export(), "![]()");
    roundtrip(&image, "insert empty image");

    let plan = insert_block(&empty, &sentinel, None, InsertBlock::Table { cols: 3 }).unwrap();
    let table = apply(&empty, &plan);
    assert_eq!(
        table.export(),
        "|  |  |  |\n| --- | --- | --- |\n|  |  |  |"
    );
    assert_eq!(plan.selection_after.caret.path, PlacePath::Cell(0));
    roundtrip(&table, "insert empty table");

    // 光标在段落中间插入：前段留原块、新块居中、尾段成新 Paragraph
    let doc = import("hello world\n").unwrap();
    let sel = caret(top_pos(&doc, 0, 5));
    let plan = insert_block(&doc, &sel, None, InsertBlock::CodeBlock).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "hello\n\n```\n\n```\n\n&#32;world\n");
    assert!(matches!(after.blocks[0].kind, BlockKind::Paragraph));
    assert!(matches!(after.blocks[1].kind, BlockKind::CodeBlock { .. }));
    assert!(matches!(after.blocks[2].kind, BlockKind::Paragraph));
    assert_eq!(plan.selection_after.caret.block, after.blocks[1].id);
    roundtrip(&after, "insert code mid paragraph");

    // 分隔线插入：分隔线后新空段落落光标
    let doc = import("hello world\n").unwrap();
    let sel = caret(top_pos(&doc, 0, 5));
    let plan = insert_block(&doc, &sel, None, InsertBlock::ThematicBreak).unwrap();
    let after = apply(&doc, &plan);
    assert!(matches!(after.blocks[1].kind, BlockKind::ThematicBreak));
    assert_eq!(plan.selection_after.caret.block, after.blocks[2].id);
    assert!(matches!(after.blocks[2].kind, BlockKind::Paragraph));
    assert_eq!(after.export(), "hello\n\n---\n\n&#32;world\n");
    roundtrip(&after, "insert thematic break");

    // 空段落占位直接替换
    let doc = import("x\n").unwrap();
    let para_end = top_pos(&doc, 0, 1);
    let after_split = apply(&doc, &flow::enter(&doc, &caret(para_end), false).unwrap());
    let blank_pos = DocPos {
        block: after_split.blocks[1].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let plan = insert_block(
        &after_split,
        &caret(blank_pos),
        None,
        InsertBlock::Table { cols: 2 },
    )
    .unwrap();
    let after = apply(&after_split, &plan);
    assert_eq!(after.blocks.len(), 2);
    assert!(matches!(after.blocks[1].kind, BlockKind::Table { .. }));
    assert_eq!(plan.selection_after.caret.path, PlacePath::Cell(0));
    roundtrip(&after, "replace blank paragraph with table");

    // 容器内插入（Phase-20 M2）：列表项段落中间插入代码块，结果留在项内并往返一致。
    let list = import("- abc\n").unwrap();
    let lsel = caret(first_para_of_item(&list, 0, 0, 1));
    let plan = insert_block(&list, &lsel, None, InsertBlock::CodeBlock)
        .expect("nested insert into list item");
    let after = apply(&list, &plan);
    assert!(
        after.blocks[0].children[0]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::CodeBlock { .. })),
        "code block nested inside list item: {:?}",
        after.blocks[0].children[0].children
    );
    assert_eq!(plan.selection_after.caret.block, after.blocks[0].id);
    roundtrip(&after, "nested insert code");
}

#[test]
fn rules_prefix_fullwidth_and_two_step_undo() {
    type RuleCase<'a> = (&'a str, BlockTarget, Option<u32>, Option<bool>, &'a str);
    let cases: &[RuleCase] = &[
        ("# ", BlockTarget::Heading(1), None, None, "# hello"),
        (
            "###### ",
            BlockTarget::Heading(6),
            None,
            None,
            "###### hello",
        ),
        ("- ", BlockTarget::BulletList, None, None, "- hello"),
        ("* ", BlockTarget::BulletList, None, None, "- hello"),
        ("+ ", BlockTarget::BulletList, None, None, "- hello"),
        ("1. ", BlockTarget::OrderedList, Some(1), None, "1. hello"),
        ("3) ", BlockTarget::OrderedList, Some(3), None, "3. hello"),
        ("> ", BlockTarget::Blockquote, None, None, "> hello"),
        (
            "- [ ] ",
            BlockTarget::TaskList,
            None,
            Some(false),
            "- [ ] hello",
        ),
        (
            "- [x] ",
            BlockTarget::TaskList,
            None,
            Some(true),
            "- [x] hello",
        ),
        (
            "[ ] ",
            BlockTarget::TaskList,
            None,
            Some(false),
            "- [ ] hello",
        ),
        ("＃ ", BlockTarget::Heading(1), None, None, "# hello"),
        ("＞ ", BlockTarget::Blockquote, None, None, "> hello"),
        ("－ ", BlockTarget::BulletList, None, None, "- hello"),
        ("１． ", BlockTarget::OrderedList, Some(1), None, "1. hello"),
        ("２） ", BlockTarget::OrderedList, Some(2), None, "2. hello"),
        ("２。 ", BlockTarget::OrderedList, Some(2), None, "2. hello"),
        (
            "－ ［x］　",
            BlockTarget::TaskList,
            None,
            Some(true),
            "- [x] hello",
        ),
    ];
    for &(marker, target, start, checked, expected) in cases {
        let mut editor = RichEditor::from_source("hello").unwrap();
        editor.select_caret(DocPos {
            block: editor.doc.blocks[0].id,
            path: PlacePath::Text,
            offset: 0,
        });
        editor.type_text(marker).unwrap();
        let caret_pos = editor.doc_selection().caret.clone();
        let rule = detect(&editor.doc, &caret_pos)
            .unwrap_or_else(|| panic!("marker {marker:?} must trigger"));
        assert_eq!(rule.target, target, "marker {marker:?}");
        assert_eq!(rule.trigger, RuleTrigger::Type);
        assert_eq!(rule.ordered_start, start, "marker {marker:?}");
        assert_eq!(rule.task_checked, checked, "marker {marker:?}");
        assert_eq!(
            &editor.doc.blocks[0].text.text[rule.marker.clone()],
            marker,
            "marker {marker:?}"
        );
        let plan =
            apply_block_rule(&editor.doc, &editor.doc_selection(), &caret_pos, &rule).unwrap();
        assert_eq!(plan.doc_after.export(), expected, "marker {marker:?}");
        editor.apply(plan);
        roundtrip(&editor.doc, marker);
        // 两段撤销：第一次退转换、第二次退前缀输入
        assert!(editor.undo());
        let with_marker = format!("{marker}hello");
        assert_eq!(
            editor.doc.blocks[0].text.text, with_marker,
            "marker {marker:?} first undo"
        );
        assert!(matches!(editor.doc.blocks[0].kind, BlockKind::Paragraph));
        assert!(editor.undo());
        assert_eq!(editor.export(), "hello", "marker {marker:?} second undo");
    }

    // 不触发：7 个 #、非行首、光标不在标记后、带行内对象与加粗标记
    let mut editor = RichEditor::from_source("hello").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    });
    editor.type_text("####### ").unwrap();
    assert!(detect_block_rule(&editor.doc, &editor.doc_selection().caret).is_none());

    let doc = import("**# **hello\n").unwrap();
    let caret_pos = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 2,
    };
    // 标记是粗体 → 不触发（# 后空格在 offset2）
    assert!(detect_block_rule(&doc, &caret_pos).is_none());

    let doc = import("a $x$ # \n").unwrap();
    assert!(
        detect_block_rule(
            &doc,
            &DocPos {
                block: doc.blocks[0].id,
                path: PlacePath::Text,
                offset: doc.blocks[0].text.text.len()
            }
        )
        .is_none()
    );

    let heading = import("# hello\n").unwrap();
    assert!(
        detect_block_rule(
            &heading,
            &DocPos {
                block: heading.blocks[0].id,
                path: PlacePath::Text,
                offset: 2
            }
        )
        .is_none()
    );
    let list = import("- # hello\n").unwrap();
    let list_pos = first_para_of_item(&list, 0, 0, 2);
    assert!(detect_block_rule(&list, &list_pos).is_none());
    let quoted = import("> # hello\n").unwrap();
    assert!(
        detect_block_rule(
            &quoted,
            &DocPos {
                block: quoted.blocks[0].id,
                path: PlacePath::Child(0, Box::new(PlacePath::Text)),
                offset: 2
            }
        )
        .is_none()
    );
    let code = import("```\n# hello\n```\n").unwrap();
    assert!(
        detect_block_rule(
            &code,
            &DocPos {
                block: code.blocks[0].id,
                path: PlacePath::Text,
                offset: 2
            }
        )
        .is_none()
    );
    let table = import("| a |\n| --- |\n| # x |\n").unwrap();
    assert!(
        detect_block_rule(
            &table,
            &DocPos {
                block: table.blocks[0].id,
                path: PlacePath::Cell(2),
                offset: 2
            }
        )
        .is_none()
    );
}

#[test]
fn rules_enter_fence_and_thematic_break() {
    // 围栏代码行（整段）→ Enter 规则
    let mut editor = RichEditor::from_source("").unwrap();
    editor.type_text("```rust").unwrap();
    let caret_pos = editor.doc_selection().caret.clone();
    let rule = detect(&editor.doc, &caret_pos).expect("fence rule");
    assert_eq!(rule.target, BlockTarget::CodeBlock);
    assert_eq!(rule.trigger, RuleTrigger::Enter);
    assert_eq!(rule.code_lang.as_deref(), Some("rust"));
    let plan = apply_block_rule(&editor.doc, &editor.doc_selection(), &caret_pos, &rule).unwrap();
    assert!(matches!(
        plan.doc_after.blocks[0].kind,
        BlockKind::CodeBlock { lang: Some(ref lang) } if lang == "rust"
    ));
    editor.apply(plan);
    assert_eq!(editor.export(), "```rust\n\n```");
    roundtrip(&editor.doc, "fence rule");
    assert!(editor.undo());
    assert_eq!(editor.export(), "\\`\\`\\`rust");
    assert!(editor.undo());
    assert_eq!(editor.export(), "");

    // 分隔线规则：非首块触发
    let mut editor = RichEditor::from_source("intro").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    });
    editor.enter(false).unwrap();
    // 现在是两个段落，光标在第二空段
    editor.type_text("---").unwrap();
    let caret_pos = editor.doc_selection().caret.clone();
    let rule = detect(&editor.doc, &caret_pos).expect("thematic rule");
    assert_eq!(rule.target, BlockTarget::ThematicBreak);
    assert_eq!(rule.trigger, RuleTrigger::Enter);
    let plan = apply_block_rule(&editor.doc, &editor.doc_selection(), &caret_pos, &rule).unwrap();
    let after = &plan.doc_after;
    assert_eq!(after.export(), "intro\n\n---");
    assert!(matches!(after.blocks[1].kind, BlockKind::ThematicBreak));
    assert!(matches!(after.blocks[2].kind, BlockKind::Paragraph));
    roundtrip(after, "thematic rule");
    editor.apply(plan);
    assert!(editor.undo());
    assert_eq!(editor.export(), "intro\n\n\\-\\-\\-");
    assert!(matches!(editor.doc.blocks[1].kind, BlockKind::Paragraph));

    // 首块段落里的 --- 不触发（避免与 frontmatter 歧义）
    let mut editor = RichEditor::from_source("").unwrap();
    editor.type_text("---").unwrap();
    assert!(detect_block_rule(&editor.doc, &editor.doc_selection().caret).is_none());
    // 混合标记不触发
    let mut editor = RichEditor::from_source("").unwrap();
    editor.type_text("-*-").unwrap();
    assert!(detect_block_rule(&editor.doc, &editor.doc_selection().caret).is_none());
}

// ---------------------------------------------------------------------------
// pending marks / 键入继承 / 跨叶格式
// ---------------------------------------------------------------------------

#[test]
fn pending_marks_and_typing_inheritance() {
    // 空选区设待定样式 → 连续键入保持；撤销后清除
    let mut editor = RichEditor::from_source("hello").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    });
    editor.toggle_pending(FormatMark::Bold);
    assert!(editor.pending_marks.as_ref().is_some_and(|m| m.bold));
    editor.type_text("x").unwrap();
    editor.type_text("y").unwrap();
    assert_eq!(editor.export(), "hello**xy**");
    roundtrip(&editor.doc, "pending bold typing");
    // 连续删除保留待定
    editor.delete_backward().unwrap();
    editor.delete_backward().unwrap();
    editor.type_text("z").unwrap();
    assert_eq!(editor.export(), "hello**z**");
    roundtrip(&editor.doc, "pending survives delete");
    // 撤销清待定
    assert!(editor.undo());
    assert!(editor.pending_marks.is_none());

    // 在已有粗体 run 内键入继承粗体
    let mut editor = RichEditor::from_source("**bold** tail").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 4,
    });
    assert!(editor.effective_marks().bold);
    editor.type_text("x").unwrap();
    assert_eq!(editor.export(), "**boldx** tail");
    roundtrip(&editor.doc, "inherit bold");

    // pending 关闭继承来的样式
    editor.toggle_pending(FormatMark::Bold);
    editor.type_text("y").unwrap();
    assert_eq!(editor.export(), "**boldx**y tail");
    roundtrip(&editor.doc, "pending disables inherited bold");

    // 选中普通文本替换：删除后按光标前字符继承
    let mut editor = RichEditor::from_source("**abc**def").unwrap();
    let block_id = editor.doc.blocks[0].id;
    editor.select(
        DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: 3,
        },
        DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: 6,
        },
    );
    editor.type_text("X").unwrap();
    assert_eq!(editor.export(), "**abcX**");
    roundtrip(&editor.doc, "replace selection inherit previous run");

    // 选中句首整段替换：前面无字符 → plain
    let mut editor = RichEditor::from_source("**abc**def").unwrap();
    let block_id = editor.doc.blocks[0].id;
    editor.select(
        DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: 6,
        },
    );
    editor.type_text("Z").unwrap();
    assert_eq!(editor.export(), "Z");
    roundtrip(&editor.doc, "replace from start plain");

    // IME 提交独立步 + pending 生效；set_selection / clear_pending 清除
    let mut editor = RichEditor::from_source("hello").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    });
    editor.toggle_pending(FormatMark::Italic);
    editor.ime_commit("中").unwrap();
    assert_eq!(editor.export(), "hello*中*");
    assert_eq!(editor.history.undo_steps(), 1);
    roundtrip(&editor.doc, "ime pending italic");
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    });
    assert!(editor.pending_marks.is_none());
    editor.toggle_pending(FormatMark::Bold);
    editor.clear_pending();
    editor.type_text("x").unwrap();
    assert_eq!(editor.export(), "hellox*中*");
    roundtrip(&editor.doc, "pending cleared");

    // 空文档首个输入同样应用待定样式；代码块内忽略 pending
    let mut editor = RichEditor::from_source("").unwrap();
    editor.toggle_pending(FormatMark::Bold);
    editor.type_text("Hi").unwrap();
    assert_eq!(editor.export(), "**Hi**");
    roundtrip(&editor.doc, "empty doc pending bold");

    let mut editor = RichEditor::from_source("```\ncode\n```\n").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 4,
    });
    editor.toggle_pending(FormatMark::Bold);
    assert!(editor.pending_marks.is_none());
    editor.type_text("x").unwrap();
    assert_eq!(editor.export(), "```\ncodex\n```\n");
    roundtrip(&editor.doc, "code block ignores pending");
}

#[test]
fn cross_leaf_format_and_single_leaf_rules() {
    // 跨标题 + 段落加粗
    let doc = import("# 标题\n\n段落 **粗** 结尾\n").unwrap();
    let start = doc.start_pos();
    let end = doc.end_pos();
    let plan = toggle_format(&doc, &DocSelection::new(start, end), FormatMark::Bold).unwrap();
    let after = apply(&doc, &plan);
    for leaf in after.editable_leaves() {
        let text = after.text_at(&leaf.0).unwrap();
        assert!(
            text.runs.iter().all(|run| run.marks.bold),
            "leaf not bold: {text:?}"
        );
    }
    roundtrip(&after, "cross leaf bold");
    assert_eq!(
        plan.selection_after,
        DocSelection::new(doc.start_pos(), doc.end_pos())
    );

    // 再切一次：全关
    let plan = toggle_format(
        &after,
        &DocSelection::new(after.start_pos(), after.end_pos()),
        FormatMark::Bold,
    )
    .unwrap();
    let off = apply(&after, &plan);
    for leaf in off.editable_leaves() {
        let text = off.text_at(&leaf.0).unwrap();
        assert!(text.runs.iter().all(|run| !run.marks.bold));
    }
    roundtrip(&off, "cross leaf bold off");

    // 跨代码块 + 段落：代码块跳过，段落生效
    let doc = import("```\ncode\n```\n\npara\n").unwrap();
    let plan = toggle_format(
        &doc,
        &DocSelection::new(doc.start_pos(), doc.end_pos()),
        FormatMark::Italic,
    )
    .unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "```\ncode\n```\n\n*para*\n");
    roundtrip(&after, "cross code skip");

    // 仅代码块 → Unsupported
    let code = import("```\ncode\n```\n").unwrap();
    assert!(matches!(
        toggle_format(
            &code,
            &DocSelection::new(code.start_pos(), code.end_pos()),
            FormatMark::Bold
        ),
        Err(EditError::Unsupported(_))
    ));
    // 仅行内对象选区 → Unsupported（单叶既有规则）
    let obj = import("a $x$ b\n").unwrap();
    // 对象占位 offset 2..5
    let sel = DocSelection::new(
        DocPos {
            block: obj.blocks[0].id,
            path: PlacePath::Text,
            offset: 2,
        },
        DocPos {
            block: obj.blocks[0].id,
            path: PlacePath::Text,
            offset: 5,
        },
    );
    assert!(matches!(
        toggle_format(&obj, &sel, FormatMark::Bold),
        Err(EditError::Unsupported(_))
    ));
}

// ---------------------------------------------------------------------------
// 链接命令 / 行内对象 / callout
// ---------------------------------------------------------------------------

#[test]
fn apply_link_selection_caret_new_and_errors() {
    // 非空选区设链接 + title
    let doc = import("hello world\n").unwrap();
    let id = doc.blocks[0].id;
    let sel = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 5,
        },
    );
    let plan = apply_link(&doc, &sel, None, Some("https://e.com"), Some("标题")).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "[hello](https://e.com \"标题\") world\n");
    assert_eq!(plan.selection_after, sel);
    roundtrip(&after, "apply link selection");

    // url/title 含换行拒绝（审计 27·5）：写出真实换行会破坏 `[t](url)` 投影
    assert!(matches!(
        apply_link(&doc, &sel, None, Some("http://x\ny"), None),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        apply_link(&doc, &sel, None, Some("https://e.com"), Some("t\ntitle")),
        Err(EditError::InvalidText(_))
    ));

    // 替换文字保留原样式（粗体）
    let doc = import("**hello** world\n").unwrap();
    let id = doc.blocks[0].id;
    let sel = DocSelection::new(
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 5,
        },
    );
    let plan = apply_link(&doc, &sel, Some("hi"), Some("https://e.com"), None).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "[**hi**](https://e.com) world\n");
    roundtrip(&after, "apply link replaces text with marks");

    // 光标在链接内：修改文字/URL/标题
    let doc = import("[hello](https://e.com \"t\")\n").unwrap();
    let id = doc.blocks[0].id;
    let caret_pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    };
    let plan = apply_link(
        &doc,
        &caret(caret_pos.clone()),
        Some("world"),
        Some("https://x.test"),
        Some("new"),
    )
    .unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "[world](https://x.test \"new\")\n");
    roundtrip(&after, "edit existing link");

    // 光标在链接内：url 空移除链接保留文字
    let plan = apply_link(&doc, &caret(caret_pos), None, None, None).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "hello\n");
    roundtrip(&after, "remove link by empty url");

    // 引用链接转行内
    let doc = import("[ref][id]\n\n[id]: https://e.com\n").unwrap();
    let id0 = doc.blocks[0].id;
    let link_pos = DocPos {
        block: id0,
        path: PlacePath::Text,
        offset: 1,
    };
    let plan = apply_link(&doc, &caret(link_pos), None, Some("https://new.test"), None).unwrap();
    let after = apply(&doc, &plan);
    assert!(after.export().starts_with("[ref](https://new.test)"));
    let text = after.text_at(&after.start_pos()).unwrap();
    assert!(matches!(
        text.runs.iter().find(|r| r.range.start == 0).unwrap().marks.link,
        Some(aimio_markdown::document::LinkTarget::Inline { ref url, title: None }) if url == "https://new.test"
    ));
    roundtrip(&after, "ref link to inline");

    // 空选区不在链接内 + text 新建
    let doc = import("ab\n").unwrap();
    let id = doc.blocks[0].id;
    let plan = apply_link(
        &doc,
        &caret(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 1,
        }),
        Some("NEW"),
        Some("https://n.test"),
        None,
    )
    .unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a[NEW](https://n.test)b\n");
    assert_eq!(plan.selection_after.caret.offset, 4);
    roundtrip(&after, "new link at caret");

    // 拒绝：空选区无文字 / 跨叶 / 行内对象 / 代码块 / 空文档无文字
    assert!(matches!(
        apply_link(
            &doc,
            &caret(DocPos {
                block: id,
                path: PlacePath::Text,
                offset: 1
            }),
            None,
            Some("u"),
            None
        ),
        Err(EditError::Unsupported(_))
    ));
    let multi = import("a\n\nb\n").unwrap();
    assert!(matches!(
        apply_link(
            &multi,
            &DocSelection::new(multi.start_pos(), multi.end_pos()),
            None,
            Some("u"),
            None
        ),
        Err(EditError::Unsupported(_))
    ));
    let obj = import("a $x$ b\n").unwrap();
    let oid = obj.blocks[0].id;
    assert!(matches!(
        apply_link(
            &obj,
            &DocSelection::new(
                DocPos {
                    block: oid,
                    path: PlacePath::Text,
                    offset: 0
                },
                DocPos {
                    block: oid,
                    path: PlacePath::Text,
                    offset: 7
                }
            ),
            None,
            Some("u"),
            None
        ),
        Err(EditError::Unsupported(_))
    ));
    let code = import("```\ncode\n```\n").unwrap();
    assert!(matches!(
        apply_link(
            &code,
            &caret(DocPos {
                block: code.blocks[0].id,
                path: PlacePath::Text,
                offset: 0
            }),
            Some("x"),
            Some("u"),
            None
        ),
        Err(EditError::Unsupported(_))
    ));
    let empty = import("").unwrap();
    assert!(matches!(
        apply_link(&empty, &caret(DocPos::start()), None, Some("u"), None),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn callout_head_and_inline_object_edits() {
    assert_eq!(
        format_head(CalloutKind::Warning, Some(" 警告 ")),
        "[!WARNING] 警告"
    );
    assert_eq!(format_head(CalloutKind::Tip, None), "[!TIP]");
    assert_eq!(
        parse_head("[!note] 标题"),
        Some((
            CalloutKind::Note,
            CalloutFold::None,
            Some("标题".to_owned())
        ))
    );
    assert_eq!(parse_head("[!BOGUS]"), None);

    let doc = import("> [!NOTE] 旧标题\n> 正文\n").unwrap();
    let block_id = doc.blocks[0].id;
    let sel = caret(doc.start_pos());
    let plan = set_callout_head(
        &doc,
        block_id,
        Some((CalloutKind::Warning, Some("新标题"))),
        &sel,
    )
    .unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "> [!WARNING] 新标题\n> 正文\n");
    roundtrip(&after, "set callout head");
    let plan = set_callout_head(&after, block_id, None, &sel).unwrap();
    let plain = apply(&after, &plan);
    assert_eq!(plain.export(), "> 正文\n");
    roundtrip(&plain, "remove callout head");
    assert!(matches!(
        set_callout_head(
            &plain,
            block_id,
            Some((CalloutKind::Note, Some("a\nb"))),
            &sel
        ),
        Err(EditError::InvalidText(_))
    ));
    let para = import("x\n").unwrap();
    assert!(matches!(
        set_callout_head(
            &para,
            para.blocks[0].id,
            Some((CalloutKind::Note, None)),
            &caret(para.start_pos())
        ),
        Err(EditError::Unsupported(_))
    ));

    // 行内图片 title/edit
    let doc = import("a ![alt](old.png \"T\") b\n").unwrap();
    let id = doc.blocks[0].id;
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    };
    let plan = set_inline_image_full(&doc, &pos, "new.png", "新 alt", Some("新题")).unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a ![新 alt](new.png \"新题\") b\n");
    roundtrip(&after, "inline image full");
    let plan = set_inline_image_full(&after, &pos, "new.png", "新 alt", None).unwrap();
    let cleared = apply(&after, &plan);
    assert_eq!(cleared.export(), "a ![新 alt](new.png) b\n");
    roundtrip(&cleared, "inline image clear title");

    // 行内引用图
    let doc = import("a ![alt][id] b\n\n[id]: pic.png\n").unwrap();
    let id = doc.blocks[0].id;
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    };
    let plan = set_inline_image_ref(&doc, &pos, "id", Some("id"), "新图").unwrap();
    let after = apply(&doc, &plan);
    assert_eq!(after.export(), "a ![新图][id] b\n\n[id]: pic.png\n");
    roundtrip(&after, "inline image ref edit");
    assert!(matches!(
        set_inline_image_ref(&after, &pos, "", None, "x"),
        Err(EditError::InvalidText(_))
    ));
}

/// 审计 27·12 fuzz 发现：Markdown 无法表达相邻列表边界（重解析会并回同一列表）。
/// 顶层项 outdent 提升的子列表、转换产物都不得与相邻列表接壤，否则导出↔重导入失真。
#[test]
fn outdent_and_convert_keep_lists_expressible() {
    // 顶层项 outdent：子列表项平铺，不产生相邻顶层列表
    let doc = import("- alpha\n- beta\n  - n1\n  - n2\n\n- tail\n").unwrap();
    let leaves = doc.editable_leaves();
    let (beta, _) = leaves
        .iter()
        .find(|(pos, _)| doc.text_at(pos).is_some_and(|text| text.text == "beta"))
        .cloned()
        .expect("beta leaf");
    let plan = flow::tab(&doc, &DocSelection::caret(beta), true).unwrap();
    let after = apply(&doc, &plan);
    for pair in after.blocks.windows(2) {
        assert!(
            !(matches!(pair[0].kind, BlockKind::List { .. })
                && matches!(pair[1].kind, BlockKind::List { .. })),
            "outdent must not leave adjacent top-level lists"
        );
    }
    roundtrip(&after, "outdent top item with nested list");

    // 段落转列表：与前后相邻列表合并为单块
    let doc = import("- a\n\n- b\n\nmiddle\n").unwrap();
    let middle = doc.blocks.iter().find_map(|block| {
        if matches!(block.kind, BlockKind::Paragraph) && block.text.text == "middle" {
            Some(DocSelection::caret(DocPos {
                block: block.id,
                path: PlacePath::Text,
                offset: 0,
            }))
        } else {
            None
        }
    });
    let sel = middle.expect("middle paragraph");
    let plan = set_block_kind(&doc, &sel, None, BlockTarget::BulletList).unwrap();
    let after = apply(&doc, &plan);
    for pair in after.blocks.windows(2) {
        assert!(
            !(matches!(pair[0].kind, BlockKind::List { .. })
                && matches!(pair[1].kind, BlockKind::List { .. })),
            "convert must merge with adjacent lists"
        );
    }
    roundtrip(&after, "convert paragraph to list beside lists");
}

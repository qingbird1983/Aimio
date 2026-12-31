//! W1 随机编辑不变量 fuzz（确定性伪随机，无外部依赖）。
//!
//! 每步随机选择插入/删除/拆分/格式切换/任务勾选之一，经纯函数规划 + 统一 apply：
//! - 不变量：`check_invariants`（BlockId 唯一、runs 连续合并、对象单字符、代码块无 marks 等）
//! - 语义往返：导出 Markdown 重新导入后语义哈希一致
//! - 撤销/重做：单步 undo→redo 还原当前态；undo 全部回到初始文档；redo 全部回到最终态

use aimio_markdown::document::convert::BlockTarget;
use aimio_markdown::document::convert::InsertBlock;
use aimio_markdown::document::search::find;
use aimio_markdown::document::{
    Align, BlockKind, DocPos, DocSelection, EditError, EditKind, EditPlan, FormatMark, RichDoc,
    RichEditor, TableEdit, apply_link, check_invariants, delete_selection, edit_table, flow,
    import, insert_block, insert_line_break, insert_text, paste_markdown, replace_all,
    replace_match, set_block_kind, split_block, toggle_format, toggle_task,
};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn boundaries(text: &str) -> Vec<usize> {
    let mut out: Vec<usize> = text.char_indices().map(|(index, _)| index).collect();
    out.push(text.len());
    out
}

fn valid_state(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let text = doc.export();
    let reimported = import(text).unwrap_or_else(|error| panic!("{context}: reimport: {error}"));
    if reimported.semantic_hash() != doc.semantic_hash() {
        // 逐块语义哈希（不含 id/source）定位差异；PartialEq 含 id 会掩盖真差异。
        use aimio_markdown::document::semantic_hash;
        let before: Vec<_> = doc.blocks.iter().map(semantic_hash).collect();
        let after: Vec<_> = reimported.blocks.iter().map(semantic_hash).collect();
        // 空段无投影（semantic 序列两边都过滤 blank），zip 按语义序列对齐。
        let is_blank = |block: &&aimio_markdown::document::Block| {
            matches!(block.kind, BlockKind::Paragraph) && block.text.is_empty()
        };
        let doc_sema: Vec<_> = doc.blocks.iter().filter(|b| !is_blank(b)).collect();
        let reimp_sema: Vec<_> = reimported.blocks.iter().filter(|b| !is_blank(b)).collect();
        for (index, (b, a)) in doc_sema.iter().zip(reimp_sema.iter()).enumerate() {
            if semantic_hash(b) != semantic_hash(a) {
                panic!(
                    "{context}: semantic mismatch after export:
{text:?}
SEMANTIC BLOCK {index}:
DOC={:#?}
REIMPORTED={:#?}",
                    b, a
                );
            }
        }
        panic!(
            "{context}: semantic mismatch after export:\n{text:?}\nDOC_HASHES={before:?}\nREIMPORTED_HASHES={after:?}\nDOC_BLOCKS={:#?}",
            doc.blocks
        );
    }
}

fn all_task_items(blocks: &[aimio_markdown::document::Block], out: &mut Vec<u64>) {
    for block in blocks {
        if matches!(block.kind, BlockKind::ListItem { checked: Some(_) }) {
            out.push(block.id);
        }
        all_task_items(&block.children, out);
    }
}

fn random_caret(doc: &RichDoc, rng: &mut Rng) -> DocPos {
    let leaves = doc.editable_leaves();
    let (leaf_start, _) = &leaves[rng.below(leaves.len())];
    let text = doc.text_at(leaf_start).unwrap().text.clone();
    let cuts = boundaries(&text);
    let offset = cuts[rng.below(cuts.len())];
    DocPos {
        offset,
        ..leaf_start.clone()
    }
}

/// 只应用真正改变文档的 plan（无变化不产生历史步，避免 undo/redo 计数失真）。
fn apply_changed(
    editor: &mut RichEditor,
    selection: DocSelection,
    plan: EditPlan,
) -> Result<(), EditError> {
    if plan.doc_after == editor.doc {
        return Err(EditError::EmptySelection);
    }
    editor.selection = editor.doc.source_selection(&selection);
    editor.apply(plan);
    Ok(())
}

fn fuzz_seed(seed: u64, initial_source: &str, iterations: usize) {
    let mut rng = Rng(seed);
    let mut editor = RichEditor::from_source(initial_source).unwrap();
    let initial_doc = editor.doc.clone();
    valid_state(&editor.doc, "initial");
    let tokens = [
        "a", "中", " ", "  ", "\n", "-", "*", "_", "`", "[", "]", "#", "1.", "\\", "&", "<", ">",
        "~", "=", "$", "|", "!", "x", "中文", "**", "~~", "==", "\n\n", "\t", "é", "🚀", "word ",
        " -", "1. ", "`c`", "<kbd>",
    ];
    let mut applied = 0usize;
    let mut rejected = 0usize;

    for step in 0..iterations {
        let leaves = editor.doc.editable_leaves();
        if leaves.is_empty() {
            // 空文档：只做插入。
            editor.type_text("x").unwrap();
            valid_state(&editor.doc, "empty revive");
            applied += 1;
            continue;
        }
        let choice = rng.below(25);
        let result: Result<(), aimio_markdown::document::EditError> = match choice {
            0..=3 => {
                // 随机插入
                let (leaf_start, leaf_end) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                let offset = cuts[rng.below(cuts.len())];
                let pos = DocPos {
                    offset,
                    ..leaf_start.clone()
                };
                let mut token = String::new();
                for _ in 0..=rng.below(2) {
                    token.push_str(tokens[rng.below(tokens.len())]);
                }
                let selection = DocSelection::caret(pos);
                let plan = insert_text(&editor.doc, &selection, &token, EditKind::Typing);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&selection);
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
                .inspect_err(|_| {
                    let _ = leaf_end;
                })
            }
            4..=6 => {
                // 随机删除（含偶发全选）
                let selection = if rng.below(8) == 0 {
                    DocSelection::new(editor.doc.start_pos(), editor.doc.end_pos())
                } else {
                    let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                    let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                    let cuts = boundaries(&text);
                    if cuts.len() < 2 {
                        rejected += 1;
                        continue;
                    }
                    let a = cuts[rng.below(cuts.len())];
                    let b = cuts[rng.below(cuts.len())];
                    let pos_a = DocPos {
                        offset: a,
                        ..leaf_start.clone()
                    };
                    let pos_b = DocPos {
                        offset: b,
                        ..leaf_start.clone()
                    };
                    DocSelection::new(pos_a, pos_b)
                };
                let plan = delete_selection(&editor.doc, &selection, EditKind::Deleting);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&selection);
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            7 => {
                // 拆分块（仅段落/标题中间位置成功）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                if cuts.len() < 3 {
                    rejected += 1;
                    continue;
                }
                let offset = cuts[1 + rng.below(cuts.len() - 2)];
                let pos = DocPos {
                    offset,
                    ..leaf_start.clone()
                };
                let plan = split_block(&editor.doc, &pos);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&DocSelection::caret(pos));
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            8 => {
                // 格式切换（粗/斜/删/亮/码）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                if cuts.len() < 2 {
                    rejected += 1;
                    continue;
                }
                let a = cuts[rng.below(cuts.len())];
                let b = cuts[rng.below(cuts.len())];
                let selection = DocSelection::new(
                    DocPos {
                        offset: a,
                        ..leaf_start.clone()
                    },
                    DocPos {
                        offset: b,
                        ..leaf_start.clone()
                    },
                );
                let marks = [
                    FormatMark::Bold,
                    FormatMark::Italic,
                    FormatMark::Delete,
                    FormatMark::Highlight,
                    FormatMark::Code,
                ];
                let mark = marks[rng.below(marks.len())];
                let plan = toggle_format(&editor.doc, &selection, mark);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&selection);
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            10 => {
                // 拆分块（任意边界：中间/段尾/空段；非法边界由规则拒绝）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                let offset = cuts[rng.below(cuts.len())];
                let selection = DocSelection::caret(DocPos {
                    offset,
                    ..leaf_start.clone()
                });
                let plan = split_block(&editor.doc, &selection.caret);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&selection);
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            11 => {
                // 纯文本粘贴（单/多行/空行分段/代码块换行）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                let offset = cuts[rng.below(cuts.len())];
                let selection = DocSelection::caret(DocPos {
                    offset,
                    ..leaf_start.clone()
                });
                let chunks = ["x", "alpha", "\n", "\n\n", "beta", " ", "中文"];
                let mut paste_text = String::new();
                let count = 1 + rng.below(4);
                for _ in 0..count {
                    paste_text.push_str(chunks[rng.below(chunks.len())]);
                }
                let plan = aimio_markdown::document::paste(&editor.doc, &selection, &paste_text);
                match plan {
                    Ok(plan) => {
                        editor.selection = editor.doc.source_selection(&selection);
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            12 => {
                // 任务勾选（没有任务项则跳过）
                let mut tasks = Vec::new();
                all_task_items(&editor.doc.blocks, &mut tasks);
                if tasks.is_empty() {
                    rejected += 1;
                    continue;
                }
                let id = tasks[rng.below(tasks.len())];
                let selection = editor.doc_selection().clone();
                let plan = toggle_task(&editor.doc, id, &selection);
                match plan {
                    Ok(plan) => {
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            13 => {
                // 回车 / Shift+Enter 结构规则
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                let shift = rng.below(4) == 0;
                match flow::enter(&editor.doc, &selection, shift) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            14 => {
                // Tab / Shift+Tab 列表缩进与代码块缩进
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                let shift = rng.below(3) == 0;
                match flow::tab(&editor.doc, &selection, shift) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            15 => {
                // 退格结构规则（未命中则算拒绝，普通删除已由 4..=6 覆盖）
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                match flow::backspace(&editor.doc, &selection) {
                    Ok(Some(plan)) => apply_changed(&mut editor, selection, plan),
                    Ok(None) => Err(EditError::Unsupported("no structural backspace".into())),
                    Err(error) => Err(error),
                }
            }
            16 => {
                // 顶层块转换（含 ThematicBreak 拒绝路径）
                let targets = [
                    BlockTarget::Paragraph,
                    BlockTarget::Heading(1),
                    BlockTarget::Heading(3),
                    BlockTarget::BulletList,
                    BlockTarget::OrderedList,
                    BlockTarget::TaskList,
                    BlockTarget::Blockquote,
                    BlockTarget::CodeBlock,
                    BlockTarget::ThematicBreak,
                ];
                let target = targets[rng.below(targets.len())];
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                match set_block_kind(&editor.doc, &selection, None, target) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            17 => {
                // 插入块（表格/代码/公式/callout/分隔线/图片）
                let blocks = [
                    InsertBlock::Table { cols: 2 },
                    InsertBlock::Table { cols: 3 },
                    InsertBlock::CodeBlock,
                    InsertBlock::MathBlock,
                    InsertBlock::Callout,
                    InsertBlock::ThematicBreak,
                    InsertBlock::Image,
                ];
                let block = blocks[rng.below(blocks.len())];
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                match insert_block(&editor.doc, &selection, None, block) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            18 => {
                // 结构化 Markdown / TSV 粘贴（非顶层/拒绝片段走 Err）
                let snippets = [
                    "- one\n- two",
                    "> quote",
                    "# H\n\npara",
                    "A\tB\n1\t2",
                    "```rust\nfn x() {}\n```",
                    "---\n\npara",
                    "$$ x $$",
                    "| A | B |\n| --- | --- |\n| 1 | 2 |",
                    "1. one\n2. two",
                    "not structured",
                    "**only bold**",
                    "Title\n=====\n\nbody",
                ];
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                match paste_markdown(&editor.doc, &selection, snippets[rng.below(snippets.len())]) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            19 => {
                // 替换当前匹配（随机命中/替换串）
                let queries = ["a", "中", "x", "word", "alpha", "beta", " ", "é", "1"];
                let query = queries[rng.below(queries.len())];
                let found = find(&editor.doc, query);
                if found.matches.is_empty() {
                    rejected += 1;
                    continue;
                }
                let matched = &found.matches[rng.below(found.matches.len())];
                let replacements = ["", "x", "替换", " ", "Y", "**", "_", "\\"];
                let replacement = replacements[rng.below(replacements.len())];
                let selection = DocSelection::caret(editor.doc.start_pos());
                match replace_match(&editor.doc, &selection, matched, replacement) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            21 => {
                // 非空选区回车 / Shift+Enter（审计 27·12：此前 fuzz 只有 caret enter）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                if cuts.len() < 2 {
                    rejected += 1;
                    continue;
                }
                let a = cuts[rng.below(cuts.len())];
                let b = cuts[rng.below(cuts.len())];
                let selection = DocSelection::new(
                    DocPos {
                        offset: a,
                        ..leaf_start.clone()
                    },
                    DocPos {
                        offset: b,
                        ..leaf_start.clone()
                    },
                );
                let shift = rng.below(4) == 0;
                match flow::enter(&editor.doc, &selection, shift) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            22 => {
                // 表格结构编辑（增删行列 / 对齐；无表格则拒绝）
                let table = editor
                    .doc
                    .blocks
                    .iter()
                    .find(|block| matches!(block.kind, BlockKind::Table { .. }));
                let Some(table) = table else {
                    rejected += 1;
                    continue;
                };
                let BlockKind::Table { header, rows, .. } = &table.kind else {
                    unreachable!()
                };
                let row_count = header.len() + rows.len();
                let col_count = header.len().max(1);
                let ops = [
                    TableEdit::InsertRowAbove,
                    TableEdit::InsertRowBelow,
                    TableEdit::DeleteRow,
                    TableEdit::InsertColLeft,
                    TableEdit::InsertColRight,
                    TableEdit::DeleteCol,
                    TableEdit::SetAlign(Align::Left),
                    TableEdit::SetAlign(Align::Center),
                ];
                let op = ops[rng.below(ops.len())];
                let row = rng.below(row_count);
                let col = rng.below(col_count);
                let selection = editor.doc_selection().clone();
                match edit_table(&editor.doc, table.id, row, col, op, &selection) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            23 => {
                // 链接应用（新建/改文字/清链接；非法位置走 Err）
                let selection = DocSelection::caret(random_caret(&editor.doc, &mut rng));
                let text = ["x", "标签", "a b"];
                let urls = [None, Some("https://e.com"), Some("a b(c)"), Some("")];
                let titles = [None, Some("标题")];
                let picked_text =
                    (rng.below(3) == 0).then(|| text[rng.below(text.len())].to_owned());
                let picked_url = urls[rng.below(urls.len())];
                let picked_title = titles[rng.below(titles.len())];
                match apply_link(
                    &editor.doc,
                    &selection,
                    picked_text.as_deref(),
                    picked_url,
                    picked_title,
                ) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            24 => {
                // 硬换行（Shift+Enter 的直接入口；含选区变体）
                let (leaf_start, _) = &leaves[rng.below(leaves.len())];
                let text = editor.doc.text_at(leaf_start).unwrap().text.clone();
                let cuts = boundaries(&text);
                let offset = cuts[rng.below(cuts.len())];
                let selection = if rng.below(4) == 0 && cuts.len() >= 2 {
                    let a = cuts[rng.below(cuts.len())];
                    DocSelection::new(
                        DocPos {
                            offset: a,
                            ..leaf_start.clone()
                        },
                        DocPos {
                            offset,
                            ..leaf_start.clone()
                        },
                    )
                } else {
                    DocSelection::caret(DocPos {
                        offset,
                        ..leaf_start.clone()
                    })
                };
                match insert_line_break(&editor.doc, &selection) {
                    Ok(plan) => apply_changed(&mut editor, selection, plan),
                    Err(error) => Err(error),
                }
            }
            _ => {
                // 全部替换（查询须有至少一个命中）
                let queries = ["a", "中", "x", "word", "alpha", "beta", " ", "é", "1"];
                let query = queries[rng.below(queries.len())];
                if find(&editor.doc, query).matches.is_empty() {
                    rejected += 1;
                    continue;
                }
                let replacements = ["", "x", "替换", " ", "Y", "**"];
                let replacement = replacements[rng.below(replacements.len())];
                match replace_all(&editor.doc, query, replacement) {
                    Ok(plan) => {
                        let selection = editor.doc_selection().clone();
                        apply_changed(&mut editor, selection, plan)
                    }
                    Err(error) => Err(error),
                }
            }
        };
        if result.is_err() {
            rejected += 1;
            continue;
        }
        applied += 1;
        // Markdown 无法表达相邻列表边界（重解析合并）：任何算子都不得产生
        // 相邻顶层列表块（审计 27·12 fuzz 哨兵）。
        for pair in editor.doc.blocks.windows(2) {
            if matches!(pair[0].kind, BlockKind::List { .. })
                && matches!(pair[1].kind, BlockKind::List { .. })
            {
                panic!(
                    "seed {seed:#x} step {step} (choice {choice}): adjacent top-level lists:\n{}",
                    editor.doc.export()
                );
            }
        }
        valid_state(&editor.doc, &format!("seed {seed:#x} step {step}"));

        // 单步 undo→redo 必须精确还原当前态。
        let after_doc = editor.doc.clone();
        let after_sel = editor.doc_selection().clone();
        assert!(editor.undo(), "step {step}: undo available after edit");
        check_invariants(&editor.doc).unwrap();
        assert!(editor.redo(), "step {step}: redo available after undo");
        assert_eq!(editor.doc, after_doc, "step {step}: redo doc exact");
        assert_eq!(
            editor.doc_selection(),
            after_sel,
            "step {step}: redo selection exact"
        );
    }

    assert!(
        applied >= iterations / 3,
        "seed {seed:#x}: too few applied ops ({applied})"
    );
    let final_doc = editor.doc.clone();
    let final_sel = editor.doc_selection().clone();
    let mut undone = 0usize;
    let mut last_doc = editor.doc.clone();
    while editor.undo() {
        undone += 1;
        check_invariants(&editor.doc).unwrap();
        assert_ne!(editor.doc, last_doc, "undo step must change document");
        last_doc = editor.doc.clone();
        assert!(undone <= 200, "history must be bounded");
    }
    assert_eq!(
        editor.doc, initial_doc,
        "seed {seed:#x}: undo all restores initial doc"
    );
    let mut redone = 0usize;
    while editor.redo() {
        redone += 1;
        check_invariants(&editor.doc).unwrap();
    }
    assert_eq!(
        redone, undone,
        "seed {seed:#x}: redo count matches undo count"
    );
    assert_eq!(
        editor.doc, final_doc,
        "seed {seed:#x}: redo all restores final doc"
    );
    assert_eq!(
        editor.doc_selection(),
        final_sel,
        "seed {seed:#x}: redo restores selection"
    );
    eprintln!("seed {seed:#x}: applied={applied} rejected={rejected} undo_steps={undone}");
}

const RICH_DOC: &str = "# 标题\n\n第一段 **粗体** 与 *斜体* 与 ==高亮== 与 ~~删除~~ 与 `code`。\n\n- [ ] 待办一\n- [x] 任务二\n  - 嵌套项\n\n> 引用 **粗** 与 `code`\n>\n> 第二段\n\n```rust\nfn main() {}\n```\n\n| A | B |\n| :-- | --: |\n| 1 | 2 |\n| **x** | *y* |\n\n尾段 中文 English 🚀\n";

const CALLOUT_DOC: &str = "# Only\n\nA paragraph with [link](https://e.com \"t\") and $x^2$ and <kbd>Ctrl</kbd>.\n\n> [!NOTE] 提示\n> 正文段落\n\n1. 第一\n2. 第二\n\n---\n\n最后一段。";

#[test]
fn fuzz_random_edits_keep_invariants_roundtrip_and_history() {
    // 每种子迭代数 < 历史上限 100，保证「undo 全部」可回到初始文档。
    fuzz_seed(0x1234_5678, RICH_DOC, 90);
}

#[test]
fn fuzz_callout_lists_and_math_doc() {
    fuzz_seed(0x9e37_79b9, CALLOUT_DOC, 90);
}

#[test]
fn fuzz_crlf_document() {
    let crlf = "# 标题\r\n\r\n段落 **粗体** 与 `code`\r\n\r\n- 列表\r\n- 第二项\r\n";
    fuzz_seed(0x0bad_f00d, crlf, 90);
}

#[test]
fn fuzz_table_and_inline_heavy_doc() {
    let source = "| 列一 | 列二 |\n| :-- | --: |\n| **粗** | *斜* |\n| `x` | ~~删~~ |\n\n1. 第一项\n2. 第二项\n   - [ ] 子任务\n\n> 引用 ==高亮== 与 <kbd>键</kbd>\n";
    fuzz_seed(0xfeed_beef, source, 90);
}

/// 随机种子模式（审计 27·12）：以时间派生种子跑短序列，探索固定语料之外的
/// 算子组合。定位为**探测器而非门禁**——门禁必须确定性绿；发现失真时把种子
/// 打印到输出，把该种子填进 `fuzz_seed` 即可确定性复现（fuzz 是确定性伪随机）。
/// 已知长尾：特定编辑态序列后「空行 + 缩进子列表」的导出↔重导入保真
/// （parse 列表续块规则，见 roadmap backlog），已随本轮修复消掉三个确定性变体。
#[test]
#[ignore = "random-seed explorer; run with --ignored"]
fn fuzz_time_derived_seeds_run_short_sequences() {
    let base = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0xC0FF_EE01);
    for round in 0..3u64 {
        let seed = base ^ round.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        eprintln!("time-derived fuzz seed round {round}: {seed:#x}");
        fuzz_seed(seed, RICH_DOC, 40);
    }
}

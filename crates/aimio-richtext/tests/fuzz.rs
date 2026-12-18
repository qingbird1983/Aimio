//! W1 随机编辑不变量 fuzz（确定性伪随机，无外部依赖）。
//!
//! 每步随机选择插入/删除/拆分/格式切换/任务勾选之一，经纯函数规划 + 统一 apply：
//! - 不变量：`check_invariants`（BlockId 唯一、runs 连续合并、对象单字符、代码块无 marks 等）
//! - 语义往返：导出 Markdown 重新导入后语义哈希一致
//! - 撤销/重做：单步 undo→redo 还原当前态；undo 全部回到初始文档；redo 全部回到最终态

use aimio_richtext::{
    BlockKind, DocPos, DocSelection, EditKind, FormatMark, RichDoc, RichEditor, check_invariants,
    delete_selection, import, insert_text, split_block, toggle_format, toggle_task,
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
        panic!(
            "{context}: semantic mismatch after export: {text:?}\nORIG={:#?}\nNEW={:#?}",
            doc.blocks, reimported.blocks
        );
    }
}

fn all_task_items(blocks: &[aimio_richtext::Block], out: &mut Vec<u64>) {
    for block in blocks {
        if matches!(block.kind, BlockKind::ListItem { checked: Some(_) }) {
            out.push(block.id);
        }
        all_task_items(&block.children, out);
    }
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
        let choice = rng.below(12);
        let result: Result<(), aimio_richtext::EditError> = match choice {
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
                        editor.selection = selection;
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
                        editor.selection = selection;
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
                        editor.selection = DocSelection::caret(pos);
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
                        editor.selection = selection;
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
                        editor.selection = selection;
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
                let plan = aimio_richtext::paste(&editor.doc, &selection, &paste_text);
                match plan {
                    Ok(plan) => {
                        editor.selection = selection;
                        editor.apply(plan);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            _ => {
                // 任务勾选（没有任务项则跳过）
                let mut tasks = Vec::new();
                all_task_items(&editor.doc.blocks, &mut tasks);
                if tasks.is_empty() {
                    rejected += 1;
                    continue;
                }
                let id = tasks[rng.below(tasks.len())];
                let selection = editor.selection.clone();
                let plan = toggle_task(&editor.doc, id, &selection);
                match plan {
                    Ok(plan) => {
                        editor.apply(plan);
                        Ok(())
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
        valid_state(&editor.doc, &format!("seed {seed:#x} step {step}"));

        // 单步 undo→redo 必须精确还原当前态。
        let after_doc = editor.doc.clone();
        let after_sel = editor.selection.clone();
        assert!(editor.undo(), "step {step}: undo available after edit");
        check_invariants(&editor.doc).unwrap();
        assert!(editor.redo(), "step {step}: redo available after undo");
        assert_eq!(editor.doc, after_doc, "step {step}: redo doc exact");
        assert_eq!(
            editor.selection, after_sel,
            "step {step}: redo selection exact"
        );
    }

    assert!(
        applied >= iterations / 3,
        "seed {seed:#x}: too few applied ops ({applied})"
    );
    let final_doc = editor.doc.clone();
    let final_sel = editor.selection.clone();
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
        editor.selection, final_sel,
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

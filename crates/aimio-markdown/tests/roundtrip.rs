//! W0 往返保真测试：语料「导入 → 不编辑 → 导出」字节一致；代表块编辑/拆分后重序列化
//! → 补丁写回邻块字节不变 → 重导入语义一致（规范序列化稳定）。

use aimio_markdown::document::{
    Align, Block, BlockKind, Eol, InlineObject, LinkTarget, Marks, OBJECT_CHAR, RichDoc, RichText,
    check_invariants, import, inline_markdown, semantic_hash, serialize_block,
};

/// 全语法语料（同测试用完整文档）。
fn corpus() -> Vec<(&'static str, &'static str)> {
    vec![
        ("empty", ""),
        ("whitespace only", "\n\n"),
        (
            "headings paragraphs inline",
            "# 标题一\n\n段落 **粗体** 与 *斜体* 与 ***粗斜*** 与 ~~删除~~ 与 ==高亮== 与 `code`。\n\n## 二级\n\n尾段。\n",
        ),
        (
            "links images refs",
            "正文 [行内链接](https://example.com \"标题\") 与 [引用链接][ref] 与 ![图](https://example.com/a.png \"图题\") 与 ![引用图][img]。\n\n[ref]: https://example.com \"引用题\"\n[img]: https://example.com/b.png\n",
        ),
        (
            "lists tasks nested",
            "- [x] 已完成\n- [ ] 待办\n  - 嵌套项 **粗**\n\n1. 第一\n2. 第二\n   - 子项\n",
        ),
        (
            "blockquote callout",
            "> 引用 **粗体**\n>\n> 第二段\n\n> [!NOTE] 自定义标题\n> 提示正文 **加粗** 与 `代码`\n>\n> 第二段提示\n",
        ),
        (
            "code fences",
            "```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\n````markdown\n```\nnested fence\n```\n````\n\n```\n\n```\n",
        ),
        (
            "table align escape",
            "| 栏目 | English | 备注 |\n| :--- | :---: | ---: |\n| **折行** | 中文按字 | *英文按词* |\n| 管道 \\| 字符 | `code` | [链接](https://example.com) |\n",
        ),
        (
            "math inline block",
            "行内公式 $E = mc^2$ 与正文。\n\n$$\n\\int_0^1 x^2 \\, dx = \\frac{1}{3}\n$$\n",
        ),
        (
            "mermaid html",
            "```mermaid\ngraph LR\n    A --> B\n```\n\n<div align=\"center\">html block</div>\n\n段落内联 <kbd>Ctrl</kbd> 键。\n\n<img src=\"https://example.com/a.png\" alt=\"x\">\n",
        ),
        (
            "footnotes definitions",
            "正文带脚注引用[^note]，再次[^note]。\n\n[^note]: 脚注内容：中英混排。\n\n    脚注第二段。\n\n    - 列表甲\n    - 列表乙\n",
        ),
        (
            "frontmatter",
            "---\ntitle: 标题\ntags: [a, b]\n---\n\n# 正文\n",
        ),
        (
            "thematic breaks hard break",
            "---\n\n第一段  \n同段换行\n\n***\n",
        ),
        (
            "crlf",
            "# 标题\r\n\r\n段落 **粗体**\r\n\r\n- 列表\r\n- 第二项\r\n",
        ),
        ("no trailing newline", "# 标题\n\n尾段没有换行"),
        ("consecutive blank lines", "段一\n\n\n\n段二\n"),
        (
            "entities whitespace and code spans",
            "trailing space \n\n&#32;leading space\n\na&#9;b 与 ` a ` 与 ``a`b`` 与 `  ` 结束\n\n&#32;**加粗**\n",
        ),
        (
            "setext heading and empty blocks",
            "Setext Title\n============\n\n#\n\n-\n\n>\n\n$$\n\n$$\n\n```\n\n```\n\n[^n]:\n",
        ),
        (
            "short and extra table cells",
            "| a | b |\n| --- | :---: |\n| c |\n\n| x |\n| --- |\n| y | ignored |\n",
        ),
        (
            "objects wrapped by marks and links",
            "[![图](a.png)](https://e.com) 与 **<kbd>Ctrl</kbd>** 与 **~~==嵌套==~~**\n",
        ),
        (
            "style combinations and spacing",
            "a**~~b~~** c *x* **y** ~~z~~ ==h== `k`\n",
        ),
        (
            "code fence trailing blank line",
            "```\na\n\n```\n\n````\n```\nnested\n```\n````\n",
        ),
        (
            "escaped literals",
            "\\*not emphasis\\* 与 \\# 非标题 与 1\\. 非列表 与 a \\| b 与 \\<tag\\> 与 \\$5 与 \\`x\\`\n",
        ),
    ]
}

#[test]
fn corpus_import_export_is_byte_identical() {
    for (name, source) in corpus() {
        let doc = import(source).unwrap_or_else(|error| panic!("{name}: import failed: {error}"));
        check_invariants(&doc).unwrap_or_else(|error| panic!("{name}: invariants: {error}"));
        assert_eq!(
            doc.export(),
            source,
            "{name}: unedited export must be byte-identical"
        );
        assert_eq!(doc.eol, Eol::detect(source), "{name}: eol");
    }
}

#[test]
fn corpus_blocks_serialize_and_reimport_semantically() {
    for (name, source) in corpus() {
        let doc = import(source).unwrap();
        for (index, block) in doc.blocks.iter().enumerate() {
            let serialized = serialize_block(block, doc.eol)
                .unwrap_or_else(|error| panic!("{name} block {index}: serialize failed: {error}"));
            if serialized.trim().is_empty() {
                // 空文档/空段落类的空块不允许出现在语料里。
                panic!("{name} block {index}: empty serialization");
            }
            // 单块序列化结果重新导入：顶块语义等价（空白的 spread/紧缩不参与语义哈希）。
            // 引用式链接/图片依赖文档级定义块：把定义原样附在后面再导入。
            let mut fragment = serialized.clone();
            let definitions: Vec<&Block> = doc
                .blocks
                .iter()
                .filter(|b| {
                    matches!(
                        b.kind,
                        BlockKind::Definition { .. } | BlockKind::FootnoteDefinition { .. }
                    )
                })
                .collect();
            for definition in &definitions {
                let raw = serialize_block(definition, doc.eol).unwrap();
                fragment.push_str("\n\n");
                fragment.push_str(&raw);
            }
            let reparsed = import(&fragment)
                .unwrap_or_else(|error| panic!("{name} block {index}: reimport failed: {error}"));
            check_invariants(&reparsed).unwrap_or_else(|error| {
                panic!("{name} block {index}: reimport invariants: {error}")
            });
            assert_eq!(
                reparsed.blocks.len(),
                1 + definitions.len(),
                "{name} block {index}: serialized block must parse as exactly one block: {serialized:?}"
            );
            assert_eq!(
                semantic_hash(&reparsed.blocks[0]),
                semantic_hash(block),
                "{name} block {index}: semantic mismatch\nserialized: {serialized:?}"
            );
            // 规范序列化再走一遍必须稳定。
            let again = serialize_block(&reparsed.blocks[0], reparsed.eol).unwrap();
            assert_eq!(
                again, serialized,
                "{name} block {index}: canonical serialization not stable"
            );
        }
    }
}

#[test]
fn editing_one_block_keeps_other_bytes_intact() {
    let source = "# 标题\n\n第一段 **原文**。\n\n- 列表项\n\n> 引用\n\n尾段。\n";
    let mut doc = import(source).unwrap();
    // 改第二段（索引 1）的文字与样式，邻块字节不变。
    doc.edit_block(1, |block| {
        let marks = Marks {
            bold: true,
            ..Marks::default()
        };
        block.text = RichText::default();
        block.text.push("改后", marks);
        block.text.push("段落", Marks::default());
    })
    .unwrap();
    let exported = doc.export().to_owned();
    assert!(exported.starts_with("# 标题\n\n"), "{exported:?}");
    assert!(
        exported.ends_with("\n\n- 列表项\n\n> 引用\n\n尾段。\n"),
        "{exported:?}"
    );
    assert!(exported.contains("**改后**段落"), "{exported:?}");
    // 重新导入后编辑块语义一致，其他块语义不变。
    let before = import(source).unwrap();
    let after = import(&exported).unwrap();
    assert_eq!(after.blocks.len(), before.blocks.len());
    assert!(
        after.blocks[1].text.runs.iter().any(|run| run.marks.bold),
        "edited bold mark survives reimport"
    );
    for index in [0, 2, 3, 4] {
        assert_eq!(
            semantic_hash(&after.blocks[index]),
            semantic_hash(&before.blocks[index]),
            "block {index} untouched"
        );
    }
}

#[test]
fn source_ranges_track_edits_and_never_overlap() {
    let source = "# A\n\nB 段落\n\nC 尾段\n";
    let mut doc = import(source).unwrap();
    doc.edit_block(1, |block| {
        block.text = RichText::plain("这是一段更长的修改后的段落");
    })
    .unwrap();
    for block in &doc.blocks {
        assert_eq!(
            &doc.export()[block.source.clone()],
            serialize_block(block, doc.eol).unwrap(),
            "块范围应指向当前投影里的自身文本"
        );
    }
    // 范围严格递增不重叠。
    for pair in doc.blocks.windows(2) {
        assert!(pair[0].source.end <= pair[1].source.start);
    }
    // 再编辑最后一个块，仍然正确。
    doc.edit_block(2, |block| {
        block.text = RichText::plain("尾段改短");
    })
    .unwrap();
    assert!(doc.export().ends_with("\n\n尾段改短\n"));
    assert_eq!(
        import(doc.export()).unwrap().semantic_hash(),
        doc.semantic_hash(),
        "补丁写回后重导入应等于当前模型语义"
    );
}

#[test]
fn split_block_inserts_blank_line_separator() {
    let source = "前段\n\n原段\n\n后段\n";
    let mut doc = import(source).unwrap();
    let a = Block::new(BlockKind::Paragraph, RichText::plain("原段甲"), Vec::new());
    let b = Block::new(
        BlockKind::Heading { level: 2 },
        RichText::plain("新标题"),
        Vec::new(),
    );
    doc.replace_block(1, vec![a, b]).unwrap();
    assert_eq!(doc.export(), "前段\n\n原段甲\n\n## 新标题\n\n后段\n");
    let after = import(doc.export()).unwrap();
    assert_eq!(after.blocks.len(), 4);
    assert_eq!(after.semantic_hash(), doc.semantic_hash());
    assert_ne!(
        after.blocks[1].id, after.blocks[2].id,
        "new blocks get fresh ids"
    );
    // 原块 id 保留在首个新块。
    let before = import(source).unwrap();
    assert_eq!(after.blocks[1].id, before.blocks[1].id);
}

#[test]
fn crlf_edits_use_crlf_and_keep_other_bytes() {
    let source = "# 标题\r\n\r\n第一段\r\n\r\n第二段\r\n";
    let mut doc = import(source).unwrap();
    doc.edit_block(1, |block| {
        block.text = RichText::plain("第一段改");
    })
    .unwrap();
    assert_eq!(doc.export(), "# 标题\r\n\r\n第一段改\r\n\r\n第二段\r\n");
}

#[test]
fn marks_and_inline_objects_roundtrip_directly() {
    let mut text = RichText::default();
    text.push(
        "粗",
        Marks {
            bold: true,
            ..Marks::default()
        },
    );
    text.push(
        "斜",
        Marks {
            italic: true,
            ..Marks::default()
        },
    );
    text.push(
        "删",
        Marks {
            delete: true,
            ..Marks::default()
        },
    );
    text.push(
        "亮",
        Marks {
            highlight: true,
            ..Marks::default()
        },
    );
    text.push(
        "码",
        Marks {
            code: true,
            ..Marks::default()
        },
    );
    let link_marks = Marks {
        link: Some(LinkTarget::Inline {
            url: "https://example.com?a=1&b=2".to_owned(),
            title: Some("标题".to_owned()),
        }),
        ..Marks::default()
    };
    text.push("链", link_marks);
    text.push(" ", Marks::default());
    text.push(
        &OBJECT_CHAR.to_string(),
        Marks {
            inline: Some(InlineObject::Math("a^2".to_owned())),
            ..Marks::default()
        },
    );
    text.push(" ", Marks::default());
    text.push(
        &OBJECT_CHAR.to_string(),
        Marks {
            inline: Some(InlineObject::Image {
                url: "https://example.com/x.png".to_owned(),
                alt: "图".to_owned(),
                title: None,
            }),
            ..Marks::default()
        },
    );
    let md = inline_markdown(&text, Eol::Lf);
    let doc = import(&md).unwrap();
    assert_eq!(doc.blocks.len(), 1);
    // 比较文本与 marks（run 合并后应一致）。
    assert_eq!(doc.blocks[0].text.text, text.text, "md={md:?}");
    assert_eq!(
        normalize_runs(&doc.blocks[0].text),
        normalize_runs(&text),
        "md={md:?}"
    );
}

fn normalize_runs(text: &RichText) -> Vec<(std::ops::Range<usize>, Marks)> {
    // 合并相邻同 marks，便于直接比较。
    let mut merged: Vec<(std::ops::Range<usize>, Marks)> = Vec::new();
    for run in &text.runs {
        if let Some(last) = merged.last_mut()
            && last.1 == run.marks
            && last.0.end == run.range.start
        {
            last.0.end = run.range.end;
        } else {
            merged.push((run.range.clone(), run.marks.clone()));
        }
    }
    merged
}

#[test]
fn table_struct_survives_edit() {
    let source = "| A | B |\n| :-- | --: |\n| 1 | 2 |\n";
    let mut doc = import(source).unwrap();
    let BlockKind::Table {
        align,
        header,
        rows,
    } = &doc.blocks[0].kind
    else {
        panic!("expected table");
    };
    assert_eq!(align, &vec![Align::Left, Align::Right]);
    assert_eq!(header.len(), 2);
    assert_eq!(rows.len(), 1);
    doc.edit_block(0, |block| {
        if let BlockKind::Table { rows, .. } = &mut block.kind {
            rows[0][0] = RichText::plain("改");
        }
    })
    .unwrap();
    assert_eq!(doc.export(), "| A | B |\n| :--- | ---: |\n| 改 | 2 |\n");
    let after = import(doc.export()).unwrap();
    assert_eq!(after.semantic_hash(), doc.semantic_hash());
}

#[test]
fn empty_and_whitespace_documents_export_unchanged() {
    for source in ["", "\n\n"] {
        let doc: RichDoc = import(source).unwrap();
        assert_eq!(doc.export(), source);
    }
}

#[test]
fn invalid_edit_is_rejected_without_mutating_doc() {
    let source = "第一段\n\n第二段\n";
    let mut doc = import(source).unwrap();
    let before_source = doc.source.clone();
    let before_hash = doc.semantic_hash();
    // 清空段落导致序列化为空 → 拒绝。
    let result = doc.edit_block(0, |block| block.text = RichText::default());
    assert!(result.is_err());
    assert_eq!(doc.source, before_source);
    assert_eq!(doc.semantic_hash(), before_hash);
    // 越界索引 → 拒绝。
    assert!(doc.edit_block(9, |_| {}).is_err());
    assert_eq!(doc.source, before_source);
}

#[test]
fn table_cell_objects_with_pipe_serialize_escaped_and_stay_tables() {
    // 审计 43·2：cell 内图片 alt / 链接 url·title / 行内公式 tex / 行内 HTML
    // 含 `|` 时重序列化必须转义——任一 cell 编辑都触发整块 serialize_block，
    // 裸 `|` 会让重导入多列并把表格塌成段落，数据行整行消失。
    let object_cell = |object: InlineObject| -> RichText {
        let mut text = RichText::default();
        text.push(
            &OBJECT_CHAR.to_string(),
            Marks {
                inline: Some(object),
                ..Marks::default()
            },
        );
        text
    };
    let mut doc = import("| 甲 | 乙 | 丙 | 丁 |\n| - | - | - | - |\n| a | b | c | d |\n").unwrap();
    let BlockKind::Table { rows, .. } = &mut doc.blocks[0].kind else {
        panic!("expected table");
    };
    rows[0][0] = object_cell(InlineObject::Image {
        url: "u.png".to_owned(),
        alt: "管|道".to_owned(),
        title: None,
    });
    rows[0][1] = object_cell(InlineObject::Math("x|y".to_owned()));
    rows[0][2] = object_cell(InlineObject::RawHtml {
        raw: r#"<img src="s|t.png">"#.to_owned(),
    });
    rows[0][3] = {
        let mut text = RichText::default();
        text.push(
            "链",
            Marks {
                link: Some(LinkTarget::Inline {
                    url: "https://e.com/a|b".to_owned(),
                    title: Some("题|注".to_owned()),
                }),
                ..Marks::default()
            },
        );
        text
    };

    let markdown = serialize_block(&doc.blocks[0], Eol::Lf).unwrap();
    for escaped in [
        "管\\|道",
        "x\\vert y",
        "s&#124;t.png",
        "e.com/a\\|b",
        "题\\|注",
    ] {
        assert!(
            markdown.contains(escaped),
            "cell object pipe must be escaped: {markdown:?}"
        );
    }

    // 重导入：仍是 4 列表格、数据行不丢；alt / url / title 还原为原始 `|`。
    let round = import(&format!("{markdown}\n")).unwrap();
    let BlockKind::Table { header, rows, .. } = &round.blocks[0].kind else {
        panic!("table collapsed after reserialization: {markdown:?}");
    };
    assert_eq!(header.len(), 4, "column count preserved: {markdown:?}");
    assert_eq!(rows.len(), 1, "data row preserved: {markdown:?}");
    let cells = &rows[0];
    assert_eq!(cells[0].text, OBJECT_CHAR.to_string());
    assert!(
        matches!(
            &cells[0].runs[0].marks.inline,
            Some(InlineObject::Image { alt, url, .. }) if alt == "管|道" && url == "u.png"
        ),
        "alt round-trips: {markdown:?}"
    );
    assert!(
        matches!(
            &cells[3].runs[0].marks.link,
            Some(LinkTarget::Inline { url, title }) if url == "https://e.com/a|b" && title.as_deref() == Some("题|注")
        ),
        "link url/title round-trip: {markdown:?}"
    );

    // 规范序列化稳定：`\vert` 化的 tex 第二轮不再变化。
    let again = serialize_block(&round.blocks[0], Eol::Lf).unwrap();
    assert_eq!(again, markdown);
}

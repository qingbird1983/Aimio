//! Phase-13 M1c：选区格式/链接活动态与块转换/插入可用性查询。

use aimio_markdown::document::{
    BlockTarget, DocPos, DocSelection, PlacePath, can_convert_target, can_insert_block, import,
    selection_activity,
};

fn pos(doc: &aimio_markdown::document::RichDoc, block: usize, offset: usize) -> DocPos {
    DocPos {
        block: doc.blocks[block].id,
        path: PlacePath::Text,
        offset,
    }
}

#[test]
fn selection_activity_all_or_none_ignores_objects_and_whitespace() {
    let doc = import("**bold** plain [link](https://e.test)\n").unwrap();
    let text = &doc.blocks[0].text.text;
    let bold_start = text.find("bold").unwrap();
    let plain_start = text.find("plain").unwrap();
    let link_start = text.find("link").unwrap();
    let whole = text.len();

    let bold_only = DocSelection::new(pos(&doc, 0, bold_start), pos(&doc, 0, bold_start + 4));
    let activity = selection_activity(&doc, &bold_only);
    assert!(activity.bold && !activity.italic && !activity.link);

    let mixed = DocSelection::new(pos(&doc, 0, bold_start), pos(&doc, 0, plain_start + 5));
    assert!(!selection_activity(&doc, &mixed).bold);

    let link = DocSelection::new(pos(&doc, 0, link_start), pos(&doc, 0, link_start + 4));
    let activity = selection_activity(&doc, &link);
    assert!(activity.link && !activity.bold);

    let plain_and_link = DocSelection::new(pos(&doc, 0, plain_start), pos(&doc, 0, link_start + 4));
    assert!(!selection_activity(&doc, &plain_and_link).link);

    // 空选区全假。
    assert_eq!(
        selection_activity(&doc, &DocSelection::caret(pos(&doc, 0, plain_start))),
        Default::default()
    );

    // 行内对象与空白不计入可见文本：两个加粗 run 包着公式仍视为全加粗。
    let doc = import("**a** $x$ **b**\n").unwrap();
    let end = doc.blocks[0].text.text.len();
    let activity = selection_activity(&doc, &DocSelection::new(pos(&doc, 0, 0), pos(&doc, 0, end)));
    assert!(activity.bold, "activity={activity:?}");
    let _ = whole;
}

#[test]
fn convert_and_insert_availability_follow_model_rules() {
    let doc = import("para\n\n```rs\ncode\n```\n\n- item\n").unwrap();
    let para = pos(&doc, 0, 0);
    for target in [
        BlockTarget::Paragraph,
        BlockTarget::Heading(2),
        BlockTarget::BulletList,
        BlockTarget::OrderedList,
        BlockTarget::TaskList,
        BlockTarget::Blockquote,
        BlockTarget::CodeBlock,
    ] {
        assert!(
            can_convert_target(&doc, &DocSelection::caret(para.clone()), target),
            "paragraph converts to {target:?}"
        );
    }
    assert!(!can_convert_target(
        &doc,
        &DocSelection::caret(para.clone()),
        BlockTarget::ThematicBreak
    ));
    assert!(can_insert_block(&doc, &DocSelection::caret(para)));

    // 代码块：可转段落/列表，不允许插入块（非顶层段落/标题）。
    let code_start = doc
        .editable_leaves()
        .into_iter()
        .find(|(start, _)| start.block == doc.blocks[1].id)
        .map(|(start, _)| start)
        .expect("code leaf");
    assert!(can_convert_target(
        &doc,
        &DocSelection::caret(code_start.clone()),
        BlockTarget::Paragraph
    ));
    assert!(can_convert_target(
        &doc,
        &DocSelection::caret(code_start.clone()),
        BlockTarget::CodeBlock
    ));
    assert!(!can_insert_block(&doc, &DocSelection::caret(code_start)));

    // 列表内叶：Phase-20 M2 起允许容器内局部插入。
    let list_item = doc
        .editable_leaves()
        .into_iter()
        .find(|(start, _)| start.block == doc.blocks[2].id)
        .map(|(start, _)| start)
        .expect("list leaf");
    assert!(can_insert_block(&doc, &DocSelection::caret(list_item)));

    // 空文档：只允许插入。
    let empty = import("").unwrap();
    let caret = DocSelection::caret(DocPos::start());
    assert!(can_insert_block(&empty, &caret));
    assert!(!can_convert_target(&empty, &caret, BlockTarget::Paragraph));
}

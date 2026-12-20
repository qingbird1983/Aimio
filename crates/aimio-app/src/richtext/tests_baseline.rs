//! Phase-12 W0 差异基线采集：同一文档在现有预览与编辑页的块高度/位置。
//!
//! 仅作证据采集（`--nocapture` 输出写入 w0 审计）；W1 起由统一基座影子对比替代。

use super::tests::{open_document, unlock};

const MIXED: &str = "# 标题\n\n第一段正文，包含 **粗体** 和 `inline code` 以及 [链接](https://example.com)。\n\n## 二级标题\n\n- 列表项一\n- 列表项二\n  - 嵌套项\n\n| 列一 | 列二 |\n| --- | --- |\n| 甲 | 乙 |\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n";

#[test]
fn baseline_preview_vs_edit_block_geometry_sample() {
    let (mut harness, _root) = open_document("w0-baseline-mixed", MIXED);
    harness.settle();
    let preview_heights = harness.app.block_window.measured_heights().to_vec();
    eprintln!("baseline preview heights: {preview_heights:?}");

    unlock(&mut harness);
    harness.settle();
    let state = &harness.app.rich_editor;
    eprintln!("baseline edit content_h={}", state.content_h);
    for (index, block) in state.blocks.iter().enumerate() {
        let layout = state.cache.get(&block.key).map(|cached| &cached.layout);
        eprintln!(
            "baseline edit[{index}] top_first={} kind={:?} y={:.2} h={:?} text={:?}",
            block.top_first,
            block.kind,
            state.ys.get(index).copied().unwrap_or(-1.0),
            layout.map(|l| (l.height, l.top_pad, l.text_x, l.inner_w)),
            block.text.chars().take(12).collect::<String>(),
        );
    }
}

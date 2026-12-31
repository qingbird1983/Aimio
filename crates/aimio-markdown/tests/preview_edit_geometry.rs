//! 预览唯一基准回归（Phase-23 / ADR-0023）：
//! 预览与编辑两种显示参数必须产出同一块表、同一块 id、同一高度与 tops；
//! 相同内容的重复块必须各保留自己的 `BlockId`（块缓存键含 id）。

use aimio_markdown::document::{RichDoc, import};
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

mod common;

use common::{EmptyCodec, KeyLocalizer, MockText};

/// 覆盖 ArcMD 示例文档里触发差异的结构：HTML 居中/并排分组、重复闭合 div、
/// details、注释、表格、徽标链、带尾随空白的折行段落、容器末尾空段。
const SAMPLE: &str = r#"<div align="center">

**Centered intro with trailing space and a long sentence that wraps across the column width exactly near the end.** 

<img src="docs/logo.png" width="400" alt="Logo">

</div>

> [!NOTE]
> Note body.

## Section

Text with `[link](https://example.com)` and a soft wrap line that contains  spaces  inside and ends with newline.
Next line of the same paragraph with enough words to wrap onto another visual line in the column.

- **Item one**: a long list item that wraps across more than one line in the reading column, ending with a source newline.
- **Item two**: another long list item with **bold** and `code` spans that also wraps at the column edge near the end.

<div class="arcmd-column" style="flex:50;min-width:0">

### Column A

Body A.

</div>

<div class="arcmd-column" style="flex:50;min-width:0">

### Column B

Body B.

</div>

<table>
  <tr><td width="76" align="center" valign="middle">img</td><td><strong>Title</strong></td></tr>
</table>

<details>
<summary>Environment</summary>

- Setup: one.
- Scope: two.

</details>

<!-- comment block -->

[![Listed](https://img.example/badge.svg)](https://example.com/apps)

[badge]: https://img.example/badge.svg
[logo]: docs/logo.png "Logo"

| A | B | C |
| --- | ---: | --- |
| 1 | 2 | 3 |
| 4 | 5 | 6 |

<div class="arcmd-column" style="flex:50;min-width:0">
"#;

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn lay_with(
    cache: &mut LayoutCache,
    doc: &RichDoc,
    width: f32,
    editing: bool,
    viewport: Option<(f32, f32)>,
) -> LaidDoc {
    let style = style();
    let text = MockText;
    let codec = EmptyCodec;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        codec: &codec,
        localizer: &localizer,
        width,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    cache.layout(doc, &env, viewport, &UiState::default())
}

fn assert_same_geometry(doc: &RichDoc, read: &LaidDoc, edit: &LaidDoc) {
    assert_eq!(read.blocks.len(), edit.blocks.len(), "block count");
    assert_eq!(read.sources, edit.sources, "visible sources");
    assert_eq!(read.tops.len(), edit.tops.len());
    for (index, (r, e)) in read.blocks.iter().zip(edit.blocks.iter()).enumerate() {
        assert_eq!(r.id, e.id, "block id at {index}");
        assert_eq!(
            doc.blocks[read.sources[index]].id, r.id,
            "LaidBlock id must map to its own RichDoc block at {index}"
        );
        assert_eq!(
            doc.blocks[edit.sources[index]].id, e.id,
            "editing LaidBlock id must map to its own RichDoc block at {index}"
        );
        assert!(
            (r.height - e.height).abs() < 0.01,
            "block {index} id {} height read={} edit={}",
            r.id,
            r.height,
            e.height
        );
        assert!(
            (read.tops[index] - edit.tops[index]).abs() < 0.01,
            "block {index} id {} top read={} edit={}",
            r.id,
            read.tops[index],
            edit.tops[index]
        );
    }
    assert!(
        (read.total_height - edit.total_height).abs() < 0.01,
        "total height read={} edit={}",
        read.total_height,
        edit.total_height
    );
}

#[test]
fn preview_and_editing_share_identical_geometry_on_arcmd_structures() {
    let doc = import(SAMPLE).expect("import");
    let read = lay_with(&mut LayoutCache::default(), &doc, 860.0, false, None);
    let edit = lay_with(&mut LayoutCache::default(), &doc, 860.0, true, None);
    assert_same_geometry(&doc, &read, &edit);
}

#[test]
fn repeated_identical_blocks_keep_their_own_block_ids() {
    let markdown = "<div>\n\n</div>\n\n<div>\n\n</div>\n\nA\n\n</div>\n\n</div>\n";
    let doc = import(markdown).expect("import");
    // 至少存在重复语义哈希的块（HTML 开闭标签 / 空 HTML 块）。
    let mut hashes = std::collections::HashSet::new();
    let mut duplicate = false;
    for block in &doc.blocks {
        duplicate |= !hashes.insert(block.origin_hash);
    }
    assert!(duplicate, "fixture must contain identical blocks");

    for editing in [false, true] {
        for viewport in [None, Some((0.0, 400.0)), Some((900.0, 1300.0))] {
            let layout = lay_with(&mut LayoutCache::default(), &doc, 860.0, editing, viewport);
            for (index, block) in layout.blocks.iter().enumerate() {
                assert_eq!(
                    doc.blocks[layout.sources[index]].id, block.id,
                    "editing={editing} viewport={viewport:?} index={index}"
                );
            }
        }
    }
}

#[test]
fn windowed_editing_and_reading_agree_when_scrolling() {
    let doc = import(SAMPLE).expect("import");
    let mut read_cache = LayoutCache::default();
    let mut edit_cache = LayoutCache::default();
    for window in 0..8 {
        let v0 = window as f32 * 320.0;
        let viewport = Some((v0, v0 + 640.0));
        let r = lay_with(&mut read_cache, &doc, 860.0, false, viewport);
        let e = lay_with(&mut edit_cache, &doc, 860.0, true, viewport);
        assert_same_geometry(&doc, &r, &e);
    }
}

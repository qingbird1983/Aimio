//! W4 内容布局测试：`==高亮==` 底色、脚注上标/回链跳转、引用式链接/图片、HTML align/heading/宽度边界。

use std::fs;
use std::path::PathBuf;

use cpui::Rect;
use cpui_test::{Harness, Role, Setup};

mod common;

/// 本地图片改为后台解码（Q-211）：等待解码回填后再断言图片尺寸/文本。
fn settle_local_images(harness: &mut Harness<aimio_app::Offscreen>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    loop {
        harness.frame();
        if !harness.app.local_images_pending() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "local image decode timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
}

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w4-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

fn write_svg(root: &std::path::Path) {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
        <rect width="160" height="80" fill="#e5e7eb"/>
        <circle cx="40" cy="40" r="20" fill="#4e83fd"/>
    </svg>"##;
    fs::write(root.join("pic.svg"), svg).unwrap();
}

fn labels(harness: &Harness<impl cpui::App>) -> Vec<(String, Rect)> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(|name| (name.to_owned(), element.rect())))
        .collect()
}

fn named(harness: &Harness<impl cpui::App>, prefix: &str) -> Vec<Rect> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| element.name().is_some_and(|name| name.starts_with(prefix)))
        .map(|element| element.rect())
        .collect()
}

/// 可点击链接（Role::Link）的 (name, rect)。
fn links(harness: &Harness<impl cpui::App>) -> Vec<(String, Rect)> {
    harness
        .all(Role::Link)
        .into_iter()
        .map(|element| {
            (
                element.name().unwrap_or_default().to_owned(),
                element.rect(),
            )
        })
        .collect()
}

fn count_pixels(harness: &Harness<impl cpui::App>, rgb: u32) -> usize {
    harness
        .snapshot()
        .pixels
        .iter()
        .filter(|&&pixel| (pixel & 0x00ff_ffff) == rgb)
        .count()
}

/// 标签区域内的暗色墨迹水平范围（逻辑像素）。
fn ink_x_range(
    harness: &Harness<impl cpui::App>,
    rect: Rect,
    window_width: f32,
) -> Option<(f32, f32)> {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let x0 = (rect.x * scale).floor().max(0.) as usize;
    let y0 = (rect.y * scale).floor().max(0.) as usize;
    let x1 = ((rect.x + rect.w) * scale).ceil() as usize;
    let y1 = ((rect.y + rect.h) * scale).ceil() as usize;
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let mut min = usize::MAX;
    let mut max = 0usize;
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            let pixel = snapshot.pixels[y * width + x] & 0x00ff_ffff;
            let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            if (r * 3 + g * 6 + b) / 10 < 180 {
                min = min.min(x);
                max = max.max(x);
            }
        }
    }
    (min != usize::MAX).then_some((min as f32 / scale, max as f32 / scale))
}

#[test]
fn highlight_renders_background_and_footnotes_jump_both_ways() {
    let filler = "这是用于撑开页面高度的长段落文字。".repeat(6);
    let mut markdown = String::from("# W4 内容\n\n正文含 ==重点高亮== 与脚注[^note]。\n\n");
    for _ in 0..24 {
        markdown.push_str(&filler);
        markdown.push_str("\n\n");
    }
    markdown.push_str("[^note]: 脚注内容供跳转核对。\n");
    let (root, file) = write_doc("footnote", &markdown);
    let height = 700.0f32;
    let mut harness = Harness::with(
        Setup::new().size(1100, height as u32),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 高亮底色（亮色 #fff3a3）在首屏可见。
    assert!(
        count_pixels(&harness, 0xfff3a3) > 30,
        "highlight background should paint on screen"
    );

    let labels = self::labels(&harness);
    assert!(
        labels
            .iter()
            .any(|(name, _)| name.contains("重点高亮") && name.contains("脚注")),
        "highlight text and footnote superscript render: {labels:?}"
    );

    // 点击正文脚注上标 → 跳到文末脚注定义。
    let all_links = links(&harness);
    let superscript = all_links
        .iter()
        .find(|(name, _)| name.trim() == "1")
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("footnote link 1 not found: {all_links:?}"));
    harness.click_at((
        superscript.x + superscript.w / 2.0,
        superscript.y + superscript.h / 2.0,
    ));
    harness.settle();
    for _ in 0..30 {
        harness.frame();
    }
    let labels = self::labels(&harness);
    let definition = labels
        .iter()
        .find(|(name, _)| name.contains("脚注内容供跳转核对"))
        .unwrap_or_else(|| panic!("footnote definition label not found: {labels:?}"));
    assert!(
        definition.1.y >= 0.0 && definition.1.y < height,
        "footnote definition should be scrolled into view: {:?}",
        definition.1
    );

    // 点击定义里的 ↩ 回链 → 跳回正文引用块。
    let all_links = links(&harness);
    let backlink = all_links
        .iter()
        .find(|(name, _)| name.contains('↩'))
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("backlink ↩ not found: {all_links:?}"));
    harness.click_at((backlink.x + backlink.w / 2.0, backlink.y + backlink.h / 2.0));
    harness.settle();
    for _ in 0..30 {
        harness.frame();
    }
    let labels = self::labels(&harness);
    let reference = labels
        .iter()
        .find(|(name, _)| name.contains("重点高亮"))
        .unwrap_or_else(|| panic!("reference paragraph not found: {labels:?}"));
    assert!(
        reference.1.y >= 0.0 && reference.1.y < height,
        "reference paragraph should be scrolled back into view: {:?}",
        reference.1
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn reference_links_and_images_render_with_visible_definitions() {
    let root = std::env::temp_dir().join(format!("aimio-w4-{}-refs", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    write_svg(&root);
    let markdown = "\
# 引用

[示例链接][ref]

![引用图片][img]

[ref]: https://example.com

[img]: pic.svg
";
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let labels = self::labels(&harness);
    assert!(
        labels.iter().any(|(name, _)| name.contains("示例链接")),
        "reference link label renders: {labels:?}"
    );
    // Phase-23 I2：Definition 源码框属于同一基座几何，预览与编辑同显（隐藏会让两页块表/高度分叉）。
    assert!(
        labels
            .iter()
            .any(|(name, _)| name.contains("[ref]") || name.contains("https://example.com")),
        "definition source box visible in the shared baseline: {labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|(name, _)| name.contains("[img]") || name.contains("pic.svg")),
        "image definition source box visible in the shared baseline: {labels:?}"
    );
    assert!(
        labels.iter().any(|(name, _)| name == "引用图片"),
        "reference image renders alt caption: {labels:?}"
    );
    assert_eq!(
        named(&harness, "引用图片").len(),
        1,
        "reference image renders as SVG canvas"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn html_align_headings_details_and_image_width_bounds_render() {
    let root = std::env::temp_dir().join(format!("aimio-w4-{}-html", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    write_svg(&root);
    let markdown = "\
左对齐文字

<div align=\"center\">居中文字</div>

<div style=\"text-align: right\">右对齐文字</div>

<h2>HTML 二级标题</h2>

<div align=\"left\"><img src=\"pic.svg\" alt=\"左图\" width=\"NaN\"></div>

<img src=\"pic.svg\" alt=\"超宽图\" width=\"999999999\">

<details><summary>摘要文字</summary><p>展开内容文字</p></details>

<span>行内文字</span>
";
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 900),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let labels = self::labels(&harness);
    let find = |needle: &str| {
        labels
            .iter()
            .find(|(name, _)| name.contains(needle))
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("label {needle} not found: {labels:?}"))
    };
    let left = ink_x_range(&harness, find("左对齐文字"), 1100.).expect("left ink");
    let center = ink_x_range(&harness, find("居中文字"), 1100.).expect("center ink");
    let right = ink_x_range(&harness, find("右对齐文字"), 1100.).expect("right ink");
    let mid = |range: (f32, f32)| (range.0 + range.1) / 2.0;
    assert!(
        mid(center) > mid(left) + 40.0,
        "center text should sit right of left text: {left:?} vs {center:?}"
    );
    assert!(
        mid(right) > mid(center) + 40.0,
        "right text should sit right of center text: {center:?} vs {right:?}"
    );

    let heading = find("HTML 二级标题");
    assert!(
        heading.h >= 28.0,
        "h2 should use heading line height: {heading:?}"
    );
    assert!(find("摘要文字").h > 0.0);
    assert!(find("展开内容文字").h > 0.0);
    assert!(find("行内文字").h > 0.0);

    // width="NaN" 被忽略 → SVG 原始宽度 160；超大 px 收到 4096 再被可用宽收界。
    let left_image = named(&harness, "左图");
    assert_eq!(left_image.len(), 1);
    assert!(
        (left_image[0].w - 160.0).abs() < 2.0,
        "invalid width falls back to intrinsic size: {:?}",
        left_image[0]
    );
    let huge = named(&harness, "超宽图");
    assert_eq!(huge.len(), 1);
    assert!(
        huge[0].w <= 1100.0 && huge[0].w > 300.0,
        "huge width is clamped to available width: {:?}",
        huge[0]
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn footnote_definition_renders_paragraphs_and_lists_as_blocks() {
    let markdown = "\
# 脚注块

正文引用[^multi]。

[^multi]: 第一段脚注文字。

    第二段脚注文字。

    - 列表项甲
    - 列表项乙
";
    let (root, file) = write_doc("footnote-blocks", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 900),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let labels = self::labels(&harness);
    let find = |needle: &str| {
        labels
            .iter()
            .find(|(name, _)| name.contains(needle))
            .cloned()
            .unwrap_or_else(|| panic!("label {needle} not found: {labels:?}"))
    };
    let (first_name, first) = find("第一段脚注文字");
    let (_, marker) = labels
        .iter()
        .find(|(name, _)| name.contains('↩') && name.contains('1'))
        .cloned()
        .unwrap_or_else(|| panic!("definition marker with backlink not found: {labels:?}"));
    assert!(
        (marker.y - first.y).abs() < 0.5,
        "definition marker and first paragraph share the first line: {marker:?} {first:?}"
    );
    assert!(
        first.x > marker.x,
        "definition body starts right of the marker gutter: {first:?} {marker:?}"
    );
    let (second_name, second) = find("第二段脚注文字");
    let (_, item_a) = find("列表项甲");
    let (_, item_b) = find("列表项乙");
    assert!(!first_name.contains("第二段脚注文字"));
    assert!(!second_name.contains("列表项甲"));
    assert!(
        first.h > 0.0 && second.h > 0.0 && item_a.h > 0.0 && item_b.h > 0.0,
        "definition blocks keep visible line height: {first:?} {second:?} {item_a:?} {item_b:?}"
    );
    assert!(
        second.y > first.y && item_a.y > second.y && item_b.y > item_a.y,
        "definition blocks stack vertically instead of collapsing into one line: \
         {first:?} {second:?} {item_a:?} {item_b:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn repeated_footnote_reference_backlinks_jump_to_each_occurrence() {
    let filler = "这是用于撑开页面高度的长段落文字。".repeat(6);
    let mut markdown = String::from("# 双引用\n\n第一次引用处[^dup]。\n\n");
    for _ in 0..18 {
        markdown.push_str(&filler);
        markdown.push_str("\n\n");
    }
    markdown.push_str("[^dup]: 重复定义内容。\n\n");
    for _ in 0..18 {
        markdown.push_str(&filler);
        markdown.push_str("\n\n");
    }
    markdown.push_str("第二次引用处[^dup]。\n");
    let (root, file) = write_doc("footnote-repeat", &markdown);
    let height = 700.0f32;
    let mut harness = Harness::with(
        Setup::new().size(1100, height as u32),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let superscript = links(&harness)
        .into_iter()
        .find(|(name, _)| name.trim() == "1")
        .map(|(_, rect)| rect)
        .unwrap_or_else(|| panic!("footnote link 1 not found: {:?}", links(&harness)));
    harness.click_at((
        superscript.x + superscript.w / 2.0,
        superscript.y + superscript.h / 2.0,
    ));
    harness.settle();
    for _ in 0..30 {
        harness.frame();
    }
    let labels = self::labels(&harness);
    assert!(
        labels
            .iter()
            .any(|(name, rect)| name.contains("重复定义内容") && rect.y >= 0.0 && rect.y < height),
        "footnote definition should be visible after jump: {labels:?}"
    );
    let backlinks: Vec<Rect> = links(&harness)
        .into_iter()
        .filter(|(name, _)| name.contains('↩'))
        .map(|(_, rect)| rect)
        .collect();
    assert_eq!(
        backlinks.len(),
        2,
        "each reference gets its own backlink: {backlinks:?}"
    );
    let second_backlink = backlinks[1];
    harness.click_at((
        second_backlink.x + second_backlink.w / 2.0,
        second_backlink.y + second_backlink.h / 2.0,
    ));
    harness.settle();
    for _ in 0..30 {
        harness.frame();
    }
    let labels = self::labels(&harness);
    let second_reference = labels
        .iter()
        .find(|(name, _)| name.contains("第二次引用处"))
        .unwrap_or_else(|| panic!("second reference block not found: {labels:?}"));
    assert!(
        second_reference.1.y >= 0.0 && second_reference.1.y < height,
        "second backlink should jump to the second reference: {:?}",
        second_reference.1
    );
    let _ = fs::remove_dir_all(&root);
}

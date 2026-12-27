//! W3 图表与图片布局测试：Mermaid 三图 / 失败回退；SVG 子集 / 不支持占位；GIF 首帧；远程占位。

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cpui::Rect;
use cpui_test::{Harness, Role, Setup};

mod common;

/// 本地/data 图片改为后台解码（Q-211）：等待在途解码回填后再断言图像/占位。
fn settle_local_images(harness: &mut Harness<aimio_app::Offscreen>) {
    common::wait_idle(harness, 10_000);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        harness.frame();
        if !harness.app.local_images_pending() {
            break;
        }
        assert!(Instant::now() < deadline, "local image decode timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w3-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

fn named(harness: &Harness<impl cpui::App>, prefix: &str) -> Vec<cpui_test::Element> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| element.name().is_some_and(|name| name.starts_with(prefix)))
        .collect()
}

fn labels(harness: &Harness<impl cpui::App>) -> Vec<String> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect()
}

#[test]
fn mermaid_diagrams_render_canvas_and_unsupported_falls_back_to_error_and_source() {
    let markdown = "# 图表\n\n\
```mermaid\n\
graph LR\n\
    A[开始] --> B[结束]\n\
```\n\n\
```mermaid\n\
sequenceDiagram\n\
    participant A\n\
    participant B\n\
    A->>B: 你好\n\
```\n\n\
```mermaid\n\
pie title 占比\n\
    \"甲\" : 1\n\
    \"乙\" : 2\n\
```\n\n\
```mermaid\n\
classDiagram\n\
    A <|-- B\n\
```\n\n\
```mermaid\n\
zenDiagram\n\
    X --> 未知节点\n\
```\n";
    let (root, file) = write_doc("mermaid", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 1400),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let canvases = named(&harness, "mermaid:");
    assert_eq!(
        canvases.len(),
        4,
        "flowchart, sequence, pie and class diagrams render as canvas"
    );
    let first = canvases[0].rect();
    assert!(first.w > 60.0 && first.h > 30.0);
    assert!(
        common::ink_pixels(&harness, first, 1100.) > 30,
        "flowchart canvas draws ink"
    );

    let texts = labels(&harness);
    assert!(
        texts
            .iter()
            .any(|label| label.contains("不支持的 Mermaid 图")),
        "unsupported diagram shows localized reason: {texts:?}"
    );
    assert!(
        texts.iter().any(|label| label.contains("X --> 未知节点")),
        "unsupported diagram falls back to source card"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn svg_and_gif_images_render_and_unsupported_svg_shows_placeholder() {
    let root = std::env::temp_dir().join(format!("aimio-w3-{}-images", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
        <rect width="160" height="80" fill="#e5e7eb"/>
        <circle cx="40" cy="40" r="20" fill="#4e83fd" stroke="#1f2329" stroke-width="2"/>
        <path d="M80 60 L100 20 L120 60 Z" fill="#34c724"/>
        <text x="80" y="74" font-size="12" text-anchor="middle" fill="#374151">SVG</text>
    </svg>"##;
    fs::write(root.join("pic.svg"), svg).unwrap();
    let gif_url = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    let bad_svg = "data:image/svg+xml,%3Csvg%3E";
    let markdown = format!(
        "# 图片\n\n![本地 SVG](pic.svg)\n\n![GIF 首帧]({gif_url})\n\n![坏 SVG]({bad_svg})\n"
    );
    let file = root.join("doc.md");
    fs::write(&file, &markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 900),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let svg_canvas = named(&harness, "本地 SVG");
    assert_eq!(svg_canvas.len(), 1, "local SVG renders as canvas");
    let rect = svg_canvas[0].rect();
    assert!(rect.w > 100.0 && rect.h > 50.0, "svg size: {rect:?}");
    assert!(
        common::ink_pixels(&harness, rect, 1100.) > 80,
        "svg canvas draws filled shapes"
    );

    let texts = labels(&harness);
    assert!(texts.iter().any(|label| label == "GIF 首帧"));
    assert!(
        texts
            .iter()
            .any(|label| label.contains("图片加载失败") || label.contains("Image failed to load")),
        "malformed SVG shows failure placeholder: {texts:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn html_images_inline_paragraph_images_and_link_wrapped_markdown_images_render() {
    let root = std::env::temp_dir().join(format!("aimio-w3-{}-html", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
        <rect width="160" height="80" fill="#e5e7eb"/>
        <circle cx="40" cy="40" r="20" fill="#4e83fd"/>
    </svg>"##;
    fs::write(root.join("pic.svg"), svg).unwrap();
    let markdown = "# HTML 图片\n\n\
<img src=\"pic.svg\" alt=\"块级图片\" width=\"120\">\n\n\
段落前 <img src=\"pic.svg\" alt=\"内联图片\" width=\"80\"> 段落中。\n\n\
[![链接图](pic.svg)](https://example.com)\n";
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 900),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    let block = named(&harness, "块级图片");
    assert_eq!(block.len(), 1, "HTML <img> renders as SVG canvas");
    assert!(
        (block[0].rect().w - 120.0).abs() < 2.0,
        "width attribute caps svg width: {:?}",
        block[0].rect()
    );
    let inline = named(&harness, "内联图片");
    assert_eq!(
        inline.len(),
        1,
        "inline HTML <img> inside a paragraph renders"
    );
    assert!((inline[0].rect().w - 80.0).abs() < 2.0);
    let link_img = named(&harness, "链接图");
    assert_eq!(
        link_img.len(),
        1,
        "Markdown [![alt](img)](link) renders the image"
    );
    let texts = labels(&harness);
    assert!(texts.iter().any(|label| label.contains("段落前")));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn outline_jump_aligns_sequence_heading_and_keeps_diagram_visible() {
    let filler = "这是用于撑开页面高度的长段落文字。".repeat(8);
    let mut markdown = String::from("# 跳转测试\n\n## 顶部\n\n");
    for _ in 0..14 {
        markdown.push_str(&filler);
        markdown.push_str("\n\n");
    }
    markdown.push_str(
        "## 流程图\n\n```mermaid\ngraph LR\n    A[开始] --> B[结束]\n```\n\n\
         ## 序列图\n\n```mermaid\nsequenceDiagram\n    participant U as 用户\n    participant S as 服务\n    U->>S: 请求\n    S-->>U: 响应\n```\n\n",
    );
    for _ in 0..14 {
        markdown.push_str(&filler);
        markdown.push_str("\n\n");
    }
    let (root, file) = write_doc("outline", &markdown);
    let mut harness = Harness::with(
        Setup::new().size(1404, 906),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    // 打开目录面板。
    harness.click_at((307.0, 74.0));
    harness.settle();
    settle_local_images(&mut harness);
    let entries: Vec<(String, Rect)> = harness
        .all(Role::Label)
        .into_iter()
        .filter(|el| el.rect().x < 420.0)
        .filter_map(|el| el.name().map(|name| (name.to_owned(), el.rect())))
        .collect();
    let target = entries
        .iter()
        .find(|(name, _)| name == "序列图")
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("outline entry 序列图 not found: {entries:?}"));
    harness.click_at((target.x + 40.0, target.y + target.h / 2.0));
    harness.settle();
    settle_local_images(&mut harness);
    for _ in 0..30 {
        harness.frame();
    }
    let body_heading = harness
        .all(Role::Label)
        .into_iter()
        .filter(|el| el.rect().x >= 420.0)
        .filter(|el| el.name() == Some("序列图"))
        .map(|el| el.rect())
        .next()
        .expect("body heading 序列图");
    assert!(
        body_heading.y >= 40.0 && body_heading.y <= 130.0,
        "sequence heading should align near the top, got {:?}",
        body_heading
    );
    let diagram = harness
        .all(Role::Image)
        .into_iter()
        .find(|el| {
            el.name()
                .is_some_and(|name| name.starts_with("mermaid: sequenceDiagram"))
        })
        .expect("sequence diagram canvas");
    let rect = diagram.rect();
    assert!(
        rect.h > 60.0,
        "sequence diagram should be laid out: {rect:?}"
    );
    assert!(
        rect.y > 40.0 && rect.y + rect.h <= 906.0,
        "sequence diagram should be fully inside the viewport after jump: {rect:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn svg_image_canvas_is_clipped_to_rounded_corners() {
    let root = std::env::temp_dir().join(format!("aimio-rounded-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("solid.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
            <rect width="160" height="80" fill="#1f3a93"/>
        </svg>"##,
    )
    .unwrap();
    let file = root.join("doc.md");
    fs::write(&file, "# 圆角\n\n![圆角 SVG](solid.svg)\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    let canvas = named(&harness, "圆角 SVG");
    assert_eq!(canvas.len(), 1);
    let rect = canvas[0].rect();
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / 1100.0;
    let pixel = |x: f32, y: f32| -> (u32, u32, u32) {
        let px = ((x * scale).floor() as usize).min(snapshot.width as usize - 1);
        let py = ((y * scale).floor() as usize).min(snapshot.height as usize - 1);
        let value = snapshot.pixels[py * snapshot.width as usize + px] & 0x00ff_ffff;
        ((value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff)
    };
    let (r, g, b) = pixel(rect.x + 1.0, rect.y + 1.0);
    assert!(
        (r + g + b) / 3 > 200,
        "corner should be clipped to background: ({r},{g},{b})"
    );
    let (r, g, b) = pixel(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    assert!(
        (r + g + b) / 3 < 120,
        "center should keep the image color: ({r},{g},{b})"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn editor_vector_image_renders_in_rounded_overlay() {
    let root = std::env::temp_dir().join(format!("aimio-editor-svg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("solid.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
            <rect width="160" height="80" fill="#1f3a93"/>
        </svg>"##,
    )
    .unwrap();
    let file = root.join("doc.md");
    fs::write(&file, "# 编辑\n\n![编辑矢量](solid.svg)\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 800),
        aimio_app::offscreen("document", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    let canvas = named(&harness, "编辑矢量");
    assert_eq!(canvas.len(), 1, "editor vector image canvas present");
    let rect = canvas[0].rect();
    assert!(rect.w > 100.0 && rect.h > 50.0, "editor svg size: {rect:?}");
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / 1100.0;
    let pixel = |x: f32, y: f32| -> (u32, u32, u32) {
        let px = ((x * scale).floor() as usize).min(snapshot.width as usize - 1);
        let py = ((y * scale).floor() as usize).min(snapshot.height as usize - 1);
        let value = snapshot.pixels[py * snapshot.width as usize + px] & 0x00ff_ffff;
        ((value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff)
    };
    let (r, g, b) = pixel(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    assert!(
        (r + g + b) / 3 < 120,
        "editor vector image draws ink: ({r},{g},{b})"
    );
    let (r, g, b) = pixel(rect.x + 1.0, rect.y + 1.0);
    assert!(
        (r + g + b) / 3 > 180,
        "editor vector corner clipped to background: ({r},{g},{b})"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn html_table_cell_images_render_with_declared_widths() {
    let root = std::env::temp_dir().join(format!("aimio-html-table-img-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("solid.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
            <rect width="160" height="80" fill="#1f3a93"/>
        </svg>"##,
    )
    .unwrap();
    let markdown = "\
<table>
  <tr>
    <td align=\"center\"><img src=\"solid.svg\" alt=\"表格图\" width=\"120\"><br><b>表格图题</b></td>
    <td width=\"220\">说明文字</td>
  </tr>
</table>

<table>
  <tr>
    <td><img src=\"solid.svg\" alt=\"百分比图\" width=\"100%\"></td>
    <td>说明文字二</td>
  </tr>
</table>
";
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1100, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    let fixed = named(&harness, "表格图");
    assert_eq!(fixed.len(), 1, "table cell <img> renders as an image");
    let rect = fixed[0].rect();
    assert!(
        (rect.w - 120.0).abs() < 2.0 && (rect.h - 60.0).abs() < 2.0,
        "fixed px width inside cell: {rect:?}"
    );
    let percent = named(&harness, "百分比图");
    assert_eq!(percent.len(), 1, "percentage <img> renders as an image");
    let rect = percent[0].rect();
    assert!(
        rect.w > 60.0 && rect.w < 240.0 && (rect.h - rect.w / 2.0).abs() < 2.0,
        "percentage width fills part of the cell and keeps aspect: {rect:?}"
    );
    let texts = labels(&harness);
    assert!(texts.iter().any(|label| label.contains("表格图题")));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn remote_image_shows_placeholder_and_does_not_crash() {
    let markdown = "# 远程\n\n![远程图片](http://127.0.0.1:1/remote.png)\n";
    let (root, file) = write_doc("remote", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 600),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    // 失败后占位提示仍在，且不会逐帧重试/崩溃。
    let texts = labels(&harness);
    assert!(
        texts
            .iter()
            .any(|label| label.contains("远程图片(http://127.0.0.1:1/remote.png)")),
        "remote placeholder label present: {texts:?}"
    );
    harness.frame();
    harness.frame();
    let texts = labels(&harness);
    assert!(texts.iter().any(|label| label.contains("远程图片")));
    let _ = fs::remove_dir_all(&root);
}

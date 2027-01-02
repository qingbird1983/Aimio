//! W5 布局测试：自研表格（富文本/对齐/表头底色/宽表横向滚动）与图片 lightbox 交互。

use std::fs;
use std::path::PathBuf;

use cpui::{Key, Rect};
use cpui_test::{Harness, Role, Setup};

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240" viewBox="0 0 320 240">
    <rect width="320" height="240" rx="12" fill="#4e83fd"/>
    <circle cx="90" cy="120" r="48" fill="#ffffff"/>
    <text x="190" y="132" font-size="28" text-anchor="middle" fill="#ffffff">W5</text>
</svg>"##;

mod common;

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w5-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

/// 本地图片改为后台解码（Q-211）：等待解码回填后再做命中/几何断言。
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

fn write_svg(root: &std::path::Path) {
    fs::write(root.join("pic.svg"), SVG).unwrap();
}

fn labels(harness: &Harness<impl cpui::App>) -> Vec<(String, Rect)> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(|name| (name.to_owned(), element.rect())))
        .collect()
}

fn images(harness: &Harness<impl cpui::App>, name: &str) -> Vec<Rect> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| element.name() == Some(name))
        .map(|element| element.rect())
        .collect()
}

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

/// Q-245：普通预览图单击不放大，双击才打开查看器。
fn double_click_at(harness: &mut Harness<impl cpui::App>, at: (f32, f32)) {
    harness.click_at(at);
    harness.click_at(at);
    harness.settle();
}

fn overlay_image(harness: &Harness<impl cpui::App>, name: &str) -> Rect {
    images(harness, name)
        .into_iter()
        .max_by(|a, b| a.w.total_cmp(&b.w))
        .expect("overlay image")
}

fn zoom_percent(harness: &Harness<impl cpui::App>) -> Option<u32> {
    labels(harness).into_iter().find_map(|(name, _)| {
        let value = name.strip_suffix('%')?;
        value.parse::<u32>().ok()
    })
}

#[test]
fn table_renders_rich_cells_alignment_header_and_wide_scroll() {
    let markdown = "\
| 左列 | 中间 | 右侧 |
| :-- | :-: | --: |
| **粗体** | *斜体* | ~~删除线~~ |
| `code` | [示例链接](https://example.com) | 普通文字 |

| 列一 | 列二 | 列三 | 列四 | 列五 | 列六 |
| :-- | :-: | --: | :-- | :-: | --: |
| 很宽的列内容甲很宽很宽的列 | wide column content text more | 12345 | 很宽的列内容乙很宽很宽 | more words extra | 67890 |
| 内容甲甲甲内容甲甲甲内容 | another long english cell text | 54321 | 内容乙乙乙内容乙乙 | extra words long | 09876 |
";
    let (root, file) = write_doc("table", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let all_labels = labels(&harness);
    let text = |needle: &str| {
        all_labels
            .iter()
            .find(|(name, _)| name.contains(needle))
            .map(|(name, rect)| (name.clone(), *rect))
            .unwrap_or_else(|| panic!("label {needle} missing: {all_labels:?}"))
    };
    // 富文本单元格：粗/斜/删/码/链接都渲染出文本；链接有 Link 角色。
    assert!(text("粗体").0.contains("粗体"));
    assert!(text("斜体").0.contains("斜体"));
    assert!(text("删除线").0.contains("删除线"));
    assert!(text("code").0.contains("code"));
    assert!(
        links(&harness)
            .iter()
            .any(|(name, _)| name.contains("示例链接")),
        "table link cell keeps link role: {:?}",
        links(&harness)
    );

    // GFM 对齐：同一行三列文本的墨迹水平位置依次递增。
    let left = ink_x_range(&harness, text("粗体").1, 1100.).expect("left ink");
    let center = ink_x_range(&harness, text("斜体").1, 1100.).expect("center ink");
    let right = ink_x_range(&harness, text("删除线").1, 1100.).expect("right ink");
    let mid = |range: (f32, f32)| (range.0 + range.1) / 2.0;
    assert!(
        mid(center) > mid(left) + 60.0 && mid(right) > mid(center) + 60.0,
        "column alignment shifts ink: {left:?} {center:?} {right:?}"
    );

    // Phase-6 ArcMD 纸面：表头底色 #F2F3F5，表格线 #DEE0E3。
    assert!(
        count_pixels(&harness, 0xf2f3f5) > 2000,
        "header background should paint"
    );
    assert!(
        count_pixels(&harness, 0xdee0e3) > 500,
        "table borders (header/outer/column lines) should paint"
    );

    // 宽表：第二张表总列宽超过可用宽 → 横向滚动容器；滚动后第一列左移。
    let first_before = text("列一").1;
    // 把指针放到宽表区域滚动（横向 delta）。
    let wide_y = first_before.y + first_before.h / 2.0;
    harness.scroll_at((first_before.x + 120.0, wide_y), 200.0, 0.0);
    harness.settle();
    let first_after = labels(&harness)
        .into_iter()
        .find(|(name, _)| name == "列一")
        .map(|(_, rect)| rect)
        .expect("列一 after scroll");
    assert!(
        first_after.x < first_before.x - 20.0,
        "wide table should scroll horizontally: before {:?} after {:?}",
        first_before,
        first_after
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn lightbox_opens_zooms_pans_and_closes() {
    let root = std::env::temp_dir().join(format!("aimio-w5-{}-lightbox", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    write_svg(&root);
    let file = root.join("doc.md");
    fs::write(&file, "# 图片\n\n![大图](pic.svg)\n\n![小图](pic.svg)\n").unwrap();
    let (ww, wh) = (800.0f32, 600.0f32);
    let mut harness = Harness::with(
        Setup::new().size(ww as u32, wh as u32),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    // 点击第一张图片打开 lightbox。
    let preview = images(&harness, "大图");
    assert!(!preview.is_empty(), "preview image rendered");
    let target = preview[0];
    double_click_at(
        &mut harness,
        (target.x + target.w / 2.0, target.y + target.h / 2.0),
    );
    harness.settle();
    assert_eq!(
        zoom_percent(&harness),
        Some(100),
        "lightbox opens at 100%: {:?}",
        labels(&harness)
    );
    // 遮罩盖住整窗：靠边缘的空白像素被压暗（亮色页面背景 #ffffff 混合黑色 78%）。
    assert!(
        count_pixels(&harness, 0xffffff) < 150_000,
        "dark scrim should cover most of the white page"
    );

    // 1x 适配后图像居中（320x240，视口 800x600，边距 48 → fit=1）。
    let first = overlay_image(&harness, "大图");
    assert!(
        (first.w - 320.0).abs() < 2.0
            && (first.x - (ww - 320.0) / 2.0).abs() < 4.0
            && (first.y - (wh - 240.0) / 2.0).abs() < 4.0,
        "1x image centered: {first:?}"
    );

    // 按钮缩放：控制条 % 文本居中；+ 按钮在右侧 48px 处。
    let percent_rect = labels(&harness)
        .into_iter()
        .find(|(name, _)| name == "100%")
        .map(|(_, rect)| rect)
        .expect("100% label");
    let bar_y = percent_rect.y + percent_rect.h / 2.0;
    let center_x = percent_rect.x + percent_rect.w / 2.0;
    harness.click_at((center_x + 48.0, bar_y));
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(125), "plus button steps zoom");
    harness.click_at((center_x - 48.0, bar_y));
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(100), "minus button steps back");

    // 滚轮放大到上限 800%（绝对比例 10%~800%，Q-245）。
    harness.scroll_at((ww / 2.0, wh / 2.0), 0.0, -1400.0);
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(800), "wheel zooms up to 8x");
    // cpui 0.5 起无障碍矩形裁到视口：放大后的图片 a11y rect 只反映可见区域（800x600），
    // 实际显示尺寸（320x240 → 2560x1920）改由 lightbox 视图状态断言。
    let (scale, _) = harness.app.lightbox_view().expect("lightbox open");
    assert!((scale - 8.0).abs() < 0.01, "8x image scale: {scale}");

    // 放大后拖动平移：按住图片中心拖动 (+48, +36) 在收界内（max pan = 880, 660）。
    let cx = ww / 2.0;
    let cy = wh / 2.0;
    let (_, before_pan) = harness.app.lightbox_view().expect("lightbox open");
    harness.press_at((cx, cy));
    harness.move_to((cx + 48.0, cy + 36.0));
    harness.frame();
    harness.release_at((cx + 48.0, cy + 36.0));
    harness.settle();
    let (_, after_pan) = harness.app.lightbox_view().expect("lightbox open");
    assert!(
        (after_pan.0 - before_pan.0 - 48.0).abs() < 6.0
            && (after_pan.1 - before_pan.1 - 36.0).abs() < 6.0,
        "drag pans zoomed image: before {before_pan:?} after {after_pan:?}"
    );

    // Esc 关闭。
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(zoom_percent(&harness), None, "Esc closes lightbox");

    // 点遮罩（左上角空白）关闭。
    let target = images(&harness, "大图")[0];
    double_click_at(
        &mut harness,
        (target.x + target.w / 2.0, target.y + target.h / 2.0),
    );
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(100));
    harness.click_at((12.0, wh - 12.0));
    harness.settle();
    assert_eq!(
        zoom_percent(&harness),
        None,
        "clicking scrim closes lightbox"
    );

    // 关闭按钮（工具条最右，Q-245 由右上角移入）关闭。
    let target = images(&harness, "大图")[0];
    double_click_at(
        &mut harness,
        (target.x + target.w / 2.0, target.y + target.h / 2.0),
    );
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(100));
    harness.click(
        cpui_test::Role::Button,
        common::label("preview-lightbox-close"),
    );
    harness.settle();
    assert_eq!(zoom_percent(&harness), None, "close button closes lightbox");
    let _ = fs::remove_dir_all(&root);
}

/// 打开 lightbox 后滚轮只缩放图片，不能把遮罩背后的阅读正文一起滚走。
#[test]
fn lightbox_wheel_does_not_scroll_document_behind_it() {
    let mut markdown = String::from("![大图](pic.svg)\n\n");
    for index in 0..120 {
        markdown.push_str(&format!("长文档段落 {index}，用于撑开可滚动的阅读区。\n\n"));
    }
    let (root, file) = write_doc("lightbox-wheel", &markdown);
    write_svg(&root);
    let (ww, wh) = (800.0f32, 600.0f32);
    let mut harness = Harness::with(
        Setup::new().size(ww as u32, wh as u32),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    let target = images(&harness, "大图")[0];
    double_click_at(
        &mut harness,
        (target.x + target.w / 2.0, target.y + target.h / 2.0),
    );
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(100), "lightbox opens");
    let offset_before = harness.app.reading_scroll_offset();
    assert!(offset_before.abs() < 0.5, "starts at top: {offset_before}");
    harness.scroll_at((ww / 2.0, wh / 2.0), 0.0, -600.0);
    harness.settle();
    let zoomed = zoom_percent(&harness).expect("lightbox still open");
    assert!(zoomed > 100, "wheel zooms the lightbox image: {zoomed}%");
    // 真实滚动偏移（旧测试断言 a11y 内容坐标 rect 是假阳性，Q-245 改真值）。
    let offset_while_open = harness.app.reading_scroll_offset();
    assert!(
        (offset_while_open - offset_before).abs() < 0.5,
        "wheel over the lightbox must not scroll the document behind it: {offset_before} -> {offset_while_open}"
    );
    harness.key(Key::Escape);
    harness.settle();
    let offset_after = harness.app.reading_scroll_offset();
    assert!(
        (offset_after - offset_before).abs() < 0.5,
        "document scroll stays put after closing the lightbox: {offset_before} -> {offset_after}"
    );
    // 对照：查看器关闭后滚轮确实能滚正文（证明偏移钩子有效）。
    harness.scroll_at((ww / 2.0, wh - 100.0), 0.0, 400.0);
    harness.settle();
    let offset_scrolled = harness.app.reading_scroll_offset();
    assert!(
        offset_scrolled > offset_after + 20.0,
        "document scrolls normally once the viewer is closed: {offset_after} -> {offset_scrolled}"
    );
    let _ = fs::remove_dir_all(&root);
}

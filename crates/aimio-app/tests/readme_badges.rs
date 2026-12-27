//! ArcMD / cc-haha README 顶部样式回归（离线夹具，2026-12-20 取自两仓 README 结构）：
//! - ArcMD：顶部 `width="400"` logo、连续链接徽标行（自动换行）、`<sub>` 副标题；
//! - cc-haha：顶部 `width="960"` cover、下载平台徽标（`<a><img></a>`）、HTML 特性表格内图片。
//!
//! 不访问网络、不写死本机参考仓路径：SVG 资产在临时文档目录内生成，仅保留结构/尺寸/亮暗语义。

use std::fs;
use std::path::PathBuf;

use cpui_test::{Harness, Role, Setup};

mod common;

fn svg(width: u32, height: u32, fill: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="{fill}"/></svg>"##
    )
}

fn write_readme_fixture(tag: &str) -> (PathBuf, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("aimio-readme-badges-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let assets = [
        ("logo.svg", 400, 120, "#1f3a93"),
        ("badge-build.svg", 280, 28, "#2563eb"),
        ("badge-license.svg", 280, 28, "#16a34a"),
        ("badge-version.svg", 280, 28, "#9333ea"),
        ("badge-downloads.svg", 280, 28, "#ea580c"),
        ("cover.svg", 960, 360, "#0f766e"),
        ("badge-windows.svg", 180, 28, "#0369a1"),
        ("badge-macos.svg", 180, 28, "#475569"),
        ("cell.svg", 80, 40, "#b91c1c"),
    ];
    for (name, w, h, fill) in assets {
        fs::write(root.join(name), svg(w, h, fill)).unwrap();
    }
    let markdown = r#"<img src="logo.svg" alt="ArcMD Logo" width="400">

[![Build](badge-build.svg)](https://example.com/build) [![License](badge-license.svg)](https://example.com/license) [![Version](badge-version.svg)](https://example.com/version) [![Downloads](badge-downloads.svg)](https://example.com/downloads)

<sub>文档站 · English</sub>

## cc-haha Cover

<img src="cover.svg" alt="cc-haha Cover" width="960">

<a href="https://example.com/download/windows"><img src="badge-windows.svg" alt="Download Windows"></a> <a href="https://example.com/download/macos"><img src="badge-macos.svg" alt="Download macOS"></a>

<table>
<tr><td><img src="cell.svg" alt="Feature Icon" width="80"></td><td>跨平台特性说明</td></tr>
</table>
"#;
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

/// 本地图片改为后台解码（Q-211）：等待解码回填后再断言真实图片尺寸/绘制。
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

fn named(harness: &Harness<impl cpui::App>, name: &str) -> Vec<cpui::Rect> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| element.name() == Some(name))
        .map(|element| element.rect())
        .collect()
}

fn labels(harness: &Harness<impl cpui::App>) -> Vec<String> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect()
}

fn ink_pixels(harness: &Harness<impl cpui::App>, rect: cpui::Rect, window_width: f32) -> usize {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let x0 = (rect.x * scale).floor().max(0.) as usize;
    let y0 = (rect.y * scale).floor().max(0.) as usize;
    let x1 = ((rect.x + rect.w) * scale).ceil() as usize;
    let y1 = ((rect.y + rect.h) * scale).ceil() as usize;
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let mut count = 0;
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            let pixel = snapshot.pixels[y * width + x] & 0x00ff_ffff;
            let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            if (r * 3 + g * 6 + b) / 10 < 180 {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn readme_top_logo_badge_rows_and_download_images_render_like_legacy() {
    let (root, file) = write_readme_fixture("wide");
    let mut harness = Harness::with(
        Setup::new().size(1100, 1700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);

    // 顶部 logo：显式 width=400、无题注、位图实际绘制。
    let logo = named(&harness, "ArcMD Logo");
    assert_eq!(logo.len(), 1, "ArcMD top logo renders once");
    assert!(
        (logo[0].w - 400.0).abs() < 2.0 && (logo[0].h - 120.0).abs() < 2.0,
        "logo keeps declared width and aspect: {:?}",
        logo[0]
    );
    assert!(
        ink_pixels(&harness, logo[0], 1100.0) > 100,
        "logo draws ink"
    );

    // 连续链接徽标：同一段落横向流式排布，列宽不足时自动换行。
    let badges =
        ["Build", "License", "Version", "Downloads"].map(|name| (name, named(&harness, name)));
    for (name, rects) in &badges {
        assert_eq!(rects.len(), 1, "badge `{name}` renders once");
        assert!(
            (rects[0].w - 280.0).abs() < 2.0,
            "badge `{name}` natural width"
        );
    }
    let rects: Vec<cpui::Rect> = badges.iter().map(|(_, rects)| rects[0]).collect();
    assert_eq!(rects[0].y, rects[1].y, "first badge row shares y");
    assert!(rects[0].x < rects[1].x);
    assert!(
        rects.iter().any(|r| (r.y - rects[0].y).abs() > 1.0),
        "four 280px badges wrap within the reading column: {rects:?}"
    );
    assert!(
        rects.iter().all(|r| r.h > 20.0 && r.w > 100.0),
        "badges are laid out as images: {rects:?}"
    );

    // `<sub>` 片段按行内语义排版，不泄漏标签字形。
    let texts = labels(&harness);
    assert!(
        texts
            .iter()
            .any(|label| label.contains("文档站") && label.contains("English")),
        "sub text renders: {texts:?}"
    );
    assert!(
        texts.iter().all(|label| !label.contains("<sub>")),
        "raw <sub> tag never leaks into text"
    );

    // cover：960px 声明宽被列宽封顶且保持比例，无旧题注。
    let cover = named(&harness, "cc-haha Cover");
    assert_eq!(cover.len(), 1, "cover image renders once");
    assert!(
        cover[0].w < 960.0 && cover[0].w > 300.0,
        "cover is capped to column width: {:?}",
        cover[0]
    );
    assert!(
        (cover[0].h - cover[0].w * 360.0 / 960.0).abs() < 2.0,
        "cover keeps aspect: {:?}",
        cover[0]
    );

    // 下载平台徽标（HTML 锚包图）：两图同处一行。
    let win = named(&harness, "Download Windows");
    let mac = named(&harness, "Download macOS");
    assert_eq!(win.len(), 1);
    assert_eq!(mac.len(), 1);
    assert_eq!(win[0].y, mac[0].y, "download badges share a row");
    assert!(win[0].x < mac[0].x);

    // HTML 表格单元格图片：按 width=80 缩放并撑高单元格行。
    let cell = named(&harness, "Feature Icon");
    assert_eq!(cell.len(), 1, "table cell image renders");
    assert!(
        (cell[0].w - 80.0).abs() < 2.0 && (cell[0].h - 40.0).abs() < 2.0,
        "table cell <img width> applies: {:?}",
        cell[0]
    );
    assert!(
        texts.iter().any(|label| label.contains("跨平台特性说明")),
        "table cell text renders beside image"
    );
    let _ = fs::remove_dir_all(&root);
}

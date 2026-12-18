//! 离屏自检截图:无窗口渲染一页 → PNG(ADR-0002;Phase-1 交付循环的前置)。
//!
//! 用法:
//! `cargo run -p aimio-app --example shot -- --page settings --size 1400x900 --theme dark
//!  --out tmp/shots/settings.png`
//!
//! 页面:`empty` / `document` / `preview` / `settings` / `settings/translation` 等分区 /
//! `gallery` / `home` / `library-overview`。`--path` 对 document/preview 指定 Markdown 文件,
//! 对 gallery 指定目录,对 home 可给最近打开样本文档;`--workspace` 给侧栏准备一个工作区
//! (离屏下同步扫描)。
//! 字体用机器字体集:中文可显示;自检只求观感对照,不求跨机器逐像素一致。

use std::path::PathBuf;

fn main() {
    let mut page = String::from("empty");
    let mut width = 1400.0f32;
    let mut height = 900.0f32;
    let mut scale = 1.0f32;
    let mut dark = false;
    let mut path: Option<PathBuf> = None;
    let mut workspace: Option<PathBuf> = None;
    let mut out = PathBuf::from("tmp/shots/shot.png");
    let mut hover: Option<(f32, f32)> = None;
    let mut click_ats: Vec<(f32, f32)> = Vec::new();
    let mut clicks: Vec<String> = Vec::new();
    let mut scroll: Option<(f32, f32)> = None;
    let mut wait_ms: u64 = 0;
    let mut after_ms: u64 = 0;
    let tree = std::env::args().any(|arg| arg == "--tree");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        let value = |index: usize, args: &[String]| args.get(index + 1).cloned();
        match arg {
            "--page" => {
                if let Some(value) = value(index, &args) {
                    page = value;
                }
            }
            "--size" => {
                if let Some((w, h)) = value(index, &args)
                    .as_deref()
                    .and_then(|s| s.split_once('x'))
                {
                    width = w.parse().unwrap_or(width);
                    height = h.parse().unwrap_or(height);
                }
            }
            "--scale" => {
                if let Some(value) = value(index, &args) {
                    scale = value.parse().unwrap_or(scale);
                }
            }
            "--theme" => {
                dark = value(index, &args).is_some_and(|theme| theme == "dark");
            }
            "--path" => path = value(index, &args).map(PathBuf::from),
            "--workspace" => workspace = value(index, &args).map(PathBuf::from),
            "--out" => {
                if let Some(value) = value(index, &args) {
                    out = PathBuf::from(value);
                }
            }
            "--hover" => {
                if let Some((x, y)) = value(index, &args)
                    .as_deref()
                    .and_then(|s| s.split_once(','))
                {
                    hover = Some((x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
                }
            }
            "--clickat" => {
                if let Some((x, y)) = value(index, &args)
                    .as_deref()
                    .and_then(|s| s.split_once(','))
                {
                    click_ats.push((x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
                }
            }
            "--click" => {
                if let Some(value) = value(index, &args) {
                    clicks.extend(value.split(',').map(str::to_owned));
                }
            }
            "--scroll" => {
                if let Some((x, y)) = value(index, &args)
                    .as_deref()
                    .and_then(|s| s.split_once(','))
                {
                    scroll = Some((x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
                }
            }
            "--wait-ms" => {
                if let Some(ms) = value(index, &args) {
                    wait_ms = ms.parse().unwrap_or(0);
                }
            }
            "--after-ms" => {
                if let Some(ms) = value(index, &args) {
                    after_ms = ms.parse().unwrap_or(0);
                }
            }
            "--tree" => {}
            other => {
                eprintln!("未知参数 {other}");
                std::process::exit(2);
            }
        }
        // 每个带值参数都跳过它的值。
        index += usize::from(matches!(
            arg,
            "--page"
                | "--size"
                | "--scale"
                | "--theme"
                | "--path"
                | "--workspace"
                | "--out"
                | "--hover"
                | "--click"
                | "--clickat"
                | "--scroll"
                | "--wait-ms"
                | "--after-ms"
        )) + 1;
    }

    let theme = aimio_app::theme(dark);
    let setup = cpui_test::Setup::new()
        .size(width, height)
        .scale(scale)
        .theme(theme)
        .fonts(aimio_app::document_fonts());
    let mut harness =
        cpui_test::Harness::with(setup, aimio_app::offscreen(&page, path, workspace, dark));
    harness.settle();
    // Q-158：宫格缩略图改为后台按目录加载 + 淡入；未显式给 --wait-ms 时也等待后台与
    // 淡入走完再截图，避免自检图拍到固定骨架。
    let wait_ms = if wait_ms == 0 && (page == "gallery" || page.starts_with("gallery+")) {
        1000
    } else {
        wait_ms
    };
    // 后台解析(大文档约 130ms)在真实时间上跑:等待期间持续画帧,让结果落地。
    if wait_ms > 0 {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(wait_ms);
        while std::time::Instant::now() < deadline {
            harness.advance(std::time::Duration::from_millis(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        harness.settle();
    }
    for name in &clicks {
        if let Some(label) = name.strip_prefix('@') {
            harness.click(cpui_test::Role::Label, label);
        } else if let Some(label) = name.strip_prefix("radio:") {
            harness.click(cpui_test::Role::RadioButton, label);
        } else {
            harness.click(cpui_test::Role::Button, name);
        }
        harness.settle();
    }
    for at in click_ats {
        harness.click_at(at);
        harness.settle();
    }
    if let Some(at) = hover {
        harness.move_to(at);
        harness.settle();
    }
    if let Some((x, dy)) = scroll {
        harness.scroll_at((x, 300.), 0., dy);
        harness.settle();
    }
    // 点击触发的后台工作(翻译等)在真实时间上跑:持续画帧直到窗口结束。
    if after_ms > 0 {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(after_ms);
        while std::time::Instant::now() < deadline {
            harness.advance(std::time::Duration::from_millis(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        harness.settle();
    }

    if tree {
        for role in [cpui_test::Role::Heading, cpui_test::Role::Label] {
            for element in harness.all(role) {
                println!("{role:?}: {:?}", element.name());
            }
        }
    }

    let image = harness.snapshot();
    let rgba: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|&pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 0xff])
        .collect();
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let png = cpui_render::png::encode(image.width, image.height, &rgba);
    if let Err(error) = std::fs::write(&out, png) {
        eprintln!("写入 {} 失败:{error}", out.display());
        std::process::exit(1);
    }
    println!(
        "{page} {}x{} → {}",
        image.width,
        image.height,
        out.display()
    );
}

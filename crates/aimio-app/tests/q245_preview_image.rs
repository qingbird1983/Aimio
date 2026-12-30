//! Q-245 预览图片交互、查看器升级与右键菜单行为测试。

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aimio_markdown::media::image::encode::encode_rgba_png;
use cpui::{Key, Rect};
use cpui_test::{Element, Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("aimio-q245-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn solid_rgba(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    color
        .iter()
        .copied()
        .cycle()
        .take((width * height * 4) as usize)
        .collect()
}

/// 生成指定纯色 PNG；返回文件原始字节。
fn write_png(path: &Path, width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let bytes = encode_rgba_png(width, height, &solid_rgba(width, height, color)).unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}

fn open_preview(root: &Path, markdown: &str, size: (u32, u32)) -> Harness<aimio_app::Offscreen> {
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(size.0, size.1),
        aimio_app::offscreen("preview", Some(file), Some(root.to_path_buf()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    settle_local_images(&mut harness);
    harness
}

fn settle_local_images(harness: &mut Harness<aimio_app::Offscreen>) {
    let deadline = Instant::now() + Duration::from_millis(common::WAIT_MS);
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

fn mermaid_rects(harness: &Harness<impl cpui::App>) -> Vec<Rect> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|e| e.name().is_some_and(|name| name.starts_with("mermaid:")))
        .map(|e| e.rect())
        .collect()
}

fn labels(harness: &Harness<impl cpui::App>) -> Vec<(String, Rect)> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(|name| (name.to_owned(), element.rect())))
        .collect()
}

fn has_label(harness: &Harness<impl cpui::App>, text: &str) -> bool {
    labels(harness).iter().any(|(name, _)| name == text)
}

fn images(harness: &Harness<impl cpui::App>, name: &str) -> Vec<Rect> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| element.name() == Some(name))
        .map(|element| element.rect())
        .collect()
}

fn preview_image(harness: &Harness<impl cpui::App>, name: &str) -> Rect {
    // 查看器打开前预览图是唯一同名 Image。
    images(harness, name)
        .into_iter()
        .max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
        .unwrap_or_else(|| {
            let present: Vec<_> = harness
                .all(Role::Image)
                .into_iter()
                .map(|e| (e.name().unwrap_or("").to_owned(), e.rect()))
                .collect();
            panic!("preview image {name:?} missing; images={present:?}");
        })
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

fn button(harness: &Harness<impl cpui::App>, name: &str) -> Rect {
    harness
        .all(Role::Button)
        .into_iter()
        .find(|element| element.name() == Some(name))
        .unwrap_or_else(|| panic!("button {name:?} missing"))
        .rect()
}

fn click_button(harness: &mut Harness<aimio_app::Offscreen>, name: &str) {
    let at = center(button(harness, name));
    harness.click_at(at);
    harness.settle();
}

fn menu_item(harness: &Harness<impl cpui::App>, name: &str) -> Option<Element> {
    harness
        .all(Role::MenuItem)
        .into_iter()
        .find(|element| element.name() == Some(name))
}

fn zoom_percent(harness: &Harness<impl cpui::App>) -> Option<u32> {
    labels(harness).into_iter().find_map(|(name, _)| {
        let value = name.strip_suffix('%')?;
        value.parse::<u32>().ok()
    })
}

fn open_image_menu(harness: &mut Harness<aimio_app::Offscreen>, point: (f32, f32)) {
    harness.secondary_click_at(point);
    harness.settle();
}

/// 普通预览图单击不放大；双击打开查看器。
fn double_click_at(harness: &mut Harness<aimio_app::Offscreen>, at: (f32, f32)) {
    harness.click_at(at);
    harness.click_at(at);
    harness.settle();
}

fn wait_clipboard_image(harness: &mut Harness<aimio_app::Offscreen>) -> cpui::ClipboardImage {
    let deadline = Instant::now() + Duration::from_millis(common::WAIT_MS);
    loop {
        let output = harness.advance(Duration::from_millis(5));
        if let Some(image) = output.clipboard_image {
            return image;
        }
        assert!(
            Instant::now() < deadline,
            "image copy timed out; message={:?}",
            harness.app.message()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn hover_button_opens_gallery_viewer_with_header_counter_and_keyboard() {
    let root = temp_root("viewer");
    write_png(&root.join("a.png"), 120, 60, [230, 80, 70, 255]);
    write_png(&root.join("b.png"), 80, 120, [70, 160, 230, 255]);
    let mut harness = open_preview(
        &root,
        "# 图\n\n![alpha](a.png)\n\n正文段落。\n\n![beta](b.png)\n",
        (900, 640),
    );

    // 悬停预览图：出现放大按钮（1px 焦点环 + 按钮），点击打开查看器。
    let alpha_rect = preview_image(&harness, "alpha");
    harness.move_to(center(alpha_rect));
    harness.settle();
    let zoom_btn = button(&harness, common::label("richtext-media-zoom"));
    harness.click_at(center(zoom_btn));
    harness.settle();

    assert_eq!(
        zoom_percent(&harness),
        Some(100),
        "small image opens at 100%"
    );
    assert!(
        has_label(&harness, "a.png · alpha"),
        "header shows file · alt"
    );
    assert!(has_label(&harness, "1/2"), "gallery counter 1/2");
    assert!(
        labels(&harness)
            .iter()
            .any(|(name, _)| name == "a.png · alpha"),
        "header label present"
    );

    // 下一张：后台加载 b.png 后顶部与计数更新，缩放重置 fit。
    click_button(&mut harness, common::label("preview-lightbox-next"));
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(has_label(&harness, "b.png · beta"), "second image header");
    assert!(has_label(&harness, "2/2"), "counter advanced");
    assert_eq!(zoom_percent(&harness), Some(100));

    // 循环到最后一张再下一张回到第一张；键盘 ←/→ 同语义。
    click_button(&mut harness, common::label("preview-lightbox-next"));
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(has_label(&harness, "1/2"), "gallery wraps forward");
    harness.key(Key::Left);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(
        has_label(&harness, "b.png · beta"),
        "Left key previous wraps"
    );
    harness.key(Key::Right);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(has_label(&harness, "a.png · alpha"), "Right key next");

    // 普通图：单击不放大（不动作）；双击才打开查看器。
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(zoom_percent(&harness), None);
    let alpha_rect = preview_image(&harness, "alpha");
    harness.click_at(center(alpha_rect));
    harness.settle();
    assert_eq!(
        zoom_percent(&harness),
        None,
        "single click on a plain image must not open the viewer"
    );
    let alpha_rect = preview_image(&harness, "alpha");
    double_click_at(&mut harness, center(alpha_rect));
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(
        has_label(&harness, "a.png · alpha"),
        "double click opens viewer and second click does not close it"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn viewer_zoom_limits_rotate_and_fit_controls() {
    let root = temp_root("viewer-controls");
    write_png(&root.join("a.png"), 120, 60, [230, 80, 70, 255]);
    let mut harness = open_preview(&root, "![rot](a.png)\n", (900, 640));

    let target = preview_image(&harness, "rot");
    double_click_at(&mut harness, center(target));
    assert_eq!(zoom_percent(&harness), Some(100));

    // 按钮缩放 100 → 125 → 100。
    click_button(&mut harness, common::label("preview-lightbox-zoom-in"));
    assert_eq!(zoom_percent(&harness), Some(125));
    click_button(&mut harness, common::label("preview-lightbox-zoom-out"));
    assert_eq!(zoom_percent(&harness), Some(100));

    // 滚轮夹取 10%~800%。
    let mid = (450.0, 320.0);
    harness.scroll_at(mid, 0.0, 100_000.0);
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(10), "wheel clamps to 10%");
    harness.scroll_at(mid, 0.0, -100_000.0);
    harness.settle();
    assert_eq!(zoom_percent(&harness), Some(800), "wheel clamps to 800%");
    // 800% 铺满窗口时顶部信息胶囊与底部工具条仍压在图片之上（深色玻璃底，不被红图盖住）。
    let (r, g, b) = common::rgb_at(&harness, 900.0, 450.0, 19.0);
    assert!(
        r < 150 && g < 100 && b < 100,
        "header panel stays above zoomed image: ({r},{g},{b})"
    );
    let (r, g, b) = common::rgb_at(&harness, 900.0, 450.0, 640.0 - 24.0 - 22.0);
    assert!(
        r < 150 && g < 100 && b < 100,
        "toolbar stays above zoomed image: ({r},{g},{b})"
    );
    // 适应按钮回到 100%（小图 fit=1）。
    click_button(&mut harness, common::label("preview-lightbox-fit"));
    assert_eq!(zoom_percent(&harness), Some(100));

    // 旋转：点击「旋转与翻转」→ 菜单「向右旋转 90°」，宽高交换 120x60 → 60x120。
    click_button(&mut harness, common::label("preview-lightbox-transform"));
    let rotate_cw = button(&harness, common::label("preview-lightbox-rotate-cw"));
    harness.click_at(center(rotate_cw));
    harness.settle();
    let overlay = images(&harness, "rot");
    assert!(
        overlay
            .iter()
            .any(|r| (r.w - 60.0).abs() < 2.0 && (r.h - 120.0).abs() < 2.0),
        "90° rotation swaps dimensions: {overlay:?}"
    );
    // 键盘 R 再转 90° → 180°，恢复 120x60。
    harness.type_text("r");
    harness.settle();
    let overlay = images(&harness, "rot");
    assert!(
        overlay
            .iter()
            .any(|r| (r.w - 120.0).abs() < 2.0 && (r.h - 60.0).abs() < 2.0),
        "second rotation restores dimensions: {overlay:?}"
    );
    // 打开源文件按钮对本地源可用（无禁用置灰的 a11y 态，仅确认存在）。
    assert!(
        harness
            .all(Role::Button)
            .iter()
            .any(|b| b.name() == Some(common::label("preview-lightbox-open-source"))),
        "open source button present"
    );
    // 点击百分比显示 = 实际大小 100%，Esc 关闭。
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(zoom_percent(&harness), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn image_context_menu_copies_paths_markdown_image_and_saves_as() {
    let root = temp_root("image-menu");
    let png_path = root.join("a.png");
    let original = write_png(&png_path, 40, 30, [40, 120, 220, 255]);
    let mut harness = open_preview(&root, "# 图\n\n![alpha](a.png)\n", (900, 640));
    let alpha_rect = preview_image(&harness, "alpha");

    // 图片右键菜单：条目齐全，非链接图没有「打开链接」。
    open_image_menu(&mut harness, center(alpha_rect));
    for key in [
        "richtext-media-zoom",
        "preview-menu-copy-image",
        "preview-menu-copy-more",
        "preview-image-save-as",
        "workspace-reveal",
        "viewer-open-default-app",
    ] {
        assert!(
            menu_item(&harness, common::label(key)).is_some(),
            "image menu item {key} missing"
        );
    }
    assert!(menu_item(&harness, common::label("richtext-media-link-open")).is_none());

    // 复制更多 ▸ 子菜单：复制 Markdown。
    let parent = menu_item(&harness, common::label("preview-menu-copy-more"))
        .unwrap()
        .rect();
    harness.move_to(center(parent));
    harness.settle();
    let item = menu_item(&harness, common::label("preview-menu-copy-markdown"))
        .expect("submenu item")
        .rect();
    let frame = harness.click_at(center(item));
    harness.settle();
    assert_eq!(frame.clipboard.as_deref(), Some("![alpha](a.png)"));
    assert!(menu_item(&harness, common::label("preview-menu-copy-more")).is_none());

    // 复制相对路径。
    open_image_menu(&mut harness, center(alpha_rect));
    let parent = menu_item(&harness, common::label("preview-menu-copy-more"))
        .unwrap()
        .rect();
    harness.move_to(center(parent));
    harness.settle();
    let item = menu_item(&harness, common::label("preview-menu-copy-relative"))
        .expect("relative item")
        .rect();
    let frame = harness.click_at(center(item));
    harness.settle();
    assert_eq!(frame.clipboard.as_deref(), Some("a.png"));

    // 复制绝对路径。
    open_image_menu(&mut harness, center(alpha_rect));
    let parent = menu_item(&harness, common::label("preview-menu-copy-more"))
        .unwrap()
        .rect();
    harness.move_to(center(parent));
    harness.settle();
    let item = menu_item(&harness, common::label("preview-menu-copy-absolute"))
        .expect("absolute item")
        .rect();
    let frame = harness.click_at(center(item));
    harness.settle();
    let copied = frame.clipboard.expect("absolute path copied");
    assert!(Path::new(&copied).is_absolute() && copied.ends_with("a.png"));

    // 复制图片：后台 PNG 编码 → 系统剪贴板图片（尺寸与 PNG 魔数）。
    open_image_menu(&mut harness, center(alpha_rect));
    let copy_item = menu_item(&harness, common::label("preview-menu-copy-image"))
        .unwrap()
        .rect();
    harness.click_at(center(copy_item));
    let image = wait_clipboard_image(&mut harness);
    assert_eq!(image.size(), (40, 30));
    assert!(image.png().starts_with(b"\x89PNG"));
    harness.settle();

    // 另存为：本地源对话框默认名 a.png，写出原始字节。
    open_image_menu(&mut harness, center(alpha_rect));
    let save_item = menu_item(&harness, common::label("preview-image-save-as"))
        .unwrap()
        .rect();
    harness.click_at(center(save_item));
    harness.settle();
    assert_eq!(harness.app.dialog_request(), Some("save-image"));
    let saved = root.join("saved-a.png");
    harness.app.choose_file_dialog(&saved);
    harness.frame();
    // 审计 45·17：另存写盘在后台线程完成，等结果落地再断言。
    common::wait_until(&mut harness, common::WAIT_MS, "image saved", |_| {
        saved.exists()
    });
    assert_eq!(fs::read(&saved).unwrap(), original);

    // 放大查看：从右键菜单打开查看器。
    open_image_menu(&mut harness, center(alpha_rect));
    let zoom_item = menu_item(&harness, common::label("richtext-media-zoom"))
        .unwrap()
        .rect();
    harness.click_at(center(zoom_item));
    harness.settle();
    assert!(
        has_label(&harness, "a.png · alpha"),
        "zoom via context menu"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn blank_and_selection_menus_select_all_copy_and_ctrl_a_covers_document() {
    let root = temp_root("text-menu");
    write_png(&root.join("a.png"), 40, 30, [40, 120, 220, 255]);
    let mut harness = open_preview(
        &root,
        "# 标题\n\n第一段文字。\n\n![alpha](a.png)\n\n第二段文字。\n",
        (900, 640),
    );
    let para = labels(&harness)
        .into_iter()
        .find(|(name, _)| name.contains("第一段文字"))
        .expect("paragraph label")
        .1;

    // 无选区右键段落 = 空白菜单：只有「全选」。
    open_image_menu(&mut harness, center(para));
    assert!(menu_item(&harness, common::label("preview-menu-select-all")).is_some());
    assert!(menu_item(&harness, common::label("menu-copy")).is_none());
    let select_item = menu_item(&harness, common::label("preview-menu-select-all"))
        .unwrap()
        .rect();
    harness.click_at(center(select_item));
    harness.settle();
    assert!(menu_item(&harness, common::label("preview-menu-select-all")).is_none());

    // 全文选区后右键段落 = 选区菜单：复制 / 复制为纯文本 / 全选。
    open_image_menu(&mut harness, center(para));
    assert!(menu_item(&harness, common::label("menu-copy")).is_some());
    assert!(menu_item(&harness, common::label("preview-menu-copy-plain")).is_some());
    assert!(menu_item(&harness, common::label("preview-menu-select-all")).is_some());
    let copy_item = menu_item(&harness, common::label("menu-copy"))
        .unwrap()
        .rect();
    let frame = harness.click_at(center(copy_item));
    harness.settle();
    let copied = frame.clipboard.expect("copy from selection menu");
    assert!(
        copied.contains("第一段文字") && copied.contains("第二段文字") && copied.contains("标题"),
        "full document selection copied: {copied:?}"
    );

    // 复制为纯文本与复制同一源。
    open_image_menu(&mut harness, center(para));
    let plain_item = menu_item(&harness, common::label("preview-menu-copy-plain"))
        .unwrap()
        .rect();
    let frame = harness.click_at(center(plain_item));
    harness.settle();
    assert_eq!(frame.clipboard.as_deref(), Some(copied.as_str()));

    // Ctrl+C 复制当前全文选区；清零选区后 Ctrl+A 仍是全文全选（替换旧单叶口径）。
    harness.click_at(center(para));
    harness.settle();
    let frame = harness.key(Key::Copy);
    harness.settle();
    assert!(
        frame.clipboard.is_none(),
        "clicking inside text collapses selection to empty"
    );
    harness.key(Key::SelectAll);
    harness.settle();
    let frame = harness.key(Key::Copy);
    harness.settle();
    let copied_ctrl_a = frame.clipboard.expect("Ctrl+A + Ctrl+C copies");
    assert!(
        copied_ctrl_a.contains("第一段文字") && copied_ctrl_a.contains("第二段文字"),
        "Ctrl+A selects whole laid document: {copied_ctrl_a:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn link_image_click_opens_link_and_menu_offers_zoom_and_open_link() {
    let root = temp_root("link-image");
    // 大图：中心不落在悬停放大按钮上（小图按钮会压住中心，Q-245 沿用编辑页按钮摆放）。
    write_png(&root.join("a.png"), 320, 240, [220, 120, 40, 255]);
    let mut markdown = String::from("[![glyph](a.png)](#target)\n\n");
    for index in 0..40 {
        markdown.push_str(&format!("填充段落 {index}。\n\n"));
    }
    markdown.push_str("## target\n\n目标段落。\n");
    let mut harness = open_preview(&root, &markdown, (900, 640));

    let glyph = preview_image(&harness, "glyph");
    // 右键菜单含「打开链接」与「放大查看」；右键「放大查看」打开查看器。
    open_image_menu(&mut harness, center(glyph));
    assert!(
        menu_item(&harness, common::label("richtext-media-link-open")).is_some(),
        "link image menu exposes open link"
    );
    let zoom_item = menu_item(&harness, common::label("richtext-media-zoom"))
        .expect("zoom item")
        .rect();
    harness.click_at(center(zoom_item));
    harness.settle();
    assert!(has_label(&harness, "a.png · glyph"), "zoom via image menu");
    harness.key(Key::Escape);
    harness.settle();

    // 左键点击链接图：打开链接（跳转），不打开图片查看器。
    let glyph = preview_image(&harness, "glyph");
    harness.click_at(center(glyph));
    harness.settle();
    assert_eq!(
        zoom_percent(&harness),
        None,
        "link image click must not open the image viewer"
    );
    common::wait_until(&mut harness, 2000, "link jump scrolls", |h| {
        h.app.reading_scroll_offset() > 10.0
    });
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mermaid_viewer_paints_white_backdrop_and_disables_rotation() {
    let root = temp_root("mermaid-viewer");
    let markdown = "```mermaid\ngraph LR\n    A[开始] --> B[结束]\n```\n";
    let mut harness = open_preview(&root, markdown, (900, 640));
    let preview_rects = mermaid_rects(&harness);
    let preview_canvas = *preview_rects.first().expect("preview mermaid canvas");
    harness.move_to(center(preview_canvas));
    harness.settle();
    let zoom = harness
        .all(Role::Button)
        .into_iter()
        .find(|b| b.name() == Some(common::label("preview-code-zoom")))
        .expect("mermaid card zoom button")
        .rect();
    harness.click_at(center(zoom));
    harness.settle();

    assert!(
        has_label(&harness, "1/1"),
        "diagram viewer has no gallery navigation"
    );
    assert!(
        labels(&harness)
            .iter()
            .any(|(name, _)| name.starts_with("Mermaid · ")),
        "diagram header reads Mermaid · label: {:?}",
        labels(&harness)
    );
    let overlay = mermaid_rects(&harness)
        .into_iter()
        .find(|rect| *rect != preview_canvas)
        .expect("viewer diagram canvas");
    // 白底圆角矩形（8px 圆角：内缩 4px 的角落在圆内）+ 12px 视觉留白。
    let (r, g, b) = common::rgb_at(&harness, 900.0, overlay.x + 4.0, overlay.y + 4.0);
    assert!(
        r > 245 && g > 245 && b > 245,
        "diagram viewer paints white backdrop: ({r},{g},{b}) rect={overlay:?}"
    );

    // 图表不提供旋转/翻转：按钮点击不弹出旋转菜单。
    let transform = button(&harness, common::label("preview-lightbox-transform"));
    harness.click_at(center(transform));
    harness.settle();
    assert!(
        !harness
            .all(Role::Button)
            .into_iter()
            .any(|b| b.name() == Some(common::label("preview-lightbox-rotate-cw"))),
        "diagram viewer disables rotation"
    );
    let _ = fs::remove_dir_all(&root);
}

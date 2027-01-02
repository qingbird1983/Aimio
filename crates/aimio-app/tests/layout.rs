//! 布局锁定:侧栏行网格(W5)+ 宫格卡片几何(W6)。
//!
//! 用 cpui-test Harness 的 rect 断言,不靠截图目测——偏离 1px 测试就红。

use std::fs;
use std::path::PathBuf;

use cpui_test::{Harness, Role, Setup};

mod common;

/// 窗口控制按钮（最小化/最大化/还原/关闭）也是 Role::Button；统计应用顶栏按钮时排除。
fn is_window_control(name: Option<&str>) -> bool {
    name.is_some_and(|name| {
        [
            aimio_i18n::tr("window-minimize"),
            aimio_i18n::tr("window-maximize"),
            aimio_i18n::tr("window-restore"),
            aimio_i18n::tr("window-close"),
        ]
        .contains(&name)
    })
}

/// 临时工作区:workspace/a.md、c.md、d.md、sub/b.md。
///
/// 每个测试用独立目录(并发跑时同进程共享 pid,不能只靠 pid 区分)。
fn workspace(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("aimio-layout-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("a.md"), "# A\n").unwrap();
    fs::write(root.join("c.md"), "# C\n").unwrap();
    fs::write(root.join("d.md"), "# D\n").unwrap();
    fs::write(root.join("sub/b.md"), "# B\n").unwrap();
    root
}

#[test]
fn gallery_cards_keep_ratio_columns_and_gap() {
    let root = workspace("gallery");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 宽屏 4 列(gallery-cards §1):有文件夹层列距 24;文件夹卡行高 ×1/0.94,
    // 文档卡行内底对齐;卡片宽高比 1.2。
    let a = harness.get(Role::Button, "a").rect();
    let c = harness.get(Role::Button, "c").rect();
    let d = harness.get(Role::Button, "d").rect();
    let sub = harness.get(Role::Button, "sub").rect();

    assert_eq!(a.y, c.y, "documents in a row share y");
    assert_eq!(c.y, d.y, "documents in a row share y");
    assert!(
        ((sub.y + sub.h) - (a.y + a.h)).abs() <= 1.0,
        "the row aligns card bottoms: folder {} vs paper {}",
        sub.y + sub.h,
        a.y + a.h
    );
    assert!((a.w - d.w).abs() <= 1.0, "uniform card width");
    assert!(
        (sub.h / a.h - 1.0 / 0.94).abs() < 0.01,
        "folder row is 1/0.94 taller, got {}",
        sub.h / a.h
    );
    assert!(
        (a.h / a.w - 1.2).abs() < 0.02,
        "card ratio 1.2, got {}",
        a.h / a.w
    );
    assert!(
        ((c.x - a.x) - (a.w + 24.0)).abs() <= 1.0,
        "column gap 24 with folders, got {}",
        c.x - a.x - a.w
    );
    assert!(
        ((a.x - sub.x) - (a.w + 24.0)).abs() <= 1.0,
        "dir and file share the row grid"
    );
    assert!(d.x + d.w <= 1440.0, "last column stays inside the window");

    // 点目录卡进入下一层,宫格换成该目录的内容:纯文档层列距 16,
    // 1440 窗 / 280 侧栏下 body = 1112,4 列卡宽 = (1112 − 16×3) / 4 = 266。
    harness.click_at((sub.x + sub.w / 2., sub.y + sub.h / 2.));
    harness.settle();
    let b = harness.get(Role::Button, "b").rect();
    assert!(
        (b.w - 266.0).abs() <= 1.0,
        "pure-document gap 16, got {}",
        b.w
    );
    assert!((b.h / b.w - 1.2).abs() < 0.02, "paper ratio keeps 1.2");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn document_card_enters_with_a_transition_and_renders_the_page() {
    let root = workspace("doc-enter");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let a = harness.get(Role::Button, "a").rect();
    harness.click_at((a.x + a.w / 2., a.y + a.h / 2.));
    // 转场 running 时主区仍渲染真实阅读页(render_active 只跳过宫格双位图)。
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while !harness
        .all(Role::Label)
        .iter()
        .any(|element| element.name() == Some("A"))
    {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    assert!(
        harness.find(Role::Button, "a").is_none(),
        "the gallery card is gone after entering the document"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn card_menu_stays_open_when_pointer_leaves_the_card() {
    let root = workspace("card-menu");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 悬停文件夹卡后,用右键打开卡片菜单(与 ⋯ 共用 target:卡本体)。
    harness.hover(Role::Button, "sub");
    for _ in 0..40 {
        harness.frame();
    }
    let sub = harness.get(Role::Button, "sub").rect();
    harness.secondary_click_at((sub.x + sub.w / 2., sub.y + sub.h / 2.));
    harness.settle();
    let item = "复制路径";
    harness.get(Role::MenuItem, item);

    // 指针离开卡片、移到菜单项上:菜单挂在卡本体,不能被按钮回落带走。
    harness.hover(Role::MenuItem, item);
    for _ in 0..10 {
        harness.frame();
    }
    assert!(
        harness.find(Role::MenuItem, item).is_some(),
        "the card menu must stay open while the pointer is on it"
    );

    let _ = fs::remove_dir_all(&root);
}

/// 卡片「⋯」按钮点击中心必须能打开菜单（内层图标画布不能吃掉命中）。
#[test]
fn card_more_button_opens_menu_from_its_center() {
    let root = workspace("card-more-center");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    harness.hover(Role::Button, "a");
    for _ in 0..40 {
        harness.frame();
    }
    let card = harness.get(Role::Button, "a").rect();
    // 文档卡「⋯」在右上：圆心 = 卡右缘 - 16、卡顶 + (6 - 4) + 10。
    harness.click_at((card.x + card.w - 16., card.y + 12.));
    harness.settle();
    harness.get(Role::MenuItem, "复制路径");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn add_service_picker_lists_presets_and_opens_editor() {
    let root = workspace("settings");
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("settings/model", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 模型页标题行的「添加服务」打开预设网格。
    harness.click(Role::Button, "添加服务");
    harness.settle();
    // 预设卡里的名称(服务卡没有「智谱 GLM」,避免与服务列表重名)。
    let preset = harness.get(Role::Label, "智谱 GLM");
    assert!(preset.rect().w > 0.0);
    // 「自定义端点」出现两次(卡名 + 副行),用 all 判存在。
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("自定义端点"))
    );

    // 选中预设 → 进入编辑对话框(有「保存」)。
    harness.click(Role::Label, "智谱 GLM");
    harness.settle();
    harness.get(Role::Button, "保存");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn provider_editor_blocks_save_without_key_and_closes_on_cancel() {
    let root = workspace("settings-editor");
    let mut harness = Harness::with(
        Setup::new().size(1200, 900),
        aimio_app::offscreen("settings/model", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.click(Role::Button, "添加服务");
    harness.settle();
    harness.click(Role::Label, "智谱 GLM");
    harness.settle();

    // 无 key 保存被拦:对话框保持打开,高级设置展开(出现「接口地址」)。
    harness.click(Role::Button, "保存");
    harness.settle();
    harness.get(Role::Button, "保存");
    harness.get(Role::Label, "接口地址");

    // 取消:对话框关闭。
    harness.click(Role::Button, "取消");
    harness.settle();
    assert!(harness.find(Role::Button, "保存").is_none());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sidebar_row_menu_lists_all_actions() {
    let root = workspace("rail-menu");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 文件树在工作区详情侧栏：点工作区名进入详情页后目录行才可见。
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 右键目录行:整组菜单一次展开。
    harness.secondary_click(Role::TreeItem, "sub");
    harness.settle();
    for label in ["新建文档", "新建文件夹", "重命名", "复制路径", "删除"] {
        harness.get(Role::MenuItem, label);
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn file_prompts_close_on_cancel_and_scrim() {
    let root = workspace("file-prompts");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 文件树在工作区详情侧栏：点工作区名进入详情页后目录行才可见。
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 菜单里不再有「在宫格中打开」:宫格从侧栏树与面包屑进入。
    harness.secondary_click(Role::TreeItem, "sub");
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, "在宫格中打开").is_none(),
        "the gallery entry is gone from every menu"
    );

    // 重命名:取消关闭对话框。
    harness.click(Role::MenuItem, "重命名");
    harness.settle();
    harness.get(Role::Button, "重命名");
    harness.click(Role::Button, "取消");
    harness.settle();
    assert!(
        harness.find(Role::Button, "重命名").is_none(),
        "cancel must close the rename prompt"
    );

    // 移动到:点目录行真的移动文件(菜单项在 dialog 里不响应,这里是普通按钮)。
    harness.secondary_click(Role::TreeItem, "a.md");
    harness.settle();
    harness.click(Role::MenuItem, "移动到…");
    harness.settle();
    let target = root.join("sub");
    harness.click(Role::Button, &target.display().to_string());
    harness.settle();
    assert!(
        root.join("sub").join("a.md").is_file(),
        "choosing a folder in the move prompt must move the file"
    );

    // 删除:点遮罩关闭,目录未被动。
    harness.secondary_click(Role::TreeItem, "sub");
    harness.settle();
    harness.click(Role::MenuItem, "删除");
    harness.settle();
    harness.get(Role::Button, "移入回收站");
    harness.click_at((10., 400.));
    harness.settle();
    assert!(
        harness.find(Role::Button, "移入回收站").is_none(),
        "a click on the scrim must close the delete prompt"
    );
    harness.get(Role::TreeItem, "sub");

    let _ = fs::remove_dir_all(&root);
}

/// 资料库列表展开只列工作区名（无文件树子项）；点工作区名进入该工作区详情页
/// （左栏切该工作区文件树 + 右栏该工作区宫格），与根视图点工作区卡片同一逻辑。
#[test]
fn clicking_a_workspace_name_opens_its_detail_page() {
    let a = workspace("detail-a");
    let b = workspace("detail-b");
    fs::write(a.join("only-a.md"), "# A\n").unwrap();
    fs::write(b.join("only-b.md"), "# B\n").unwrap();
    let list = format!("{};{}", a.display(), b.display());
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "gallery",
            Some(a.clone()),
            Some(PathBuf::from(&list)),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let bname = b.file_name().unwrap().to_string_lossy().into_owned();
    // 资料库列表展开：只显示工作区名，不显示任何文件树子项。
    harness.get(Role::TreeItem, &bname);
    assert!(
        harness.find(Role::TreeItem, "only-a.md").is_none(),
        "library list must not show workspace file tree rows"
    );
    assert!(
        harness.find(Role::TreeItem, "only-b.md").is_none(),
        "library list must not show workspace file tree rows"
    );

    // 点第二个工作区名：进入其详情页（左栏该工作区文件树、主页/资料库隐藏）。
    harness.click(Role::TreeItem, &bname);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.get(Role::Button, "回到主页");
    assert!(harness.find(Role::TreeItem, "资料库").is_none());
    harness.get(Role::TreeItem, &bname);
    harness.get(Role::TreeItem, "only-b.md");
    assert!(
        harness.find(Role::TreeItem, "only-a.md").is_none(),
        "detail sidebar shows only the current workspace tree"
    );
    // 右栏进该工作区宫格（与点根视图工作区卡片同一跳转）。
    harness.get(Role::Button, "only-b");

    let _ = fs::remove_dir_all(&a);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn dragging_the_sidebar_edge_resizes_the_rail() {
    let root = workspace("rail-drag");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 顶栏面包屑的工作区名随侧栏占位右移(侧栏里同名行 y 更大)。
    let name = root.file_name().unwrap().to_string_lossy().into_owned();
    let crumb_x = |rows: Vec<cpui_test::Element>| {
        rows.into_iter()
            .filter(|element| element.name() == Some(name.as_str()))
            .min_by(|a, b| a.rect().y.total_cmp(&b.rect().y))
            .filter(|element| element.rect().y < 44.)
            .expect("title bar workspace name")
            .rect()
            .x
    };
    let before = crumb_x(harness.all(Role::Label));
    // 抓取区压侧栏右缘 1px、外探 8px:在 281 按下,右拖 100px。
    harness.drag_at((281., 400.), (381., 400.));
    harness.settle();
    let after = crumb_x(harness.all(Role::Label));
    assert!(
        after - before >= 90.,
        "rail drag should widen the sidebar: {before} -> {after}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_sidebar_grab_indicator_follows_hover_and_drag() {
    let root = workspace("rail-lit");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 线色:accent 蓝(#2563eb)与中性边界(#e4e4e7)的区分。
    let lit = |rgb: (u8, u8, u8)| {
        let (r, _, b) = rgb;
        r < 120 && b > 150
    };

    // 悬停边界(线在 279):亮。
    harness.move_to((279., 400.));
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 1300., 279., 400.);
    assert!(lit(rgb), "hover should light the line: {rgb:?}");

    // 按住拖动,指针已离开线(线跟到 379):仍亮。
    harness.press_at((279., 400.));
    harness.move_to((379., 400.));
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 1300., 379., 400.);
    assert!(lit(rgb), "dragging should keep the line lit: {rgb:?}");

    // 释放后指针仍停在线上:亮。
    harness.release_at((379., 400.));
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 1300., 379., 400.);
    assert!(lit(rgb), "released over the line stays lit: {rgb:?}");

    // 移走:退出高亮。
    harness.move_to((600., 400.));
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 1300., 379., 400.);
    assert!(!lit(rgb), "moving away should dim the line: {rgb:?}");

    let _ = fs::remove_dir_all(&root);
}

/// 逻辑坐标 `(x, y)` 处的 RGB:窗口按 `width` 逻辑像素宽,快照是物理像素。
fn pixel_at(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> (u8, u8, u8) {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    let pixel = snapshot.pixels[at] & 0x00ff_ffff;
    ((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
}

#[test]
fn the_settings_row_in_the_rail_lights_up() {
    let root = workspace("rail-settings-lit");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::Link, "设置").rect();
    // 链接盒是整行高亮；取左侧 8px 内边距内、图标外的点作底色。
    let at = (row.x + 4., row.y + row.h / 2.);
    let before = pixel_at(harness.snapshot(), 1300., at.0, at.1);
    harness.move_to(at);
    harness.settle();
    let after = pixel_at(harness.snapshot(), 1300., at.0, at.1);
    assert!(
        after.0 < before.0.saturating_sub(3),
        "settings row should darken on hover: {before:?} -> {after:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn outline_trigger_keeps_its_place_between_docked_and_floating() {
    let root = workspace("outline-static");
    let file = root.join("doc.md");
    fs::write(&file, "# One\n\nBody.\n").unwrap();
    // 面板关闭时,文档区顶部唯一的图标按钮就是目录触发按钮。
    let trigger_at = |width: u32| {
        let mut harness = Harness::with(
            Setup::new().size(width, 820),
            aimio_app::offscreen("preview", Some(file.clone()), Some(root.clone()), false),
        );
        common::wait_idle(&mut harness, common::WAIT_MS);
        harness
            .all(Role::Button)
            .into_iter()
            .map(|element| element.rect())
            .find(|rect| rect.y >= 50. && rect.y < 110.)
            .expect("outline trigger")
    };

    // 1600 宽:页边放得下(平铺);1100 宽:放不下(悬浮)。
    let docked = trigger_at(1600);
    let floating = trigger_at(1100);
    assert_eq!(
        (docked.x, docked.y),
        (floating.x, floating.y),
        "docked {docked:?} vs floating {floating:?}"
    );

    // 打开后头部第一个按钮(收起)必须接在触发按钮的位置上,点同一个点就能关。
    let mut harness = Harness::with(
        Setup::new().size(1600, 820),
        aimio_app::offscreen("preview", Some(file.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.click_at((docked.x + docked.w / 2., docked.y + docked.h / 2.));
    harness.settle();
    let close = harness
        .all(Role::Button)
        .into_iter()
        .map(|element| element.rect())
        .filter(|rect| rect.y >= 50. && rect.y < 110. && rect.x >= docked.x - 1.)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .expect("outline close button");
    assert_eq!(
        (close.x, close.y),
        (docked.x, docked.y),
        "close {close:?} should sit where the trigger was {docked:?}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn full_width_keeps_the_body_inside_the_document_area() {
    let root = workspace("full-width");
    let file = root.join("wide.md");
    fs::write(&file, "# Wide\n\nBody text here.\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("preview+full", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, 5000);
    let body = harness.get(Role::Label, "Body text here.").rect();
    // 侧栏 280 + 左右 24 留白 + 正文页边 20:文字左缘约 324,不能跑出主区。
    assert!(body.x >= 300., "full width body starts at {}", body.x);
    assert!(
        body.x + body.w <= 1200. - 24.,
        "full width body ends at {}",
        body.x + body.w
    );
    // 顶栏最右的工具按钮(更多)必须留在窗口控制区(132)左边。
    let more = harness
        .all(Role::Button)
        .into_iter()
        .filter(|element| element.rect().y < 44. && !is_window_control(element.name()))
        .map(|element| element.rect())
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("title bar button");
    assert!(
        more.x + more.w <= 1200. - 132.,
        "title bar buttons pushed into the window controls: {more:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sidebar_folder_click_expands_and_opens_gallery() {
    let root = workspace("rail-gallery");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 文件树在工作区详情侧栏：点工作区名进入详情页后目录行才可见。
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 单击目录行:选中并进宫格,宫格出现 b 卡片,树展开该目录。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    harness.get(Role::Button, "b");
    harness.get(Role::TreeItem, "b.md");

    // 再单击同一行:收起该目录(不用双击)。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    harness.get(Role::Button, "b");
    assert!(
        harness.find(Role::TreeItem, "b.md").is_none(),
        "second click folds the folder"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn outline_panel_opens_and_lists_headings() {
    let root = workspace("outline");
    let file = root.join("doc.md");
    std::fs::write(
        &file,
        "# 一\n\n正文。\n\n## 二\n\n正文。\n\n## 三\n\n正文。\n",
    )
    .expect("doc");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 预览页左上角的开目录按钮(图标无名,按位置点)。
    harness.click_at((310., 81.));
    harness.settle();
    // 面板条目与正文标题同名:每个标题在快照里出现两次(正文 + 目录)。
    let labels: Vec<String> = harness
        .all(Role::Label)
        .iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect();
    for heading in ["一", "二", "三"] {
        let count = labels.iter().filter(|label| *label == heading).count();
        assert!(
            count >= 2,
            "{heading} should appear in the body and the panel"
        );
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn shortcut_page_records_a_new_stroke() {
    let root = workspace("shortcuts");
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        aimio_app::offscreen("settings/shortcuts", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 点键位按钮进入录制,下一键写入配置并回到普通态。
    harness.click(Role::Button, "Ctrl+N");
    harness.settle();
    harness.key(cpui::Key::F5);
    harness.settle();
    harness.get(Role::Button, "F5");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn editor_context_menu_offers_selection_commands() {
    let root = workspace("editor-menu");
    let file = root.join("doc.md");
    std::fs::write(&file, "# Title\n\nBody text.\n").expect("doc");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("document", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 分栏下编辑器的右击菜单:加粗 / 行内代码 / 链接(源码 editor context_menu)。
    harness.secondary_click_at((500., 300.));
    harness.settle();
    harness.get(Role::MenuItem, "加粗");
    harness.get(Role::MenuItem, "行内代码");
    harness.get(Role::MenuItem, "插入链接");
    harness.get(Role::MenuItem, "翻译选区");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn more_menu_has_document_width_views_and_document_actions() {
    let root = workspace("more-menu");
    let file = root.join("doc.md");
    std::fs::write(&file, "# Title\n\nBody.\n").expect("doc");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("document", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 顶栏「更多」是图标按钮(没有可见文字),按位置点开。
    harness.click_at((1139., 22.));
    harness.settle();
    for label in ["打开文件…", "保存", "另存为…", "导出译文", "导出到…"] {
        harness.get(Role::MenuItem, label);
    }
    // 文档页宽:标题 + 四档分段直接嵌在一级菜单里,不再是二级面板。
    harness.get(Role::Label, "文档页宽");
    for label in ["窄", "标准", "较宽", "全宽"] {
        harness.get(Role::RadioButton, label);
    }
    // 菜单项右侧的快捷键由 shortcuts::bound 单测覆盖(accesskit 不单独暴露键位文本)。
    // 译文 / 对照是普通菜单项:当前视图用前置 ✓ 图标,不再用行尾勾选(会把快捷键右缘顶偏)。
    harness.get(Role::MenuItem, "译文");
    harness.get(Role::MenuItem, "对照");

    // 右侧按钮的菜单右对齐:面板右缘跟着按钮走,不贴窗口右边(加宽面板才不会被裁)。
    let menus = harness.all(Role::Menu);
    assert_eq!(menus.len(), 1, "one menu panel");
    let panel = menus[0].rect();
    assert!(
        panel.x + panel.w < 1200.,
        "the menu should end at the more button, not the window edge: {}",
        panel.x + panel.w
    );

    // 四档分段占满一行、左右边距相等(左缘贴菜单项图标,右缘留同样的边距)。
    // 顶栏的布局分段也是 RadioGroup,取菜单里的那个(顶栏在 y<48)。
    let group = harness
        .all(Role::RadioGroup)
        .into_iter()
        .map(|element| element.rect())
        .find(|rect| rect.y > 44.)
        .expect("the width group inside the menu");
    let (left, right) = (group.x - panel.x, (panel.x + panel.w) - (group.x + group.w));
    assert!(
        (left - right).abs() < 1.5,
        "the width segments keep equal margins: {left} vs {right}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn empty_document_page_keeps_only_the_window_controls() {
    // 尚未打开文档:布局 / 翻译 / 更多都无对象,顶栏右侧只留窗控。
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("document", None, None, false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 「更多」原来的位置:按钮不在,点下去也不会弹菜单。
    harness.click_at((1139., 22.));
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, "页面设置").is_none(),
        "empty document page should not open the more menu"
    );
    // 最小化仍是一道深色横线(窗控中心 x=1190;44 高顶栏中心 y=22,±1 容抗锯齿)。
    let ink = |y: f32| {
        let (r, g, b) = pixel_at(harness.snapshot(), 1300., 1190., y);
        r < 170 && g < 170 && b < 170
    };
    assert!(
        ink(21.) || ink(22.) || ink(23.),
        "window controls should stay on the empty page"
    );
}

/// 预览窗口化:首屏之下的块在滚动后声明,滚动上方的块让出空间。
///
/// 同时是性能改动的正确性锁:10 万字整篇声明约 24ms/帧,窗口化只声明可见块;
/// 若「跳到后段」失效(仍是空的或没渲染),这个测试会红。
/// 翻译完成后译文要回填到阅读区(译文视图)。
///
/// 回归:提交译文只写缓存、没有重建行,阅读区一直停在「未译」;这里用 mock provider
/// (【译文】前缀)走完整链路。
#[test]
fn translation_refills_translated_text() {
    let root = workspace("translate");
    let doc = root.join("t.md");
    fs::write(&doc, "# 标题\n\n第一段正文。\n\n第二段正文。\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("document+translate-run", Some(doc), None, false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Label, "第一段正文。").is_none()
        && harness.find(Role::Label, "译文：第一段正文。").is_none()
    {
        assert!(std::time::Instant::now() < deadline, "文档未在 5 秒内落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 文档就绪后 offscreen 自己触发全文翻译(mock provider 每段 120ms;并发跑测试时放宽)。
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while std::time::Instant::now() < deadline {
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let first = harness.find(Role::Label, "【译文】第一段正文。").is_some();
        let second = harness.find(Role::Label, "【译文】第二段正文。").is_some();
        if first && second {
            break;
        }
    }
    harness.get(Role::Label, "【译文】第一段正文。");
    harness.get(Role::Label, "【译文】第二段正文。");
    // 行要真的落在窗口里,不是高度为 0 的「白板」。
    let rect = harness.get(Role::Label, "【译文】第一段正文。").rect();
    assert!(rect.h > 0., "译文行高度为 0(白板)");

    let _ = fs::remove_dir_all(&root);
}

/// 译文视图滚动跟随:滚到后段后,窗口化翻译自动续上(原版「滚动到哪译到哪」)。
#[test]
fn scrolling_the_translation_view_continues_translation() {
    let root = workspace("scroll-translate");
    let mut text = String::new();
    for index in 0..30 {
        text.push_str(&format!("第 {index} 段。\n\n"));
    }
    let doc = root.join("many.md");
    fs::write(&doc, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("document+translate-run", Some(doc), None, false),
    );
    // 等首屏译完(第一段出现译文)。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while harness.find(Role::Label, "【译文】第 0 段。").is_none() {
        assert!(std::time::Instant::now() < deadline, "首屏未在 10 秒内译完");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // 滚到译文列表底部:窗口外的段落此前一个都没译。
    harness.scroll_at((750., 400.), 0., 4000.);
    harness.settle();
    // 400ms 滚动节拍 + mock 每段 120ms:后段应自动续译。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while harness.find(Role::Label, "【译文】第 29 段。").is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "滚动后未自动续译到末尾"
        );
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn preview_declares_blocks_around_the_scroll_offset() {
    let root = workspace("window");
    let mut text = String::from("# 开头\n\n");
    for index in 0..120 {
        text.push_str(&format!("段落编号 {index} 的正文。\n\n"));
    }
    let path = root.join("long.md");
    fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(path), None, false),
    );
    // 解析在后台线程:等首屏文本出现(最多 2 秒,settle 不等真实时间)。
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Label, "段落编号 0 的正文。").is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未在 2 秒内落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 首屏之外的段落在初始帧里不该被声明。
    assert!(harness.find(Role::Label, "段落编号 119 的正文。").is_none());

    // 用户滚到底:内容高随实测块增长,视口可能还没到末尾,继续滚。
    for _ in 0..4 {
        harness.scroll_at((800., 400.), 0., 20_000.);
        harness.settle();
        if harness.find(Role::Label, "段落编号 119 的正文。").is_some() {
            break;
        }
    }
    harness.get(Role::Label, "段落编号 119 的正文。");

    let _ = fs::remove_dir_all(&root);
}

/// 正文两侧留白也属于滚动容器:指针放在页边空白处,滚轮必须能滚动正文。
#[test]
fn blank_margin_wheel_scrolls_the_preview() {
    let root = workspace("blank-margin");
    let mut text = String::new();
    for index in 0..60 {
        text.push_str(&format!("页边滚动 {index}。\n\n"));
    }
    let path = root.join("blank.md");
    fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(path), None, false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Label, "页边滚动 0。").is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未在 5 秒内落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 侧栏 280 + 正文页边 24: x=290 落在正文左侧空白,不在正文列里。
    for _ in 0..4 {
        harness.scroll_at((290., 400.), 0., 20_000.);
        harness.settle();
        if harness.find(Role::Label, "页边滚动 59。").is_some() {
            break;
        }
    }
    harness.get(Role::Label, "页边滚动 59。");

    let _ = fs::remove_dir_all(&root);
}

/// 分栏滚动同步:滚编辑器,右栏预览跟到相应进度。
#[test]
fn split_scroll_sync_follows_the_editor() {
    let root = workspace("scroll-sync");
    let mut text = String::new();
    for index in 0..200 {
        text.push_str(&format!("同步段落 {index}。\n\n"));
    }
    let path = root.join("sync.md");
    fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1400, 900),
        aimio_app::offscreen("document", Some(path), None, false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Label, "同步段落 0。").is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未在 5 秒内落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 编辑器在左栏;向下滚一大段,右栏应跟随到后段。
    harness.scroll_at((500., 400.), 0., 6000.);
    for _ in 0..20 {
        harness.frame();
    }
    let later = (0..200).find(|index| {
        harness
            .find(Role::Label, &format!("同步段落 {index}。"))
            .is_some()
            && *index > 60
    });
    assert!(
        later.is_some(),
        "right pane should follow the editor to a later paragraph"
    );

    let _ = fs::remove_dir_all(&root);
}

/// 译文视图接入整篇排版:5 列表格按正文列宽铺满,单元格不被裁切。
#[test]
fn translation_table_uses_the_reading_column() {
    let root = workspace("translate-table");
    let path = root.join("table.md");
    fs::write(
        &path,
        "# 表格\n\n| 甲 | 乙 | 丙 | 丁 | 戊 |\n|---|---|---|---|---|\n| 1 | 2 | 3 | 4 | 5 |\n",
    )
    .unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("document+translation", Some(path), None, false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    // 译文视图首帧可能先出部分内容（0.5 帧节奏变化后容易撞上中间帧）；
    // 等到五列表头全部落位且都有正宽再断言几何。
    while !["甲", "乙", "丙", "丁", "戊"].into_iter().all(|header| {
        harness
            .find(Role::Label, header)
            .is_some_and(|element| element.rect().w > 0.)
    }) {
        assert!(
            std::time::Instant::now() < deadline,
            "译文表格未在 5 秒内落地"
        );
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    for header in ["甲", "乙", "丙", "丁", "戊"] {
        let rect = harness.get(Role::Label, header).rect();
        assert!(rect.w > 0., "{header} 单元格宽度为 0");
        assert!(
            rect.x >= 280. && rect.x + rect.w <= 1000.,
            "{header} 单元格超出阅读列: {rect:?}"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

/// 目录条目统一左对齐、左右留白(Q-195):层级不同也同左缘,文字距面板左 18+8。
#[test]
fn outline_items_are_left_aligned_with_side_padding() {
    let root = workspace("outline-align");
    let file = root.join("levels.md");
    fs::write(
        &file,
        "# 一级\n\n正文一。\n\n## 二级\n\n正文二。\n\n### 三级\n\n正文三。\n\n#### 四级\n\n正文四。\n",
    )
    .unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while !harness
        .all(Role::Label)
        .iter()
        .any(|element| element.name() == Some("一级"))
    {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    harness.click_at((310., 81.));
    harness.settle();
    // 面板左缘 = 侧栏 280 + inset 4 = 284;内容留白 18 + 行内 8 → 文字左缘 310。
    let mut lefts = Vec::new();
    for name in ["一级", "二级", "三级", "四级"] {
        let entry = harness
            .all(Role::Label)
            .into_iter()
            .find(|element| element.name() == Some(name) && element.rect().x < 360.)
            .unwrap_or_else(|| panic!("panel entry {name}"));
        let rect = entry.rect();
        assert!(
            (rect.x - 310.).abs() < 1.5,
            "{name} should align at x=310, got {rect:?}"
        );
        assert!(
            rect.x + rect.w <= 524. - 18.,
            "{name} crosses right padding: {rect:?}"
        );
        lefts.push(rect.x);
    }
    assert!(
        lefts.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "outline levels must share one left edge: {lefts:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// 长目录:正文滚到后段时,当前目录项被滚进面板视口。
#[test]
fn long_outline_reveals_the_active_item() {
    let root = workspace("outline-reveal");
    let mut markdown = String::new();
    for index in 0..60 {
        markdown.push_str(&format!(
            "# 标题 {index}\n\n这是用于撑开页面的正文段落。\n\n"
        ));
    }
    let path = root.join("long-outline.md");
    fs::write(&path, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1400, 800),
        aimio_app::offscreen("preview", Some(path), Some(root.clone()), false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while !harness
        .all(Role::Label)
        .iter()
        .any(|element| element.name() == Some("标题 0"))
    {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    harness.click_at((307., 74.));
    harness.settle();
    for _ in 0..4 {
        harness.scroll_at((700., 400.), 0., 20_000.);
        harness.settle();
    }
    // 目录已按当前正文位置滚过：首项被推出面板视口，说明目录跟随生效。
    // cpui 0.5 起滚动视口外的无障碍矩形裁到视口边缘（高 0），以「标题 0 不再可见」判断。
    let first_visible = |harness: &Harness<aimio_app::Offscreen>| {
        harness.all(Role::Label).into_iter().any(|element| {
            element.name() == Some("标题 0") && element.rect().x < 420. && element.rect().h > 0.0
        })
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while first_visible(&harness) {
        assert!(
            std::time::Instant::now() < deadline,
            "outline panel should scroll away from its first item"
        );
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let _ = fs::remove_dir_all(&root);
}

/// 目录跟随改平滑滚动(Q-195):正文跳到后段时目录不是一帧瞬移入视口,而是多帧渐进入位。
#[test]
fn long_outline_follows_the_active_item_smoothly() {
    let root = workspace("outline-smooth");
    let mut markdown = String::new();
    for index in 0..60 {
        markdown.push_str(&format!(
            "# 标题 {index}\n\n这是用于撑开页面的正文段落。\n\n"
        ));
    }
    let path = root.join("smooth-outline.md");
    fs::write(&path, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1400, 800).motion(true),
        aimio_app::offscreen("preview", Some(path), Some(root.clone()), false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while !harness
        .all(Role::Label)
        .iter()
        .any(|element| element.name() == Some("标题 0"))
    {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    harness.click_at((310., 74.));
    harness.settle();
    // cpui 0.5 起滚动视口外的无障碍矩形裁到视口边缘（高 0、位置被钳到视口边），不能再按
    // 「首项的 y」观察滚动；改看面板内可见标题条目（高 > 0）的编号推进。
    let visible_tail = |harness: &Harness<_>| -> Option<usize> {
        harness
            .all(Role::Label)
            .into_iter()
            .filter(|element| element.rect().x < 420. && element.rect().h > 0.0)
            .filter_map(|element| element.name()?.strip_prefix("标题 ")?.parse::<usize>().ok())
            .max()
    };
    let first = visible_tail(&harness).expect("first visible outline entry");
    harness.scroll_at((700., 400.), 0., 20_000.);
    let mut steps = vec![first];
    let mut first_item_visible = true;
    for _ in 0..180 {
        harness.advance(std::time::Duration::from_millis(16));
        if !harness.all(Role::Label).into_iter().any(|element| {
            element.name() == Some("标题 0") && element.rect().x < 420. && element.rect().h > 0.0
        }) {
            first_item_visible = false;
        }
        if let Some(tail) = visible_tail(&harness)
            && *steps.last().unwrap() != tail
        {
            steps.push(tail);
        }
    }
    let last = *steps.last().unwrap();
    assert!(
        !first_item_visible,
        "first item should leave the panel: {steps:?}"
    );
    assert!(
        steps.len() > 3,
        "outline should travel through intermediate positions, not jump: {steps:?}"
    );
    assert!(
        steps.windows(2).all(|pair| pair[1] >= pair[0]),
        "outline should move monotonically toward later entries: {steps:?}"
    );
    let total = last - first;
    let max_step = steps
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .max()
        .unwrap_or(0);
    assert!(
        max_step < total * 9 / 10,
        "one frame should not cover the whole trip: total {total}, max step {max_step}, {steps:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn preview_wheel_scroll_moves_monotonically() {
    let root = workspace("scroll-feel");
    let mut text = String::new();
    for index in 0..120 {
        text.push_str(&format!("平滑段落 {index}。\n\n"));
    }
    let path = root.join("feel.md");
    fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700).motion(true),
        aimio_app::offscreen("preview", Some(path), None, false),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Label, "平滑段落 0。").is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未在 5 秒内落地");
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let before = harness.get(Role::Label, "平滑段落 3。").rect().y;
    harness.ctx.input.scroll_notches = true;
    harness.scroll_at((700., 400.), 0., 80.);
    let mut last = before;
    for _ in 0..24 {
        harness.advance(std::time::Duration::from_millis(8));
        if let Some(entry) = harness.find(Role::Label, "平滑段落 3。") {
            let y = entry.rect().y;
            assert!(
                y <= last + 1.,
                "scrolling down moved content back down: {last} -> {y}"
            );
            assert!(
                last - y < 30.,
                "one frame jumped the content: {last} -> {y}"
            );
            last = y;
        }
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn translation_page_switches_branches_and_links_to_models() {
    let root = workspace("settings-translation");
    // 大模型分支:注入一个本地基座(offscreen 专用变体)。
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen(
            "settings/translation-model",
            None,
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.get(Role::Label, "关闭思考模式");
    harness.get(Role::Button, "测试连接");
    harness.click(Role::RadioButton, "免费源");
    harness.settle();
    harness.get(Role::Label, "翻译源");

    // 无可用基座:大模型分支给空态,「去模型页」切到模型分区。
    let mut empty = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("settings/translation", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut empty, common::WAIT_MS);
    empty.click(Role::RadioButton, "大模型");
    empty.settle();
    empty.click(Role::Button, "去模型页");
    empty.settle();
    empty.get(Role::Button, "添加服务");

    let _ = fs::remove_dir_all(&root);
}

/// 宫格随窗口拉伸跨列即时重排，反向能回到原布局。
#[test]
fn gallery_resize_across_columns_reflows_and_returns() {
    let root = workspace("resize");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let wide_a = harness.get(Role::Button, "a").rect();
    let wide_c = harness.get(Role::Button, "c").rect();
    assert_eq!(wide_a.y, wide_c.y, "1440 wide puts a and c in the same row");

    harness.resize(800, 900);
    harness.settle();
    let narrow_a = harness.get(Role::Button, "a").rect();
    let narrow_c = harness.get(Role::Button, "c").rect();
    assert!(
        narrow_c.y > narrow_a.y + narrow_a.h * 0.5,
        "800 wide wraps c below a (2 columns), got a={narrow_a:?} c={narrow_c:?}"
    );

    harness.resize(1440, 900);
    harness.settle();
    let back_c = harness.get(Role::Button, "c").rect();
    assert_eq!(
        wide_c.y, back_c.y,
        "widening back restores the 4-column row"
    );
    assert!((wide_c.x - back_c.x).abs() < 1.0);
}

/// 跟手：窗口拉伸与侧栏拖宽都在当帧到达目标几何（无布局弹簧逐帧追赶）。
#[test]
fn gallery_layout_follows_resize_and_sidebar_drag_within_one_frame() {
    let root = workspace("follow");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let before = harness.get(Role::Button, "a").rect().w;
    assert!(
        (before - 260.0).abs() <= 1.0,
        "1440 window / 280 rail / 4 columns -> 260, got {before}"
    );

    // 窗口拉窄到 1000：一帧后（不 settle）卡宽即 3 列几何 208。
    harness.resize(1000, 900);
    let resized = harness.get(Role::Button, "a").rect().w;
    assert!(
        (resized - 208.0).abs() <= 1.0,
        "resize must land on the target card width in one frame, got {resized}"
    );

    harness.resize(1440, 900);
    harness.frame();
    // 拖动侧栏右缘到宽 382（指针 381 + 1）：下一帧渲染即按新可用宽 4 列卡宽 234 排布。
    harness.press_at((281., 400.));
    harness.move_to((381., 400.));
    harness.frame();
    let dragged = harness.get(Role::Button, "a").rect().w;
    assert!(
        (dragged - 234.0).abs() <= 1.0,
        "sidebar drag must reflow cards on the next frame, got {dragged}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// 进文件夹的转场(gallery-cards §7.2):按住卡登记意图 → 帧首捕获旧画面 → 松开导航
/// → 旧画面淡出覆盖**实时渲染的新目录页**(不再为新页捕获第二张位图)。
#[test]
fn gallery_enter_transition_keeps_incoming_grid_live() {
    let root = workspace("transition");
    let mut harness = Harness::with(
        Setup::new().size(900, 600),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let sub = harness.get(Role::Button, "sub").rect();
    let center = (sub.x + sub.w / 2., sub.y + sub.h / 2.);

    // 按住(登记意图)→ 推进两帧(帧首捕获旧画面)→ 松开(导航 + running)。
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    let r1 = harness.frame();
    let r2 = harness.frame();
    assert!(r1.drawn && r2.drawn);
    // 转场运行中:主区是实时元素树(新目录卡 b 可在树上找到),旧目录卡 a 已不在;
    // 旧画面位图只作为淡出层叠加在上面(可见性由 gallery_transition_bitmap_shows_the_old_page 守门)。
    assert!(
        harness.find(Role::Button, "a").is_none(),
        "the old directory's cards are gone from the real tree"
    );
    assert!(
        harness.find(Role::Button, "b").is_some(),
        "the incoming grid stays live during the transition (no second bitmap snapshot)"
    );

    // 动画(Enter 360ms)结束:新目录卡片稳定在。
    std::thread::sleep(std::time::Duration::from_millis(420));
    harness.settle();
    harness.get(Role::Button, "b");

    let _ = fs::remove_dir_all(&root);
}

/// 卡 rect 内的像素提取为持有数据(快照借 harness,先落成 Vec 再做后续可变操作)。
fn grab_rect(
    snapshot: &cpui_render::Snapshot,
    rect: cpui_render::Rect,
    width: f32,
) -> (usize, usize, Vec<u32>) {
    let scale = snapshot.width as f32 / width;
    let (x0, y0) = ((rect.x * scale) as usize, (rect.y * scale) as usize);
    let (x1, y1) = (
        (rect.right() * scale) as usize,
        (rect.bottom() * scale) as usize,
    );
    let stride = snapshot.width as usize;
    let x1 = x1.min(stride);
    let y1 = y1.min(snapshot.height as usize);
    let mut pixels = Vec::with_capacity((y1 - y0) * (x1 - x0));
    for y in y0..y1 {
        for x in x0..x1 {
            pixels.push(snapshot.pixels[y * stride + x]);
        }
    }
    (x1 - x0, y1 - y0, pixels)
}

/// 两组卡区像素不同的数量(每通道容差 3;抗锯齿抖动不计)。
fn diff_pixels(a: &[u32], b: &[u32]) -> usize {
    a.iter()
        .zip(b)
        .filter(|(pa, pb)| {
            let (pa, pb) = (**pa, **pb);
            ((pa >> 16) & 0xff).abs_diff((pb >> 16) & 0xff) > 3
                || ((pa >> 8) & 0xff).abs_diff((pb >> 8) & 0xff) > 3
                || (pa & 0xff).abs_diff(pb & 0xff) > 3
        })
        .count()
}

/// 回归守门(gallery-cards §5):hover 打开 → 移出到空白 → 弹簧收回到静止姿态;
/// 悬停状态一旦粘滞或收回跳变,这两段像素往返就会现形。
#[test]
fn gallery_hover_opens_and_recovers() {
    let root = workspace("hover-recover");
    let mut harness = Harness::with(
        Setup::new().size(900, 600),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let sub = harness.get(Role::Button, "sub").rect();
    let center = (sub.x + sub.w / 2., sub.y + sub.h / 2.);
    let rect = cpui_render::Rect::new(sub.x, sub.y, sub.w, sub.h);
    let (_, _, rest) = grab_rect(harness.snapshot(), rect, 900.);

    // 悬停进入:纸张上翻、整卡上浮,与静止有明显像素差。
    harness.move_to(center);
    harness.settle();
    let open = grab_rect(harness.snapshot(), rect, 900.).2;
    let open_diff = diff_pixels(&rest, &open);
    assert!(open_diff > 200, "hover should open the card: {open_diff}");

    // 移出到空白:弹簧收回,画面应回到静止姿态(粘滞 = 差异残留)。
    harness.move_to((sub.right() + 30., sub.y + 20.));
    harness.settle();
    let back = grab_rect(harness.snapshot(), rect, 900.).2;
    let back_diff = diff_pixels(&rest, &back);
    assert!(
        back_diff < 50,
        "leaving should restore the rest pose: {back_diff}"
    );

    let _ = fs::remove_dir_all(&root);
}

/// 最小探针:完全模拟主列嵌套 + **树突变时序**:第 1 帧只画 bar,第 2 帧起才声明
/// 位图层(转场的真实时序:真实树 → 位图层)。若树突变后位图层不渲染(主区残影),
/// 说明 damage/重绘链路对"声明式树突变 + absolute 新层"不标脏。
struct BitmapProbe(u32);

impl cpui::App for BitmapProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        self.0 += 1;
        // 复现转场帧的历史:此前多次「新建 Context + Offscreen + 渲染」(armed 反复捕获)。
        for _ in 0..10 {
            struct Blank;
            impl cpui::App for Blank {
                fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                    ui.column()
                        .w_fill()
                        .h_fill()
                        .bg(cpui::Color::hex(0xffffff))
                        .children(|_| {});
                }
            }
            let mut target = cpui::Offscreen::new(300., 240., ui.scale_factor()).unwrap();
            let mut ctx = cpui::Context::new(ui.theme());
            ctx.frame(&mut target, &mut Blank);
            ctx.frame(&mut target, &mut Blank);
            let _ = target.snapshot();
        }
        let red = cpui::Bitmap::from_rgba(64, 64, [255, 0, 0, 255].repeat(64 * 64)).unwrap();
        ui.column().w_fill().h_fill().children(|ui| {
            ui.row().w_fill().h_fill().children(|ui| {
                // 侧栏占位(40 宽)。
                ui.column().w(40.).h_fill().children(|_| {});
                // 主列(多套一层,复刻 main_column 的 column 嵌套)。
                ui.column().w_fill().h_fill().children(|ui| {
                    ui.column().w_fill().h_fill().children(|ui| {
                        // bar 占位(40 高)。
                        ui.column().w_fill().h(40.).children(|_| {});
                        if self.0 > 1 {
                            ui.column()
                                .absolute()
                                .left(0.)
                                .top(40.)
                                .w(40.)
                                .h(40.)
                                .bg(cpui::Color::hex(0x3366ff))
                                .opacity(1.)
                                .overflow_hidden()
                                .rounded(0.)
                                .children(|ui| {
                                    ui.image(&red).size(40., 40.);
                                });
                        }
                    });
                });
            });
        });
    }
}

#[test]
fn image_bitmap_renders_in_absolute_layer() {
    let mut harness = Harness::with(Setup::new().size(400, 200), BitmapProbe(0));
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 400., 60., 60.);
    assert_eq!(
        rgb,
        (255, 0, 0),
        "bitmap should render red after the tree switches, got {rgb:?}"
    );
}

/// 最小探针:custom_area + App::paint 直通渲染器 Frame 画位图(转场的备选绘制路线)。
/// 红块经 Frame::pixels_scaled 画到 absolute 层的 rect 上。
struct PaintProbe;

impl cpui::App for PaintProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        ui.column().w_fill().h_fill().children(|ui| {
            ui.column()
                .absolute()
                .left(40.)
                .top(40.)
                .w(40.)
                .h(40.)
                .overflow_hidden()
                .children(|ui| {
                    ui.custom_area(7, 40., 40.);
                });
        });
    }

    fn paint(&mut self, tag: u32, frame: &mut cpui::Frame<'_>, rect: cpui::Rect) {
        if tag == 7 {
            frame.pixels_scaled(
                rect,
                64,
                64,
                &[255, 0, 0, 255].repeat(64 * 64),
                frame.bounds(),
            );
        }
    }
}

#[test]
fn custom_area_paint_renders_bitmap() {
    let mut harness = Harness::with(Setup::new().size(400, 200), PaintProbe);
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 400., 60., 60.);
    assert_eq!(
        rgb,
        (255, 0, 0),
        "custom_area bitmap should render red, got {rgb:?}"
    );
}

/// 回归守门:指针停在卡内悬停按钮上,卡必须保持打开(settle 若仍振荡会因"永不停"
/// 直接 panic)。hot 归按钮时卡若按 Response::hovered() 判定会收回 → 按钮消失 →
/// 指针落回卡 → 再打开,无限弹跳;几何悬停口径(plinth library.rs 同源)不互斥。
#[test]
fn gallery_hover_survives_pointer_on_buttons() {
    let root = workspace("hover-button-oscillation");
    let mut harness = Harness::with(
        Setup::new().size(900, 600),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let sub = harness.get(Role::Button, "sub").rect();
    let center = (sub.x + sub.w / 2., sub.y + sub.h / 2.);

    // 悬停建立,然后指针移到「⋯」按钮中心(几何上仍在卡矩形内)。
    harness.move_to(center);
    harness.settle();
    harness.move_to((sub.right() - 28., sub.bottom() - 28.));
    // 收敛即通过:若按钮消失/卡收回形成振荡,settle 会因永不停而 panic。
    harness.settle();

    // 指针再移到「+」按钮、回到卡中心,同样必须稳定。
    harness.move_to((sub.right() - 50., sub.bottom() - 28.));
    harness.settle();
    harness.move_to(center);
    harness.settle();

    let _ = fs::remove_dir_all(&root);
}

/// 回归守门(gallery-cards §7):转场动画帧的主区必须显示旧页位图。
/// 实机日志证实链路(armed→running→captured new)与 360ms 帧流都在跑,但所有者
/// 看不到动画——此测试锁定位图本身可见(动画首帧缩放 1.0、不透明度 1,应与松开前
/// 的静止画面几乎逐像素相同;位图若是空白/透明,卡区像素会整个消失)。
#[test]
fn gallery_transition_bitmap_shows_the_old_page() {
    // 打开宫格诊断日志(写 %TEMP%\aimio-debug.log),测试后人工核对链路。
    // SAFETY: 单线程初始化前设置,进程内 OnceLock 之后只读。
    let root = workspace("transition-bitmap");
    let mut harness = Harness::with(
        Setup::new().size(900, 600),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let sub = harness.get(Role::Button, "sub").rect();
    let center = (sub.x + sub.w / 2., sub.y + sub.h / 2.);

    // 悬停建立 → 按住(帧首先捕获旧画面)→ 松开 → 推进两帧(动画 progress ≈ 0)。
    harness.move_to(center);
    harness.settle();
    let probe = cpui_render::Rect::new(sub.x, sub.y, sub.w, sub.h);
    // 位图是离屏渲染的旧页 = 静止姿态(离屏 Context 无 local,卡片不悬停),
    // 参照取静止页,不是悬停打开态。
    harness.move_to((sub.right() + 30., sub.y + 20.));
    harness.settle();
    let (_, _, before) = grab_rect(harness.snapshot(), probe, 900.);
    {
        let snap = harness.snapshot();
        let mut rgba = Vec::with_capacity(snap.pixels.len() * 4);
        for &pixel in &snap.pixels {
            rgba.push(((pixel >> 16) & 0xff) as u8);
            rgba.push(((pixel >> 8) & 0xff) as u8);
            rgba.push((pixel & 0xff) as u8);
            rgba.push(((pixel >> 24) & 0xff) as u8);
        }
        let png = cpui_render::png::encode(snap.width, snap.height, &rgba);
        let out = std::env::temp_dir().join("transition-before.png");
        let _ = std::fs::write(&out, png);
    }
    harness.move_to(center);
    harness.settle();
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    // 只抓起表后的第一帧（审计 16·15）：动画起点是帧时钟，首帧 progress≈0、
    // 旧画面必然在场；第二帧在负载重时会推进超过 36% 的旧画面淡出窗口，
    // 让断言随 CI 负载偶发超阈。单帧已足以证明位图合成存在。
    harness.frame();
    let (_, _, during) = grab_rect(harness.snapshot(), probe, 900.);
    let diff = diff_pixels(&before, &during);
    assert!(
        diff < 800,
        "the transition's first frame should show the old page bitmap, got {diff} px off"
    );

    let _ = fs::remove_dir_all(&root);
}

/// 回归守门(gallery-cards §7):实机点击的按住序列(hover 建立 → 按住 ~300ms →
/// 按下微动 → 松开)——armed 链路全程存活,松开起表而不是硬切。
#[test]
fn gallery_transition_survives_a_held_press() {
    let root = workspace("transition-held");
    let mut harness = Harness::with(
        Setup::new().size(900, 600),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let sub = harness.get(Role::Button, "sub").rect();
    let center = (sub.x + sub.w / 2., sub.y + sub.h / 2.);

    // 悬停建立(实机点击前指针必然先到卡上)。
    harness.move_to(center);
    harness.settle();

    // 按住 ~300ms:期间每帧登记意图 + dip 动画 + 帧首捕获旧画面。
    harness.press_at(center);
    harness.advance(std::time::Duration::from_millis(300));
    // 按住期间按下微动(实机手抖):hover/active 不应被打断。
    harness.move_to((center.0 + 2., center.1 + 2.));
    harness.release_at((center.0 + 2., center.1 + 2.));
    harness.frame();
    // 转场运行中(gallery-cards §7.2):新页改为实时渲染,卡 b 已在真实树上(旧页位图淡出覆盖)。
    assert!(
        harness.find(Role::Button, "b").is_some(),
        "a held press should still navigate and keep the incoming grid live"
    );
    harness.settle();
    harness.get(Role::Button, "b");

    let _ = fs::remove_dir_all(&root);
}

/// Q-146:侧栏切换主页/资料库概览 —— 旧页快照淡出覆盖实时新页,动画落定后新表面可见。
#[test]
fn sidebar_surface_switch_and_back_play_transitions() {
    let root = workspace("surface-switch");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        aimio_app::offscreen("fresh", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 用主页提示文字所在区域做像素探针(旧主页位图在转场首帧仍应覆盖在主区上)。
    let hint = harness.get(Role::Label, "Aimio").rect();
    let probe = cpui_render::Rect::new(hint.x - 4., hint.y - 4., hint.w + 8., hint.h + 8.);
    let (_, _, before) = grab_rect(harness.snapshot(), probe, 1200.);
    let row = harness.get(Role::TreeItem, "资料库").rect();
    let center = (row.x + row.w / 2., row.y + row.h / 2.);
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    // 侧栏点击在 release 帧尾部才 start;下一帧起表(progress≈0)画旧主页位图。
    harness.frame();
    let (_, _, during) = grab_rect(harness.snapshot(), probe, 1200.);
    let ink = |pixels: &[u32]| {
        pixels
            .iter()
            .filter(|&&pixel| {
                let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
                (r * 3 + g * 6 + b) / 10 < 180
            })
            .count()
    };
    assert!(
        ink(&before) > 100 && ink(&during) > 100,
        "old home page bitmap should stay visible on switch: before={} during={}",
        ink(&before),
        ink(&during)
    );
    harness.settle();
    let (_, _, after) = grab_rect(harness.snapshot(), probe, 1200.);
    assert!(
        ink(&after) < 50,
        "roots view replaces the old home bitmap after settle: after={}",
        ink(&after)
    );
    // 资料库根视图(Q-187):工作区卡片出现,主页内容退场。
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::Label, "Aimio").is_none(),
        "roots view replaces the home page"
    );
    // 回主页同样走 Switch 转场,且实时新页已在新表面(旧概览位图淡出)。
    let home_row = harness.get(Role::Button, "回到主页").rect();
    let home_center = (home_row.x + home_row.w / 2., home_row.y + home_row.h / 2.);
    harness.press_at(home_center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(home_center);
    harness.frame();
    assert!(
        harness.find(Role::Label, "Aimio").is_some(),
        "incoming home page stays live during the switch transition"
    );
    harness.settle();
    let _ = fs::remove_dir_all(&root);
}

/// Q-146:文档面包屑点目录回退 —— 旧文档不可快照,新宫格按 Exit 单向下场并落定。
#[test]
fn document_breadcrumb_back_plays_incoming_transition_and_settles() {
    let root = workspace("doc-crumb-transition");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 点面包屑根目录段的无障碍覆盖层（Role::Link），命中区与真实点击一致。
    let crumb = harness
        .all(Role::Link)
        .into_iter()
        .find(|element| element.name() == Some(root_name.as_str()))
        .expect("document breadcrumb workspace link")
        .rect();
    let center = (crumb.x + crumb.w / 2., crumb.y + crumb.h / 2.);
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    // Snapshot 转场进行中:主区跳过真实元素树(新宫格由位图进场),卡不在树里。
    assert!(
        harness.find(Role::Button, "a").is_none(),
        "gallery live content stays hidden during the incoming snapshot transition"
    );
    harness.settle();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while harness.find(Role::Button, "a").is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "gallery entry a renders; buttons={:?} links={:?} root_labels={:?} state={}",
            harness
                .all(Role::Button)
                .iter()
                .filter_map(|e| e.name().map(str::to_owned))
                .collect::<Vec<_>>(),
            harness
                .all(Role::Link)
                .iter()
                .filter_map(|e| e.name().map(str::to_owned))
                .collect::<Vec<_>>(),
            harness
                .all(Role::Label)
                .iter()
                .filter(|e| e.name() == Some(root_name.as_str()))
                .map(|e| {
                    let r = e.rect();
                    (r.x, r.y, r.w, r.h)
                })
                .collect::<Vec<_>>(),
            harness.app.gallery_debug_state(),
        );
        // 推进虚拟时钟：即使 settle 提前退出留下转场，也能走完收尾并放行实时宫格。
        harness.advance(std::time::Duration::from_millis(16));
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let _ = fs::remove_dir_all(&root);
}

/// Q-146:从文档页点侧栏主页 —— 文档不捕获旧快照,主页以单向下场位图进场。
#[test]
fn sidebar_click_from_document_to_home_plays_incoming_transition() {
    let root = workspace("doc-home-transition");
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::Button, "回到主页").rect();
    let center = (row.x + row.w / 2., row.y + row.h / 2.);
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    harness.frame();
    assert!(
        harness.find(Role::Label, "Aimio").is_none(),
        "live home content stays hidden while the incoming snapshot transition runs"
    );
    harness.settle();
    harness.get(Role::Label, "Aimio");
    let _ = fs::remove_dir_all(&root);
}

/// Q-146:侧栏点目录切宫格 —— 旧文档不可快照,宫格以单向下场位图进场并落定。
#[test]
fn sidebar_folder_click_plays_incoming_transition_and_settles() {
    let root = workspace("sidebar-folder-transition");
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 文件树在工作区详情侧栏：点工作区名进入详情页后 sub 目录行可见。
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::TreeItem, "sub").rect();
    let center = (row.x + row.w / 2., row.y + row.h / 2.);
    harness.press_at(center);
    harness.frame();
    harness.settle();
    harness.release_at(center);
    harness.settle();
    // 详情侧栏已位于工作区宫格：旧画面可快照走 Live 旧画面淡出，新页实时渲染。
    harness.get(Role::Button, "b");
    let _ = fs::remove_dir_all(&root);
}

/// Q-146:宫格面包屑回退 —— 既有 Exit 转场保留(旧子目录位图淡出,新父目录实时渲染)。
#[test]
fn gallery_breadcrumb_back_plays_exit_transition() {
    let root = workspace("gallery-crumb-transition");
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 进 sub 子目录(Enter 转场 settles),取 b 卡区域作旧画面探针。
    harness.click(Role::Button, "sub");
    harness.settle();
    // 指针移出卡片区(顶栏空白),避免悬停姿态与离屏快照的静止姿态不一致。
    harness.move_to((500., 24.));
    harness.settle();
    let b = harness.get(Role::Button, "b").rect();
    let probe = cpui_render::Rect::new(b.x, b.y, b.w, b.h);
    let (_, _, before) = grab_rect(harness.snapshot(), probe, 1440.);
    // 按住面包屑根目录段登记 Exit 意图,释放导航回父目录(窗宽 1440 时根段可见)。
    // 面包屑中间段与文档面包屑同款（无背景文字悬停变墨色），role 为 Label。
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .expect("workspace root name");
    let crumb = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some(root_name.as_str()) && element.rect().y < 44.)
        .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
        .expect("gallery breadcrumb workspace label")
        .rect();
    let center = (crumb.x + crumb.w / 2., crumb.y + crumb.h / 2.);
    harness.press_at(center);
    harness.frame();
    std::thread::sleep(std::time::Duration::from_millis(10));
    harness.frame();
    harness.release_at(center);
    let (_, _, during) = grab_rect(harness.snapshot(), probe, 1440.);
    let diff = diff_pixels(&before, &during);
    assert!(
        diff < 1200,
        "old subfolder bitmap should cover the probe on exit, differed {diff} px"
    );
    harness.settle();
    harness.get(Role::Button, "a");
    let _ = fs::remove_dir_all(&root);
}

/// Phase-3 W0 spike：cpui canvas 的 `Path` 填充与 `text/measure` 在离屏 Harness 可用。
struct CanvasSpike;

impl cpui::App for CanvasSpike {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        ui.column().w_fill().children(|ui| {
            ui.canvas(80., 40.).paint(|p| {
                let mut path = cpui::Path::new();
                path.move_to(10., 10.)
                    .line_to(70., 10.)
                    .line_to(70., 30.)
                    .line_to(10., 30.)
                    .close();
                p.fill_path(&path, cpui::FillRule::NonZero, cpui::Color::hex(0x00ff00));
                let font = cpui::Font::ui(14.);
                let width = p.measure(font, "Hi");
                assert!(width > 0.0, "canvas text measure should be positive");
                p.text(font, (4., 12.), "Hi", cpui::Color::hex(0x0000ff));
            });
        });
    }
}

#[test]
fn canvas_path_and_text_spike_renders() {
    let mut harness = Harness::with(Setup::new().size(400, 200), CanvasSpike);
    harness.settle();
    let rgb = pixel_at(harness.snapshot(), 400., 30., 20.);
    assert_eq!(rgb, (0, 255, 0), "canvas path fill should render green");
}

#[test]
fn home_page_shows_recent_and_opens_document_back_in_library() {
    let root = workspace("home-nav");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 点左上「回到主页」按钮：右栏切到主页简单页，顶栏只留标题/窗控（更多菜单不弹）。
    harness.click(Role::Button, "回到主页");
    harness.settle();
    harness.get(Role::Label, "Aimio");
    harness.click_at((1139., 22.));
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, "打开文件…").is_none(),
        "home surface hides document actions"
    );

    // 最近打开条目可点：切回资料库文档内容层。
    harness.click(Role::Button, "a.md");
    harness.settle();
    assert!(
        harness.find(Role::Button, "a.md").is_none(),
        "recent entry should disappear after leaving home"
    );
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("a.md") && element.rect().x > 290.),
        "opening the recent entry shows the document in the main pane"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn home_page_empty_recent_state_is_shown() {
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("home", None, None, false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.get(Role::Label, "Aimio");
    harness.get(Role::Label, "还没有最近打开的文档或工作区");
}

/// Phase-17 主页重排（参考 briefs/222）：窄列左对齐、行高 32、分组标题与路径/胶囊几何。
#[test]
fn home_layout_matches_reference_column_and_row_grid() {
    let root = workspace("home-grid");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.click(Role::Button, "回到主页");
    harness.settle();

    let brand = harness.get(Role::Label, "Aimio").rect();
    let version = harness
        .get(Role::Label, &format!("版本 {}", env!("CARGO_PKG_VERSION")))
        .rect();
    let start = harness.get(Role::Label, "开始").rect();
    let recent = harness.get(Role::Label, "最近").rect();
    let new_doc = harness.get(Role::Button, "新建文档").rect();
    let open = harness.get(Role::Button, "打开文件…").rect();
    let add = harness.get(Role::Button, "添加文件夹").rect();
    let recent_ws = harness.get(Role::Button, &root_name).rect();
    let recent_doc = harness.get(Role::Button, "a.md").rect();
    let quick = harness.get(Role::Button, "快速打开").rect();
    let clear = harness.get(Role::Button, "清空").rect();

    // 单列净宽 420；动作行、最近行、快速打开入口同列同宽。
    assert!(
        (new_doc.w - 420.).abs() <= 1.5,
        "home column width 420: {}",
        new_doc.w
    );
    for (name, rect) in [
        ("open", open),
        ("add", add),
        ("recent workspace", recent_ws),
        ("recent document", recent_doc),
        ("quick open", quick),
    ] {
        assert!(
            (rect.x - new_doc.x).abs() <= 0.5,
            "{name} aligns with the home column"
        );
        assert!(
            (rect.w - new_doc.w).abs() <= 0.5,
            "{name} shares the home column width"
        );
    }
    // 左对齐：分组题 x = 列左 + 10；品牌文字在 logo 44 + 间隔 12 之后。
    assert!((start.x - (new_doc.x + 10.)).abs() <= 1.5);
    assert!((recent.x - (new_doc.x + 10.)).abs() <= 1.5);
    assert!((brand.x - (new_doc.x + 66.)).abs() <= 1.5);
    assert!((version.x - brand.x).abs() <= 0.5);

    // 行高 32 连续；四行动作后到最近首行 = 组间距 20 + 组头 28。
    assert!((new_doc.h - 32.).abs() <= 0.5);
    assert!((open.y - (new_doc.y + 32.)).abs() <= 0.5);
    assert!((add.y - (open.y + 32.)).abs() <= 0.5);
    let first_recent_y = recent_ws.y.min(recent_doc.y);
    assert!((first_recent_y - (add.y + 32. + 32. + 20. + 28.)).abs() <= 1.5);
    assert!((recent_doc.h - 32.).abs() <= 0.5);
    // 快速打开入口在最近区下方（紧随最后一行的 32 行距）。
    let last_recent_y = recent_ws.y.max(recent_doc.y);
    assert!((quick.y - (last_recent_y + 32.)).abs() <= 1.5);
    // 「清空」右缘与列右缘内缩 4（文字再内缩 8）。
    assert!(((clear.x + clear.w) - (new_doc.x + new_doc.w - 4.)).abs() <= 1.5);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn library_startup_opens_roots_view_with_collapsed_tree() {
    let root = workspace("fresh-library");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("fresh-library", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 启动时打开=资料库：右栏根视图（工作区卡片），主页不显示，树保持折叠。
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::Label, "Aimio").is_none(),
        "library startup must not show home"
    );
    assert!(
        harness.find(Role::TreeItem, &root_name).is_none(),
        "library startup keeps the tree collapsed to level 1"
    );
    let top_buttons = harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y < 44. && !is_window_control(button.name()))
        .count();
    assert_eq!(
        top_buttons, 5,
        "roots view top bar keeps the four nav buttons and the view switch"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_startup_select_lists_home_and_library() {
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("settings", None, None, false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 触发框显示当前值「主页」；与原生界面语言下拉同宽（统一 160）且右缘对齐。
    let trigger_box = harness.get(Role::Button, "主页").rect();
    let language = harness.only(Role::ComboBox).rect();
    assert_eq!(
        trigger_box.w, language.w,
        "startup dropdown matches the native language select width"
    );
    assert_eq!(
        trigger_box.x + trigger_box.w,
        language.x + language.w,
        "settings dropdowns share the same right edge"
    );
    assert_eq!(
        trigger_box.h, language.h,
        "startup dropdown matches the native select height"
    );
    let trigger = harness.get(Role::Label, "主页").rect();
    harness.click_at((trigger.x + 12., trigger.y + trigger.h / 2.));
    harness.settle();
    let option = harness
        .all(Role::MenuItem)
        .into_iter()
        .filter(|element| {
            element.name() == Some("资料库") && element.rect().y > trigger.y + trigger.h
        })
        .map(|element| element.rect())
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("library option in the startup dropdown");

    // 选「资料库」后下拉关闭，触发框改显示「资料库」。
    harness.click_at((option.x + 12., option.y + option.h / 2.));
    harness.settle();
    let selected = harness
        .all(Role::Label)
        .into_iter()
        .find(|element| {
            element.name() == Some("资料库") && (element.rect().y - trigger.y).abs() < 8.
        })
        .expect("trigger should show the selected startup value");
    assert!(
        selected.rect().x > 500.,
        "selected startup value is shown in the settings control"
    );
}

/// 翻译页免费源下拉与设置页原生下拉同宽（统一 SELECT_WIDTH = 160）。
#[test]
fn settings_translation_free_source_dropdown_matches_select_width() {
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("settings/translation", None, None, false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let free = harness.get(Role::Button, "Microsoft").rect();
    assert_eq!(
        free.w, 160.,
        "translation service dropdown uses select width"
    );
    assert_eq!(
        free.h, 32.,
        "translation service dropdown uses control height"
    );
}

/// 翻译页「大模型」分支：自研模型商下拉与原生模型下拉同页统一宽度（同宽、同右缘）。
#[test]
fn settings_translation_provider_and_model_selects_share_uniform_width() {
    let root = workspace("settings-translation-width");
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen(
            "settings/translation-model",
            None,
            Some(root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let provider = harness.get(Role::Button, "本地 Ollama").rect();
    let model = harness.only(Role::ComboBox).rect();
    assert_eq!(
        provider.w, model.w,
        "provider (self-built) and model (native) dropdowns share one width"
    );
    assert_eq!(
        provider.x + provider.w,
        model.x + model.w,
        "provider and model dropdowns share the same right edge"
    );
    assert!(
        provider.w >= 160.,
        "the page keeps the select minimum width: {}",
        provider.w
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn library_row_plus_opens_add_folder_dialog_without_toggling_the_row() {
    let root = workspace("library-plus");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("fresh", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::TreeItem, "资料库").rect();
    let plus = (row.x + row.w - 34., row.y + row.h / 2.);
    let _output = harness.click_at(plus);
    assert_eq!(
        harness.app.dialog_request(),
        Some("add-folder"),
        "the library row + opens the add-folder dialog"
    );
    // + 只开文件夹对话框，不触发整行点击（不切根视图）。
    assert!(
        harness.find(Role::Button, root_name.as_str()).is_none(),
        "clicking + must not select the library roots view"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn fresh_start_shows_home_and_collapses_the_tree() {
    let root = workspace("fresh-start");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        aimio_app::offscreen("fresh", None, Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 新启动：右栏主页、侧栏只有一级分组；资料库与二级条目都不展开。
    harness.get(Role::Label, "Aimio");
    harness.get(Role::TreeItem, "资料库");
    assert!(
        harness.find(Role::TreeItem, &root_name).is_none(),
        "startup keeps the library section collapsed"
    );
    // 顶栏只留侧栏开关（资料库概览的添加文件夹改用分组行尾 +）。
    let top_buttons = harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y < 44. && !is_window_control(button.name()))
        .count();
    assert_eq!(
        top_buttons, 4,
        "home top bar keeps the sidebar toggle, home, back and forward buttons"
    );

    // 第一次点资料库：选中资料库并切到根视图（工作区卡片），但树不展开；主页退出。
    harness.click(Role::TreeItem, "资料库");
    harness.settle();
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::Label, "Aimio").is_none(),
        "library selection replaces the home page"
    );
    assert!(
        harness.find(Role::TreeItem, &root_name).is_none(),
        "first library click selects the page without expanding the tree"
    );
    let top_buttons = harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y < 44. && !is_window_control(button.name()))
        .count();
    assert_eq!(
        top_buttons, 5,
        "roots view top bar keeps the four nav buttons and the view switch"
    );

    // 第二次点资料库行本体：仍在根视图，不展开分组（展开只认小三角）。
    harness.click(Role::TreeItem, "资料库");
    harness.settle();
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::TreeItem, &root_name).is_none(),
        "clicking the library row body must not expand the tree"
    );

    // 点首列小三角：展开分组展示二级条目；右栏保持根视图。
    let row = harness.get(Role::TreeItem, "资料库").rect();
    let chevron = (row.x + 31., row.y + row.h / 2.);
    harness.click_at(chevron);
    harness.settle();
    harness.get(Role::TreeItem, &root_name);
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::TreeItem, "a.md").is_none(),
        "library list shows workspace names only, without the file tree"
    );

    // 再点行本体仍不折叠；再点小三角才折叠分组。
    harness.click(Role::TreeItem, "资料库");
    harness.settle();
    harness.get(Role::TreeItem, &root_name);
    let row = harness.get(Role::TreeItem, "资料库").rect();
    harness.click_at((row.x + 31., row.y + row.h / 2.));
    harness.settle();
    assert!(
        harness.find(Role::TreeItem, &root_name).is_none(),
        "only the chevron folds the tree"
    );

    // 展开后点击二级条目：进入资料库内容层（宫格）。
    let row = harness.get(Role::TreeItem, "资料库").rect();
    harness.click_at((row.x + 31., row.y + row.h / 2.));
    harness.settle();
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    // 点工作区名进入其详情页：右栏该工作区宫格，左栏切该工作区文件树（主页/资料库隐藏）。
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some(root_name.as_str()) && element.rect().x > 290.),
        "entering a workspace shows its gallery in the main pane"
    );
    harness.get(Role::Button, "回到主页");
    assert!(
        harness.find(Role::TreeItem, "资料库").is_none(),
        "workspace detail sidebar hides the library section"
    );
    harness.get(Role::TreeItem, "a.md");
    harness.get(Role::TreeItem, "sub");

    // 面包屑「资料库」回根视图：退出详情侧栏，恢复主页/资料库分区。
    let crumb = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some("资料库") && element.rect().y < 44.)
        .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
        .expect("breadcrumb library segment")
        .rect();
    harness.click_at((crumb.x + crumb.w / 2., crumb.y + crumb.h / 2.));
    harness.settle();
    harness.get(Role::TreeItem, "资料库");
    harness.get(Role::Button, &root_name);

    // 主页切换回来后再点资料库：主页退出并回到根视图。
    harness.click(Role::Button, "回到主页");
    harness.settle();
    harness.get(Role::Label, "Aimio");
    harness.click(Role::TreeItem, "资料库");
    harness.settle();
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::Label, "Aimio").is_none(),
        "leaving home clears the home page"
    );

    let _ = fs::remove_dir_all(&root);
}

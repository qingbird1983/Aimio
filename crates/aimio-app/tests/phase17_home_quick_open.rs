//! Phase-17 主页与快速打开（Harness 行为测试，对应方案 A2~A6）。

mod common;

use std::fs;

use common::Fixture;
use cpui::accesskit::Role;
use cpui::{Key, Shortcut};

fn shallow_doc_names(app: &aimio_app::Offscreen) -> Vec<String> {
    app.home_recent_names()
}

#[test]
fn home_shows_brand_actions_mixed_recent_and_clear() {
    let (fixture, doc) = common::workspace("p17-home");
    let root = fixture.root.clone();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = common::open(
        "home",
        Some(doc.clone()),
        Some(root.clone()),
        false,
        (1300, 820),
    );

    // 品牌区 + 快速打开入口 + 四行动作。
    harness.get(Role::Label, "Aimio-MD");
    let version = format!("版本 {}", env!("CARGO_PKG_VERSION"));
    harness.get(Role::Label, &version);
    harness.get(Role::Label, "开始");
    harness.get(Role::Label, "最近");
    harness.get(Role::Button, "快速打开");
    for action in ["新建文档", "打开文件…", "添加文件夹"] {
        harness.get(Role::Button, action);
    }
    // 最近区：工作区与文档混排（工作区刚添加，排在文档前）。
    assert_eq!(
        shallow_doc_names(&harness.app),
        vec![root_name.clone(), "a.md".to_owned()],
        "recent mixes workspace and document entries"
    );
    harness.get(Role::Button, &root_name);
    harness.get(Role::Button, "a.md");
    harness.get(Role::Button, "清空");

    // 清空：两类最近清空、列表空态、清空按钮消失。
    harness.click(Role::Button, "清空");
    harness.settle();
    assert_eq!(harness.app.recent_counts(), (0, 0));
    harness.get(Role::Label, "还没有最近打开的文档或工作区");
    assert!(
        harness.find(Role::Button, "清空").is_none(),
        "clear button hides with empty recent"
    );
    assert!(harness.find(Role::Button, "a.md").is_none());

    let _ = fs::remove_dir_all(&fixture.root);
}

#[test]
fn home_recent_workspace_opens_gallery_and_recent_document_opens() {
    let (fixture, doc) = common::workspace("p17-home-nav");
    let root = fixture.root.clone();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = common::open("home", Some(doc), Some(root.clone()), false, (1300, 820));

    // 点击最近工作区 → 进入该工作区宫格（卡片出现）。
    harness.click(Role::Button, &root_name);
    harness.settle();
    harness.get(Role::Button, "sub");
    assert!(
        harness.app.recent_counts().1 >= 1,
        "opening a workspace keeps it in recent workspaces"
    );

    // 回主页点最近文档 → 打开文档（离开主页）。
    harness.click(Role::TreeItem, "主页");
    harness.settle();
    harness.click(Role::Button, "a.md");
    harness.settle();
    assert!(
        harness.find(Role::Button, "a.md").is_none(),
        "recent entry disappears after leaving home"
    );
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("a.md") && element.rect().x > 290.),
        "opening the recent document shows it in the main pane"
    );

    let _ = fs::remove_dir_all(&fixture.root);
}

#[test]
fn home_action_rows_trigger_existing_flows() {
    // 打开文件 / 添加文件夹 → 对应系统对话框 key。
    let mut harness = common::open("home", None, None, false, (1200, 800));
    harness.click(Role::Button, "打开文件…");
    assert_eq!(harness.app.dialog_request(), Some("open-file"));

    let mut harness = common::open("home", None, None, false, (1200, 800));
    harness.click(Role::Button, "添加文件夹");
    assert_eq!(harness.app.dialog_request(), Some("add-folder"));

    // 设置动作行（主区内那个「设置」，不是侧栏底部入口）→ 进入设置页。
    let mut harness = common::open("home", None, None, false, (1200, 800));
    let action = harness
        .all(Role::Button)
        .into_iter()
        .find(|btn| btn.name() == Some("设置") && btn.rect().x > 280.)
        .expect("home action row for settings")
        .rect();
    harness.click_at((action.x + 40., action.y + action.h / 2.));
    harness.settle();
    harness.get(Role::Label, "通用");
}

#[test]
fn home_new_document_falls_back_to_folder_dialog_and_ctrl_n_shares_it() {
    // 主页无工作区：点新建文档 → 选文件夹请求；选中后自动添加工作区并创建/打开「未命名.md」。
    let target = Fixture::new("p17-newdoc");
    let mut harness = common::open("home", None, None, false, (1200, 800));
    harness.click(Role::Button, "新建文档");
    assert_eq!(harness.app.dialog_request(), Some("new-document-in"));
    harness.app.choose_file_dialog(target.root.clone());
    harness.frame();
    harness.settle();
    let draft = target.root.join("未命名.md");
    assert!(
        !draft.exists(),
        "new document is an in-memory draft until saved"
    );
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(
        draft.is_file(),
        "saving the draft creates Untitled.md inside the chosen folder"
    );
    assert!(
        harness.app.recent_counts().1 >= 1,
        "chosen folder is added as a workspace and recent workspace"
    );

    // Ctrl+N 在主页无工作区时走同一对话框流程。
    let mut harness = common::open("home", None, None, false, (1200, 800));
    let _ = harness.shortcut(Shortcut::command('n'));
    assert_eq!(
        harness.app.dialog_request(),
        Some("new-document-in"),
        "Ctrl+N shares the folder fallback"
    );

    // 有活动工作区时直接在该目录创建（不弹对话框）。
    let ws = Fixture::new("p17-newdoc-ws");
    let mut harness = common::open("fresh", None, Some(ws.root.clone()), false, (1200, 800));
    harness.click(Role::Button, "新建文档");
    harness.settle();
    assert_eq!(harness.app.dialog_request(), None);
    let draft = ws.root.join("未命名.md");
    assert!(
        !draft.exists(),
        "active workspace draft stays in memory until saved"
    );
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(
        draft.is_file(),
        "saving the draft writes Untitled.md into the active workspace"
    );

    let _ = fs::remove_dir_all(&target.root);
    let _ = fs::remove_dir_all(&ws.root);
}

#[test]
fn quick_open_shortcut_lists_recent_filters_and_opens_document() {
    let (fixture, doc) = common::workspace("p17-qo");
    let root = fixture.root.clone();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = common::open("home", Some(doc), Some(root.clone()), false, (1300, 820));
    let expected_recent = shallow_doc_names(&harness.app);

    // Ctrl+P 打开弹层；空查询显示与主页同源的最近分组。
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_open());
    assert_eq!(
        harness.app.quick_open_names(),
        expected_recent,
        "empty query shows the recent group"
    );

    // 输入过滤（b.md 在 sub 下）：分词/大小写不敏感。
    harness.type_text("B.MD");
    harness.frame();
    harness.frame();
    assert_eq!(harness.app.quick_open_names(), vec!["b.md".to_owned()]);

    // Enter 打开选中文档 → 弹层关闭、文档载入。
    harness.key(Key::Enter);
    harness.settle();
    assert!(!harness.app.quick_open_open());
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("b.md") && element.rect().x > 290.),
        "opening the chosen document shows it in the main pane"
    );

    // Esc 关闭；Ctrl+P 再按一次也是 toggle 关闭。
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    assert!(harness.app.quick_open_open());
    harness.key(Key::Escape);
    harness.frame();
    assert!(!harness.app.quick_open_open());

    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    assert!(harness.app.quick_open_open());
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    assert!(!harness.app.quick_open_open());

    // 点击行打开文档；点击遮罩关闭。
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    harness.type_text("b.md");
    harness.frame();
    harness.frame();
    harness.click(Role::Button, "b.md");
    harness.settle();
    assert!(!harness.app.quick_open_open());
    assert!(
        harness
            .all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("b.md") && element.rect().x > 290.),
        "opening the chosen document shows it in the main pane"
    );

    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    assert!(harness.app.quick_open_open());
    harness.click_at((40., 400.));
    harness.frame();
    assert!(!harness.app.quick_open_open(), "scrim click closes");

    // 打开后选择项目空查询为最近，仍包含工作区与文档。
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    let names = harness.app.quick_open_names();
    assert!(
        names.contains(&root_name) || names.contains(&"b.md".to_owned()),
        "recent group repopulates after opening a document: {names:?}"
    );
}

#[test]
fn quick_open_finds_workspace_and_opens_its_gallery() {
    let (fixture, doc) = common::workspace("p17-qo-ws");
    let root = fixture.root.clone();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(root.clone()),
        false,
        (1300, 820),
    );

    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    harness.frame();
    harness.type_text(&root_name);
    harness.frame();
    harness.frame();
    assert!(
        harness.app.quick_open_names().first().map(String::as_str) == Some(root_name.as_str()),
        "workspace name matches first: {:?}",
        harness.app.quick_open_names()
    );
    harness.key(Key::Enter);
    harness.settle();
    assert!(!harness.app.quick_open_open());
    harness.get(Role::Button, "sub");
}

#[test]
fn quick_open_selection_moves_and_stops_at_bounds() {
    let (fixture, doc) = common::workspace("p17-qo-move");
    let root = fixture.root.clone();
    let mut harness = common::open("home", Some(doc), Some(root.clone()), false, (1300, 820));
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_names().len() >= 2);
    assert_eq!(harness.app.quick_open_selected(), 0);
    harness.key(Key::Up);
    harness.frame();
    assert_eq!(
        harness.app.quick_open_selected(),
        0,
        "Up stops at the first row"
    );
    for _ in 0..10 {
        harness.key(Key::Down);
        harness.frame();
    }
    let last = harness.app.quick_open_names().len() - 1;
    assert_eq!(
        harness.app.quick_open_selected(),
        last,
        "Down stops at the last row"
    );
    harness.key(Key::Escape);
    harness.frame();
}

#[test]
fn quick_open_empty_states_and_truncation_hint() {
    // 无工作区、无最近：空库引导。
    let mut harness = common::open("quick-open", None, None, false, (1200, 800));
    harness.get(
        Role::Label,
        "还没有可搜索的文档。先在侧栏「资料库」行尾 + 添加文件夹",
    );
    harness.key(Key::Escape);
    harness.frame();

    // 60 个文档 → 输入命中超过 50 条：只显示 50 + 截断提示。
    let fixture = Fixture::new("p17-qo-limit");
    for index in 0..60 {
        fixture.write(&format!("doc-{index:02}.md"), "# doc\n");
    }
    let mut harness = common::open(
        "quick-open",
        None,
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    harness.type_text("doc");
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_truncated());
    assert_eq!(harness.app.quick_open_names().len(), 50);
    harness.get(Role::Label, "仅显示前 50 条，继续输入缩小范围");

    // 无匹配空态。
    harness.type_text("-zzz");
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_names().is_empty());
    harness.get(Role::Label, "没有匹配的文档或工作区");

    let _ = fs::remove_dir_all(&fixture.root);
}

#[test]
fn quick_open_blocked_in_settings_and_blocks_other_shortcuts_while_open() {
    // 设置页不响应 Ctrl+P。
    let mut settings = common::open("settings", None, None, false, (1200, 800));
    let _ = settings.shortcut(Shortcut::command('p'));
    settings.frame();
    assert!(
        !settings.app.quick_open_open(),
        "settings page ignores Ctrl+P"
    );

    // 弹层打开期间其它全局快捷键不执行（Ctrl+N 不弹新建对话框）。
    let mut harness = common::open("home", None, None, false, (1200, 800));
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    assert!(harness.app.quick_open_open());
    let _ = harness.shortcut(Shortcut::command('n'));
    harness.frame();
    assert_eq!(
        harness.app.dialog_request(),
        None,
        "Ctrl+N is blocked while quick open is open"
    );
    harness.key(Key::Escape);
    harness.frame();
    assert!(!harness.app.quick_open_open());
}

#[test]
fn quick_open_enter_does_not_submit_during_ime_composition() {
    let (fixture, doc) = common::workspace("p17-qo-ime");
    let root = fixture.root.clone();
    let mut harness = common::open("home", Some(doc), Some(root.clone()), false, (1300, 820));
    let _ = harness.shortcut(Shortcut::command('p'));
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_open());

    // 组合中（preedit 非空）：Enter 不触发打开，弹层保持打开。
    harness.compose("ni hao");
    harness.key(Key::Enter);
    harness.frame();
    assert!(
        harness.app.quick_open_open(),
        "Enter during IME composition must not submit"
    );
    // 提交文本后正常过滤/关闭。
    harness.type_text("a.md");
    harness.frame();
    harness.frame();
    assert!(harness.app.quick_open_open());
    harness.key(Key::Enter);
    harness.settle();
    assert!(!harness.app.quick_open_open());
    let _ = fs::remove_dir_all(&fixture.root);
}

#[test]
fn recent_workspace_is_recorded_when_opening_documents_in_workspace() {
    let (fixture, doc) = common::workspace("p17-recent-ws");
    let root = fixture.root.clone();
    // 只打开文档（不显式进工作区）：最近工作区也应写入。
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(root.clone()),
        false,
        (1200, 800),
    );
    harness.settle();
    assert!(
        harness.app.recent_counts().1 >= 1,
        "opening a document inside a workspace records the workspace"
    );
    assert_eq!(
        harness.app.recent_counts().0,
        1,
        "opening a document records it too"
    );
    let _ = fs::remove_dir_all(&fixture.root);
}

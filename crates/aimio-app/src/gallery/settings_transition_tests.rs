//! Q-189 设置页进出场接入页面转场 + 左导航宽度快照的回归测试。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cpui_test::{Harness, Role, Setup};

use super::*;
use crate::app::{ActiveSurface, App, MainView};

/// 转场快照走进程级 static，本文件测试串行跑。
static LOCK: Mutex<()> = Mutex::new(());

fn fixture(tag: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "aimio-settings-motion-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let doc = root.join("a.md");
    fs::write(&doc, "# A\n").unwrap();
    (root, doc)
}

fn open(page: &str, doc: Option<PathBuf>, root: &Path, dark: bool) -> Harness<App> {
    let app = crate::boot::offscreen(page, doc, Some(root.to_path_buf()), dark);
    let mut harness = Harness::with(Setup::new().size(1200, 820).theme(crate::theme(dark)), app);
    harness.settle();
    harness
}

fn click(harness: &mut Harness<App>, role: Role, name: &str) {
    let rect = harness.get(role, name).rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
}

fn settings_label() -> &'static str {
    aimio_i18n::tr("workspace-settings")
}

fn settings_back_label() -> &'static str {
    aimio_i18n::tr("settings-back")
}

#[test]
fn settings_enter_and_return_use_page_transition_targets() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = fixture("home-transition");
    let mut h = open("fresh", None, &root, false);

    click(&mut h, Role::Link, settings_label());
    let enter = h.app.transition.running.as_ref().expect("enter transition");
    assert_eq!(enter.dir, Dir::Enter);
    assert_eq!(enter.target, Target::Live);
    assert!(
        enter.old.is_some(),
        "home page snapshot fades over live settings"
    );
    assert_eq!(h.app.main_view, MainView::Settings);
    h.settle();
    assert!(h.app.transition.running.is_none());

    click(&mut h, Role::Link, settings_back_label());
    let exit = h.app.transition.running.as_ref().expect("exit transition");
    assert_eq!(exit.dir, Dir::Exit);
    assert_eq!(exit.target, Target::Snapshot);
    assert!(
        exit.old.is_none(),
        "settings page itself is not snapshotable"
    );
    assert_ne!(h.app.main_view, MainView::Settings);
    h.frame();
    assert!(
        h.app
            .transition
            .running
            .as_ref()
            .is_some_and(|t| t.new.is_some()),
        "returning home captures the incoming page snapshot"
    );
    h.settle();
    assert!(h.app.transition.running.is_none());
    assert_eq!(h.app.active_surface(), ActiveSurface::Home);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_from_document_degrades_to_live_fade_both_ways() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, doc) = fixture("doc-transition");
    let mut h = open("document", Some(doc), &root, false);

    click(&mut h, Role::Link, settings_label());
    let enter = h.app.transition.running.as_ref().expect("enter transition");
    assert_eq!(enter.dir, Dir::Enter);
    assert_eq!(enter.target, Target::Live);
    assert!(enter.old.is_none(), "document is not snapshotable");
    h.settle();

    click(&mut h, Role::Link, settings_back_label());
    let exit = h.app.transition.running.as_ref().expect("exit transition");
    assert_eq!(exit.dir, Dir::Exit);
    assert_eq!(exit.target, Target::Live);
    assert!(exit.old.is_none());
    h.settle();
    assert!(h.app.transition.running.is_none());
    assert_eq!(h.app.main_view, MainView::Document);
    assert_eq!(h.app.active_surface(), ActiveSurface::LibraryContent);
    assert!(
        h.all(Role::Label)
            .iter()
            .any(|element| element.name() == Some("A"))
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rapid_settings_reversal_replaces_the_in_flight_transition() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = fixture("rapid-reversal");
    let mut h = open("fresh", None, &root, false);

    click(&mut h, Role::Link, settings_label());
    assert_eq!(
        h.app.transition.running.as_ref().map(|t| t.dir),
        Some(Dir::Enter)
    );
    h.frame();
    click(&mut h, Role::Link, settings_back_label());
    let exit = h.app.transition.running.as_ref().expect("exit transition");
    assert_eq!(exit.dir, Dir::Exit);
    assert_eq!(exit.target, Target::Snapshot);
    assert!(exit.old.is_none());
    h.settle();
    assert!(h.app.transition.running.is_none());
    assert_eq!(h.app.active_surface(), ActiveSurface::Home);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_nav_width_snapshot_follows_sidebar_and_stays_fixed_for_the_session() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = fixture("nav-width");
    let mut h = open("fresh", None, &root, false);
    h.app.sidebar_width = 420.;

    click(&mut h, Role::Link, settings_label());
    h.settle();
    assert_eq!(h.app.settings_nav_width, 420.);
    assert!(
        h.app.settings_nav_visible(900.),
        "threshold uses the snapshot width"
    );
    assert!(!h.app.settings_nav_visible(899.));
    let general = h.get(Role::Link, aimio_i18n::tr("settings-general")).rect();
    let back = h.get(Role::Link, settings_back_label()).rect();
    assert_eq!((general.x, general.w), (14., 392.));
    assert_eq!((back.x, back.w), (14., 392.));

    // 设置页会话内主侧栏宽度变化不影响左导航/返回入口。
    h.app.sidebar_width = 320.;
    h.frame();
    let general = h.get(Role::Link, aimio_i18n::tr("settings-general")).rect();
    let back = h.get(Role::Link, settings_back_label()).rect();
    assert_eq!((general.w, back.w), (392., 392.));
    assert_eq!(h.app.settings_nav_width, 420.);

    // 退出不写回主侧栏；再次进入才按新宽度重取快照。
    click(&mut h, Role::Link, settings_back_label());
    h.settle();
    assert_eq!(h.app.settings_nav_width, 420.);
    click(&mut h, Role::Link, settings_label());
    assert_eq!(h.app.settings_nav_width, 320.);
    h.settle();
    let general = h.get(Role::Link, aimio_i18n::tr("settings-general")).rect();
    let back = h.get(Role::Link, settings_back_label()).rect();
    assert_eq!((general.w, back.w), (292., 292.));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_nav_hidden_when_sidebar_closed_keeps_back_entry() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = fixture("hidden-nav");
    let mut h = open("fresh", None, &root, false);
    h.app.sidebar_width = 420.;
    h.app.sidebar_open = false;
    h.app.open_settings();
    h.settle();
    assert_eq!(h.app.settings_nav_width, 420.);
    assert!(!h.app.settings_nav_visible(1200.));
    assert!(
        h.find(Role::Link, aimio_i18n::tr("settings-general"))
            .is_none()
    );
    assert!(h.find(Role::Link, settings_back_label()).is_some());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_transition_respects_reduce_motion() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _) = fixture("reduce-motion");
    let mut h = open("fresh", None, &root, false);
    h.app.config.reduce_motion = true;

    click(&mut h, Role::Link, settings_label());
    assert!(h.app.transition.running.is_none());
    assert!(h.app.transition.armed.is_none());
    assert_eq!(h.app.main_view, MainView::Settings);
    h.settle();

    click(&mut h, Role::Link, settings_back_label());
    assert!(h.app.transition.running.is_none());
    assert_eq!(h.app.active_surface(), ActiveSurface::Home);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn settings_live_fade_has_no_white_flash_in_dark_theme() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, doc) = fixture("dark-fade");
    let mut h = open("document", Some(doc), &root, true);
    click(&mut h, Role::Link, settings_label());
    // 文档旧画面不可快照：下一帧设置页实时内容从透明度 0 淡入，底色仍应已铺暗色主题。
    h.frame();
    let snapshot = h.snapshot();
    let scale = snapshot.width as f32 / 1200.;
    let at = (420. * scale) as usize * snapshot.width as usize + (600. * scale) as usize;
    let p = snapshot.pixels[at];
    let (r, g, b) = ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
    assert!(
        (r * 3 + g * 6 + b) / 10 < 110,
        "first fade frame should keep the dark background, got ({r}, {g}, {b})"
    );
    h.settle();

    let _ = fs::remove_dir_all(&root);
}

//! Q-189 设置页进出场接入页面转场 + 左导航宽度快照的回归测试。

use std::fs;
use std::path::{Path, PathBuf};

use cpui_test::{Harness, Role, Setup};

use std::time::Duration;

use aimio_config::GalleryView;

use super::*;
use crate::app::{ActiveSurface, App, MainView};
use crate::gallery::data::SnapshotState;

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
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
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

fn gallery_snapshot_state(h: &mut Harness<App>, main_size: (f32, f32)) -> SnapshotState {
    let style = h.app.reading_style(false);
    let column = aimio_markdown::render::reading::column_width(aimio_config::ColumnWidth::from(
        h.app.config.body_width,
    ))
    .unwrap_or(aimio_markdown::render::reading::STANDARD);
    let thumb = crate::gallery::thumb::ThumbParams { style, column };
    match capture_state(&mut h.app, main_size, thumb, Duration::ZERO) {
        Some(SnapshotView::Gallery(state)) => *state,
        _ => panic!("expected a gallery snapshot state"),
    }
}

fn rgba_diff(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0.iter())
        .filter(|(pa, pb)| (0..3).any(|index| pa[index].abs_diff(pb[index]) > 3))
        .count()
}

#[test]
fn settings_enter_and_return_use_page_transition_targets() {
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

#[test]
fn snapshot_state_follows_current_surface_and_grid_or_list_view() {
    let (root, _) = fixture("snapshot-state");
    fs::create_dir_all(root.join("sub")).unwrap();
    let mut h = open("gallery", Some(root.clone()), &root, false);

    let grid = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(!grid.list && !grid.cards.is_empty() && grid.rows.is_empty());

    h.app.config.gallery.view = GalleryView::List;
    h.settle();
    let list = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(list.list && list.cards.is_empty() && !list.rows.is_empty());

    h.app.library_roots = true;
    crate::boot_offscreen::wait_idle(&mut h, 30_000);
    assert_eq!(h.app.active_surface(), ActiveSurface::LibraryRoots);
    let roots_list = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(
        roots_list.list && roots_list.cards.is_empty() && !roots_list.rows.is_empty(),
        "roots view must snapshot list rows when in list mode"
    );

    h.app.config.gallery.view = GalleryView::Grid;
    crate::boot_offscreen::wait_idle(&mut h, 30_000);
    let roots_grid = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(!roots_grid.list && !roots_grid.cards.is_empty() && roots_grid.rows.is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn grid_snapshot_carries_current_scroll_window() {
    let (root, _) = fixture("grid-scroll");
    for index in 0..30 {
        fs::write(root.join(format!("doc-{index:02}.md")), "# doc\n").unwrap();
    }
    let mut h = open("gallery", Some(root.clone()), &root, false);
    let top = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(!top.list && top.scroll_off == 0.);
    let first = top.cards[0].name.clone();

    h.app.gallery_scroll = 913.;
    let scrolled = gallery_snapshot_state(&mut h, (920., 700.));
    assert!(!scrolled.list);
    assert!(
        scrolled.scroll_off > 0.,
        "grid snapshot carries the partial-row scroll offset"
    );
    assert_ne!(
        scrolled.cards.first().map(|card| card.name.as_str()),
        Some(first.as_str()),
        "grid snapshot must start from the currently visible row"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn list_page_snapshots_stay_list_for_workspace_and_roots() {
    for roots in [false, true] {
        let tag = if roots {
            "list-roots"
        } else {
            "list-workspace"
        };
        let (root, _) = fixture(tag);
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/one.md"), "# One\n").unwrap();
        let mut h = open("gallery", Some(root.clone()), &root, false);
        h.app.config.gallery.view = GalleryView::List;
        if roots {
            h.app.library_roots = true;
        }
        h.settle();
        assert_eq!(
            h.app.active_surface(),
            if roots {
                ActiveSurface::LibraryRoots
            } else {
                ActiveSurface::LibraryContent
            }
        );

        click(&mut h, Role::Link, settings_label());
        let old = h
            .app
            .transition
            .running
            .as_ref()
            .and_then(|t| t.old.as_ref())
            .expect("entering settings captures the list page")
            .rgba()
            .to_vec();
        h.settle();

        click(&mut h, Role::Link, settings_back_label());
        h.frame();
        let new = h
            .app
            .transition
            .running
            .as_ref()
            .and_then(|t| t.new.as_ref())
            .expect("returning to the list page captures a snapshot")
            .rgba()
            .to_vec();
        assert_eq!(old.len(), new.len());
        let diff = rgba_diff(&old, &new);
        assert!(
            diff < 4000,
            "roots={roots}: returning to list must show the list page snapshot, diff={diff} px"
        );
        h.settle();

        let _ = fs::remove_dir_all(&root);
    }
}

/// Q-223：多个线程同时跑页面转场捕获不得串台（旧实现走进程级 SNAPSHOT 槽，
/// 并发时会取到别的线程的页面或空槽 → 进入/返回快照对不上）。
#[test]
fn concurrent_page_snapshots_do_not_cross_talk() {
    let start = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|worker| {
            let start = std::sync::Arc::clone(&start);
            std::thread::spawn(move || {
                let tag = format!("concurrent-snapshot-{worker}");
                let (root, _) = fixture(&tag);
                fs::create_dir_all(root.join("sub")).unwrap();
                fs::write(root.join("sub/one.md"), "# One\n").unwrap();
                let mut h = open("gallery", Some(root.clone()), &root, false);
                h.app.config.gallery.view = GalleryView::List;
                h.settle();
                start.wait();
                for round in 0..12 {
                    click(&mut h, Role::Link, settings_label());
                    let old = h
                        .app
                        .transition
                        .running
                        .as_ref()
                        .and_then(|t| t.old.as_ref())
                        .expect("entering settings captures the list page")
                        .rgba()
                        .to_vec();
                    h.settle();
                    click(&mut h, Role::Link, settings_back_label());
                    h.frame();
                    let new = h
                        .app
                        .transition
                        .running
                        .as_ref()
                        .and_then(|t| t.new.as_ref())
                        .expect("returning to the list page captures a snapshot")
                        .rgba()
                        .to_vec();
                    assert_eq!(old.len(), new.len());
                    let diff = rgba_diff(&old, &new);
                    assert!(
                        diff < 4000,
                        "worker {worker} round {round}: concurrent snapshot cross-talk, diff={diff} px"
                    );
                    h.settle();
                }
                let _ = fs::remove_dir_all(&root);
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("snapshot worker panicked");
    }
}

/// 主页快照的可用高度必须与实时同口径（主区高），否则弹性留白少算一个顶栏高度，
/// 返回动效结束切到实时主页时内容整体「噔」一下下移。
#[test]
fn home_snapshot_height_matches_live_main_area() {
    let (root, _) = fixture("home-snapshot-height");
    let mut h = open("fresh", None, &root, false);
    let rail = if h.app.sidebar_visible(1200.) {
        h.app.sidebar_width
    } else {
        0.
    };
    let (mw, mh) = (1200. - rail, 820. - crate::shell::title_bar::BAR_HEIGHT);
    let style = h.app.reading_style(false);
    let column = aimio_markdown::render::reading::column_width(aimio_config::ColumnWidth::from(
        h.app.config.body_width,
    ))
    .unwrap_or(aimio_markdown::render::reading::STANDARD);
    let thumb = crate::gallery::thumb::ThumbParams { style, column };
    match capture_state(&mut h.app, (mw, mh), thumb, Duration::ZERO) {
        Some(SnapshotView::Home(state)) => assert_eq!(state.viewport_h, mh),
        _ => panic!("expected home snapshot state"),
    }
    let _ = fs::remove_dir_all(&root);
}

/// 返回主页时转场快照画出的内容起始行，应与动效结束后的实时主页一致（不跳位）。
#[test]
fn returning_home_snapshot_keeps_live_content_position() {
    let (root, _) = fixture("home-return-position");
    let mut h = open("fresh", None, &root, false);
    let rail = if h.app.sidebar_visible(1200.) {
        h.app.sidebar_width
    } else {
        0.
    };
    let top = crate::shell::title_bar::BAR_HEIGHT;
    let (mw, mh) = (
        (1200. - rail).round() as usize,
        (820. - top).round() as usize,
    );

    click(&mut h, Role::Link, settings_label());
    h.settle();
    click(&mut h, Role::Link, settings_back_label());
    h.frame();
    let snap = h
        .app
        .transition
        .running
        .as_ref()
        .and_then(|t| t.new.as_ref())
        .expect("returning home captures a snapshot")
        .rgba()
        .to_vec();
    assert_eq!(snap.len(), mw * mh * 4, "snapshot covers the main area");
    h.settle();

    let live = h.snapshot();
    let stride = live.width as usize;
    let mut live_main = Vec::with_capacity(mw * mh * 4);
    for y in 0..mh {
        for x in 0..mw {
            let p = live.pixels[(y + top.round() as usize) * stride + (x + rail.round() as usize)];
            live_main.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
    }
    let snap_row = first_content_row(&snap, mw, mh);
    let live_row = first_content_row(&live_main, mw, mh);
    assert!(
        (snap_row as i32 - live_row as i32).abs() <= 2,
        "home snapshot content row {snap_row} must match live row {live_row}"
    );

    let _ = fs::remove_dir_all(&root);
}

fn first_content_row(rgba: &[u8], width: usize, height: usize) -> usize {
    let bg = &rgba[0..3];
    (0..height)
        .find(|&y| {
            (0..width).any(|x| {
                let i = (y * width + x) * 4;
                (0..3).any(|c| rgba[i + c].abs_diff(bg[c]) > 3)
            })
        })
        .unwrap_or(height)
}

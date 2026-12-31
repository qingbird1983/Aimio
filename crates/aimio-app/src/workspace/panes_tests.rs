use cpui_test::{Harness, Role, Setup};
use std::time::Duration;

/// 连续滚轮滚动时 offset 单调前进，不因窗口化/高度回填回退或大幅跳变。
/// 分栏联调：打开长文档进入源码+预览双栏（文档就绪后返回 harness 与临时目录）。
fn split_harness(tag: &str) -> (Harness<crate::app::App>, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut text = String::new();
    for index in 0..160 {
        text.push_str(&format!(
            "## 标题 {index}\n\n段落 {index}：{}。\n\n",
            "这是一段用来撑开高度的中文正文，反复出现以验证双栏滚动跟随。"
        ));
    }
    let path = root.join("long.md");
    std::fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1400, 800).motion(true),
        crate::boot::offscreen("document", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !harness.app.units_ready || harness.app.rich_editor.editor.is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(harness.app.layout, crate::app::Layout::Split);
    for _ in 0..5 {
        harness.advance(Duration::from_millis(16));
    }
    (harness, root)
}

fn wheel_split(
    harness: &mut Harness<crate::app::App>,
    at: (f32, f32),
    dy: f32,
    frames: usize,
) -> Vec<(f32, f32)> {
    let mut offsets = Vec::new();
    for frame in 0..frames {
        harness.ctx.input.scroll_notches = true;
        if frame % 4 == 0 {
            harness.scroll_at(at, 0., dy);
        }
        harness.advance(Duration::from_millis(16));
        offsets.push((
            harness.app.source_scroll_offset,
            harness.app.viewport.offset,
        ));
    }
    offsets
}

fn assert_split_scroll(offsets: &[(f32, f32)], leader_is_right: bool, down: bool, direction: &str) {
    let ordered = |pair: (f32, f32)| {
        if leader_is_right {
            (pair.1, pair.0)
        } else {
            (pair.0, pair.1)
        }
    };
    let leader = |pair: (f32, f32)| ordered(pair).0;
    let follower = |pair: (f32, f32)| ordered(pair).1;
    let (first, last) = (leader(offsets[0]), leader(*offsets.last().unwrap()));
    assert!(
        if down {
            last > first + 300.
        } else {
            last < first - 100.
        },
        "leader did not scroll {direction}: {offsets:?}"
    );
    let mut previous = offsets[0];
    let mut stalled = 0usize;
    for &now in &offsets[1..] {
        let (pl, pf) = (leader(previous), follower(previous));
        let (nl, nf) = (leader(now), follower(now));
        let (leader_step, follower_step) = (nl - pl, nf - pf);
        if down {
            assert!(
                leader_step > 0.0,
                "leader stopped or bounced while scrolling down ({direction}): {offsets:?}"
            );
            assert!(
                follower_step >= -0.5 && leader_step < 150.,
                "follower bounced or leader jumped while scrolling down ({direction}): {offsets:?}"
            );
            if !leader_is_right && follower_step <= 0.0 {
                // 精确源映射在 markdown 标记/块间空白处可短暂停留，但不得卡顿成隔帧步进。
                stalled += 1;
            }
        } else {
            assert!(
                leader_step < 0.0,
                "leader stopped or bounced while scrolling up ({direction}): {offsets:?}"
            );
            assert!(
                follower_step <= 0.5 && leader_step > -150.,
                "follower bounced or leader jumped while scrolling up ({direction}): {offsets:?}"
            );
            if !leader_is_right && follower_step >= 0.0 {
                stalled += 1;
            }
        }
        previous = now;
    }
    if !leader_is_right {
        assert!(
            stalled * 4 <= offsets.len(),
            "right pane stalls too often while following the editor ({direction}): {offsets:?}"
        );
    }
    let (f_start, f_end) = (follower(offsets[0]), follower(*offsets.last().unwrap()));
    assert!(
        (f_end - f_start).abs() > 300.,
        "follower did not keep up ({direction}): {offsets:?}"
    );
}

#[test]
fn split_wheel_on_right_keeps_scrolling_and_editor_follows() {
    let (mut harness, root) = split_harness("split-right-wheel");
    let down = wheel_split(&mut harness, (1000., 400.), 120., 24);
    assert_split_scroll(&down, true, true, "right/down");
    let up = wheel_split(&mut harness, (1000., 400.), -120., 20);
    assert_split_scroll(&up, true, false, "right/up");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_wheel_on_left_keeps_scrolling_and_right_follows() {
    let (mut harness, root) = split_harness("split-left-wheel");
    let down = wheel_split(&mut harness, (500., 400.), 120., 24);
    assert_split_scroll(&down, false, true, "left/down");
    let up = wheel_split(&mut harness, (500., 400.), -120., 20);
    assert_split_scroll(&up, false, false, "left/up");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wheel_scroll_offsets_move_forward_smoothly() {
    let root = std::env::temp_dir().join(format!("aimio-scroll-feel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut text = String::new();
    for index in 0..120 {
        text.push_str(&format!("段落 {index}。\n\n"));
    }
    let path = root.join("long.md");
    std::fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700).motion(true),
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while harness.find(Role::Label, "段落 0。").is_none() {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut offsets = Vec::new();
    for _ in 0..20 {
        harness.ctx.input.scroll_notches = true;
        harness.scroll_at((700., 400.), 0., 80.);
        harness.advance(Duration::from_millis(16));
        offsets.push(harness.app.viewport.offset);
    }
    for pair in offsets.windows(2) {
        assert!(
            pair[1] + 0.5 >= pair[0],
            "content moved backwards while scrolling down: {offsets:?}"
        );
        assert!(
            pair[1] - pair[0] < 200.,
            "one frame jumped while scrolling: {offsets:?}"
        );
    }
    assert!(offsets.last().copied().unwrap_or(0.) > offsets[0] + 100.);
    let _ = std::fs::remove_dir_all(&root);
}

/// 含长表格的文档：快速滚到底再向上滚时，可见正文内容随滚动偏移连续移动，
/// 不得因表格首 pass 宽度错误/高度回填振荡而跳页（Q-161 长表格回归）。
#[test]
fn long_table_scroll_keeps_visible_content_continuous() {
    let root = std::env::temp_dir().join(format!("aimio-long-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut text = String::new();
    for i in 0..40 {
        text.push_str(&format!("前言段落 {i}：用来把阅读区滚到长表格附近。\n\n"));
    }
    text.push_str("| 编号 | 项目 | 说明 |\n| --- | --- | --- |\n");
    let long = "这是一段足够长的中文文字，用来让表格单元格在阅读列宽下折成多行，使表格高度明显大于按窗口宽度折行的估计，也让长表格在窗口化滚动时不断进出声明窗口。";
    for i in 0..29 {
        text.push_str(&format!(
            "| 行{i:02} | 长表格项目{i:02} | 说明{i:02}：{long} |\n"
        ));
    }
    text.push_str("\n表间段落：连接两张长表格的正文。\n\n");
    text.push_str("| 编号 | 项目 | 说明 |\n| --- | --- | --- |\n");
    for i in 0..11 {
        text.push_str(&format!(
            "| 行B{i:02} | 长表格项目B{i:02} | 说明B{i:02}：{long} |\n"
        ));
    }
    for i in 0..40 {
        text.push_str(&format!("后记段落 {i}：表格之后的正文。\n\n"));
    }
    let path = root.join("long-table.md");
    std::fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1200, 800).motion(true),
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !harness.app.units_ready {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.ctx.input.scroll_notches = true;
    // 打开后快速滚到底（中间经过长表格，窗口化跳过大部分块）。
    for _ in 0..60 {
        harness.scroll_at((600., 400.), 0., 600.);
    }
    for _ in 0..10 {
        harness.advance(Duration::from_millis(16));
    }
    let visible = |harness: &Harness<crate::app::App>| {
        let mut labels = std::collections::HashMap::new();
        for label in harness.all(Role::Label) {
            let rect = label.rect();
            if let Some(name) = label.name() {
                let own = name.starts_with("前言段落")
                    || name.starts_with("后记段落")
                    || name.starts_with("说明")
                    || name.starts_with("长表格项目")
                    || name.starts_with("行")
                    || name == "编号"
                    || name == "项目";
                if own && rect.x < 950. && (48. ..772.).contains(&rect.y) && rect.h > 1. {
                    labels.insert(name.to_owned(), rect.y);
                }
            }
        }
        labels
    };
    let mut prev_off = harness.app.viewport.offset;
    let mut prev = visible(&harness);
    let mut compared = 0;
    for _ in 0..50 {
        harness.scroll_at((600., 400.), 0., -120.);
        harness.advance(Duration::from_millis(16));
        let off = harness.app.viewport.offset;
        let now = visible(&harness);
        let moved = prev_off - off;
        for (name, y) in &now {
            if let Some(old) = prev.get(name) {
                assert!(
                    (y - old - moved).abs() <= 1.5,
                    "content jumped while scrolling up: {name:?} y {old} -> {y}, scroll moved {moved}"
                );
                compared += 1;
            }
        }
        prev = now;
        prev_off = off;
    }
    assert!(
        compared > 20,
        "expected continuous visible labels to compare, got {compared}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 长中文段落文档：滚到底后继续滚动不得回弹，向上滚动时可见正文随偏移连续移动
/// （行内折行宽度必须取阅读列宽，不能随新声明容器首 pass 回退窗口宽而高低跳变）。
#[test]
fn long_document_scroll_stays_stable_at_bottom() {
    let root = std::env::temp_dir().join(format!("aimio-long-text-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let long = "这是一段足够长的中文正文，用来让阅读列宽与窗口宽度下的折行行数不同，\
                从而暴露窗口化高度回填的来回跳变，也让滚动到底后的位置保持稳定。";
    let mut text = String::new();
    for i in 0..20 {
        text.push_str(&format!("前言段落{i:02}：{long}{long}\n\n"));
    }
    let command = "cargo xtask --very-long-command-name-with-many-arguments --first=alpha --second=beta --third=gamma --fourth=delta --fifth=epsilon";
    text.push_str("```bash\n");
    for _ in 0..8 {
        text.push_str(command);
        text.push('\n');
    }
    text.push_str("```\n\n");
    for i in 0..40 {
        text.push_str(&format!("长段落{i:02}：{long}{long}\n\n"));
    }
    let path = root.join("long-text.md");
    std::fs::write(&path, text).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(800, 600).motion(true),
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !harness.app.units_ready {
        assert!(std::time::Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.ctx.input.scroll_notches = true;
    for _ in 0..80 {
        harness.scroll_at((400., 300.), 0., 200.);
        harness.advance(Duration::from_millis(16));
    }
    let mut offsets = Vec::new();
    for _ in 0..60 {
        harness.scroll_at((400., 300.), 0., 200.);
        offsets.push(harness.app.viewport.offset);
    }
    for pair in offsets.windows(2) {
        assert!(
            pair[1] + 0.5 >= pair[0],
            "scroll bounced back at the bottom: {offsets:?}"
        );
    }
    let visible = |harness: &Harness<crate::app::App>| {
        let mut labels = std::collections::HashMap::new();
        for label in harness.all(Role::Label) {
            let rect = label.rect();
            if let Some(name) = label.name()
                && (name.starts_with("长段落") || name.starts_with("前言段落"))
                && rect.x < 950.
                && (48. ..572.).contains(&rect.y)
                && rect.h > 1.
            {
                labels.insert(name.to_owned(), rect.y);
            }
        }
        labels
    };
    let mut prev_off = harness.app.viewport.offset;
    let mut prev = visible(&harness);
    let mut compared = 0;
    for _ in 0..40 {
        harness.scroll_at((400., 300.), 0., -120.);
        harness.advance(Duration::from_millis(16));
        let off = harness.app.viewport.offset;
        let now = visible(&harness);
        let moved = prev_off - off;
        for (name, y) in &now {
            if let Some(old) = prev.get(name) {
                assert!(
                    (y - old - moved).abs() <= 1.5,
                    "content jumped while scrolling up: {name:?} y {old} -> {y}, scroll moved {moved}"
                );
                compared += 1;
            }
        }
        prev = now;
        prev_off = off;
    }
    assert!(
        compared > 20,
        "expected continuous visible labels to compare, got {compared}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

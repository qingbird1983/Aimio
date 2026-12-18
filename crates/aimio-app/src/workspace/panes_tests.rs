use cpui_test::{Harness, Role, Setup};
use std::time::Duration;

/// 连续滚轮滚动时 offset 单调前进，不因窗口化/高度回填回退或大幅跳变。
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
        offsets.push(harness.app.preview_scroll);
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
    harness.settle();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while harness.app.source_doc.is_none() {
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
    let mut prev_off = harness.app.preview_scroll;
    let mut prev = visible(&harness);
    let mut compared = 0;
    for _ in 0..50 {
        harness.scroll_at((600., 400.), 0., -120.);
        harness.advance(Duration::from_millis(16));
        let off = harness.app.preview_scroll;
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
    harness.settle();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while harness.app.source_doc.is_none() {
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
        offsets.push(harness.app.preview_scroll);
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
    let mut prev_off = harness.app.preview_scroll;
    let mut prev = visible(&harness);
    let mut compared = 0;
    for _ in 0..40 {
        harness.scroll_at((400., 300.), 0., -120.);
        harness.advance(Duration::from_millis(16));
        let off = harness.app.preview_scroll;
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

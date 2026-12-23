mod common;

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

fn bgs(snapshot: &cpui_render::Snapshot, width: f32, xs: &[f32; 3], y: f32) -> [u32; 3] {
    [
        pixel(snapshot, width, xs[0], y),
        pixel(snapshot, width, xs[1], y),
        pixel(snapshot, width, xs[2], y),
    ]
}

/// 回归：窗口按钮悬停跟随指针目标；官方 ghost 按钮自带悬停态与重绘。
#[test]
fn window_control_hover_follows_pointer() {
    let width = 1000.;
    let mut h = common::open("home", None, None, false, (1000, 700));
    h.settle();
    let names = [
        common::label("common-window-minimize"),
        common::label("common-window-maximize"),
        common::label("common-window-close"),
    ];
    let centers: Vec<(f32, f32)> = names
        .iter()
        .map(|name| {
            let r = h.get(cpui_test::Role::Button, name).rect();
            (r.x + 10., r.y + r.h / 2.)
        })
        .collect();
    let xs = [centers[0].0, centers[1].0, centers[2].0];
    let y = centers[0].1;
    let initial = bgs(h.snapshot(), width, &xs, y);
    assert_eq!(initial[0], initial[1]);
    assert_eq!(initial[1], initial[2]);
    // 依次悬停 最小 → 最大 → 关闭（复现实机“放到最大亮最小、放到关闭亮最大”）。
    for target in 0..3 {
        let _out = h.move_to((xs[target], y));
        h.advance(std::time::Duration::from_millis(200));
        h.settle();
        let after = bgs(h.snapshot(), width, &xs, y);
        for i in 0..3 {
            if i == target {
                assert_ne!(
                    after[i], initial[i],
                    "hover {target} should light button {i}"
                );
            } else {
                assert_eq!(
                    after[i], initial[i],
                    "hover {target} must not leave button {i} lit"
                );
            }
        }
    }
}

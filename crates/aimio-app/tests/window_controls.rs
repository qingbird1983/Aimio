mod common;

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

fn bgs(snapshot: &cpui_render::Snapshot, width: f32, xs: &[f32; 3]) -> [u32; 3] {
    [
        pixel(snapshot, width, xs[0], 6.),
        pixel(snapshot, width, xs[1], 6.),
        pixel(snapshot, width, xs[2], 6.),
    ]
}

/// 回归：窗口按钮悬停必须跟随指针目标；它们用普通 row 容器，cpui 不会因 hot 变化自动
/// 再画一帧，必须由 `hover_commit` 请求补帧（Q-168）。
#[test]
fn window_control_hover_follows_pointer() {
    let width = 1000.;
    let mut h = common::open("home", None, None, false, (1000, 700));
    h.settle();
    let xs = [width - 132. + 22., width - 88. + 22., width - 44. + 22.];
    let initial = bgs(h.snapshot(), width, &xs);
    assert_eq!(initial[0], initial[1]);
    assert_eq!(initial[1], initial[2]);
    // 依次悬停 最小 → 最大 → 关闭（复现实机“放到最大亮最小、放到关闭亮最大”）。
    for target in 0..3 {
        let out = h.move_to((xs[target], 24.));
        if out.repaint {
            h.frame();
        }
        let after = bgs(h.snapshot(), width, &xs);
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

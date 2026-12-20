//! GIF 动画（Phase-6 W3）：多帧位图与可见期间播放状态（按帧延迟循环、不可见停播）。

use std::collections::HashMap;
use std::time::Duration;

use cpui::Bitmap;

/// 解码后的 GIF 动画（位图尺寸一致，逐帧延迟毫秒）。
pub(crate) struct GifAnimation {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) frames: Vec<GifFrame>,
    /// 缓存预算计入的总字节数（帧数 × 整屏 RGBA）。
    pub(crate) total_bytes: usize,
}

pub(crate) struct GifFrame {
    pub(crate) bitmap: Bitmap,
    pub(crate) delay_ms: u16,
}

#[derive(Default)]
struct Playback {
    /// 累计可见播放时间（毫秒）：不可见间隔不计入，滚回来从暂停处继续。
    elapsed_ms: f32,
    last_visible: Option<f64>,
}

/// GIF 播放状态（挂在 `CodeSession`；按解码内容实例键控）。
#[derive(Default)]
pub(crate) struct GifPlayer {
    entries: HashMap<usize, Playback>,
}

impl GifPlayer {
    /// 当前帧索引与下一帧前的等待；`reduce_motion` 或单帧时停在首帧且不排重绘。
    pub(crate) fn advance(
        &mut self,
        gif: &GifAnimation,
        key: usize,
        now: f64,
        reduce_motion: bool,
    ) -> (usize, Option<Duration>) {
        if reduce_motion || gif.frames.len() <= 1 {
            self.entries.remove(&key);
            return (0, None);
        }
        // 超过 250ms 没画到的帧视为离开视口：这段间隔不计入播放时间。
        const INVISIBLE_GAP: f64 = 0.25;
        if self.entries.len() > 128 {
            self.entries.clear();
        }
        let state = self.entries.entry(key).or_default();
        if let Some(last) = state.last_visible {
            let delta = now - last;
            if delta > 0.0 && delta <= INVISIBLE_GAP {
                state.elapsed_ms += (delta * 1000.0) as f32;
            }
        }
        state.last_visible = Some(now);
        let total: f32 = gif
            .frames
            .iter()
            .map(|frame| f32::from(frame.delay_ms))
            .sum();
        let mut remaining = state.elapsed_ms.rem_euclid(total.max(1.0));
        for (index, frame) in gif.frames.iter().enumerate() {
            let delay = f32::from(frame.delay_ms).max(1.0);
            if remaining < delay {
                let wait = (delay - remaining).max(1.0);
                return (index, Some(Duration::from_millis(wait.ceil() as u64)));
            }
            remaining -= delay;
        }
        (gif.frames.len() - 1, Some(Duration::from_millis(50)))
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::time::Duration;

    use cpui_test::{Harness, Role, Setup};

    use super::*;
    use crate::preview::md_image::ImageContent;

    fn encode_animated_gif() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder =
                gif::Encoder::new(&mut bytes, 64, 64, &[255, 0, 0, 0, 255, 0]).expect("encoder");
            encoder.set_repeat(gif::Repeat::Infinite).expect("repeat");
            for index in [0u8, 1u8] {
                let frame = gif::Frame {
                    width: 64,
                    height: 64,
                    delay: 10,
                    buffer: Cow::Owned(vec![index; 64 * 64]),
                    ..Default::default()
                };
                encoder.write_frame(&frame).expect("frame");
            }
        }
        bytes
    }

    #[test]
    fn decoder_splits_multi_frame_gif_into_animation() {
        let bytes = encode_animated_gif();
        let content = crate::preview::md_image::decode::decode_bytes(&bytes).expect("decode");
        let ImageContent::Gif(animation) = content else {
            panic!("expected animated gif");
        };
        assert_eq!(animation.frames.len(), 2);
        assert_eq!(animation.frames[0].delay_ms, 100);
        assert_eq!(animation.frames[1].delay_ms, 100);
        assert_eq!(animation.total_bytes, 2 * 64 * 64 * 4);
    }

    #[test]
    fn playback_pauses_after_an_invisible_gap() {
        let bytes = encode_animated_gif();
        let content = crate::preview::md_image::decode::decode_bytes(&bytes).expect("decode");
        let ImageContent::Gif(animation) = content else {
            panic!("expected gif");
        };
        let mut player = GifPlayer::default();
        let key = 7;
        assert_eq!(player.advance(&animation, key, 1.0, false).0, 0);
        // 下一帧 60ms 后：仍在首帧，等待 40ms。
        let (index, wait) = player.advance(&animation, key, 1.06, false);
        assert_eq!(index, 0);
        assert_eq!(wait, Some(Duration::from_millis(40)));
        // 离开视口 1 秒后再出现：间隔不计入，不跳到后续帧。
        let (index, _) = player.advance(&animation, key, 2.06, false);
        assert_eq!(index, 0);
        // 紧接着再过 50ms：跨过首帧进入第二帧。
        let (index, _) = player.advance(&animation, key, 2.11, false);
        assert_eq!(index, 1);
        // reduce_motion：停在首帧且不排重绘。
        assert_eq!(player.advance(&animation, key, 2.5, true), (0, None));
    }

    fn sample_center(harness: &Harness<impl cpui::App>, rect: cpui::Rect) -> u32 {
        let snapshot = harness.snapshot();
        let x = ((rect.x + rect.w / 2.0) * snapshot.width as f32 / 1000.0) as usize;
        let y = ((rect.y + rect.h / 2.0) * snapshot.height as f32 / 700.0) as usize;
        snapshot.pixels[y * snapshot.width as usize + x] & 0x00ff_ffff
    }

    #[test]
    fn preview_gif_animates_while_visible_and_reduce_motion_stays_on_first_frame() {
        let root = std::env::temp_dir().join(format!("aimio-gif-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("anim.gif"), encode_animated_gif()).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(&doc, "# 动图\n\n![动图](anim.gif)\n").unwrap();

        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(true),
            crate::boot::offscreen("preview", Some(doc.clone()), None, false),
        );
        harness.app.base_reading.enabled = false;
        // 构造时默认新路径已渲染过一帧：切回旧路径后先重画，丢开新路径的无障碍树。
        harness.frame();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while harness.find(Role::Image, "动图").is_none() {
            assert!(std::time::Instant::now() < deadline, "GIF 未渲染");
            harness.frame();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let rect = harness.get(Role::Image, "动图").rect();
        assert_eq!(
            sample_center(&harness, rect),
            0xff0000,
            "first frame is red"
        );
        harness.advance(Duration::from_millis(120));
        assert_eq!(
            sample_center(&harness, rect),
            0x00ff00,
            "second frame is green"
        );

        // reduce_motion（主题 motion = 0）：停首帧。
        let mut still = Harness::with(
            Setup::new().size(1000, 700).motion(false),
            crate::boot::offscreen("preview", Some(doc), None, false),
        );
        still.app.base_reading.enabled = false;
        still.frame();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while still.find(Role::Image, "动图").is_none() {
            assert!(std::time::Instant::now() < deadline, "GIF 未渲染");
            still.frame();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let rect = still.get(Role::Image, "动图").rect();
        still.advance(Duration::from_millis(250));
        assert_eq!(
            sample_center(&still, rect),
            0xff0000,
            "reduce_motion keeps the first frame"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

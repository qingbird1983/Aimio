//! GIF 动画（Phase-18 从 app `preview/md_image/gif.rs` 迁入）：多帧位图与可见期间播放状态
//! （按帧延迟循环、不可见停播）。零 UI。

use std::collections::HashMap;
use std::time::Duration;

use super::RasterImage;

/// 解码后的 GIF 动画（逻辑画布尺寸 + 逐帧位图与延迟毫秒）。
#[derive(Clone)]
pub struct GifAnimation {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<GifFrame>,
    /// 缓存预算计入的总字节数（帧数 × 整屏 RGBA）。
    pub total_bytes: usize,
}

#[derive(Clone)]
pub struct GifFrame {
    pub pixels: RasterImage,
    pub delay_ms: u16,
}

#[derive(Default)]
struct Playback {
    /// 累计可见播放时间（毫秒）：不可见间隔不计入，滚回来从暂停处继续。
    elapsed_ms: f32,
    last_visible: Option<f64>,
}

/// GIF 播放状态（挂在 `App.gifs`/`PaintConfig.gifs`；按解码内容实例键控）。
#[derive(Default)]
pub struct GifPlayer {
    entries: HashMap<usize, Playback>,
}

impl GifPlayer {
    /// 当前帧索引与下一帧前的等待；`reduce_motion` 或单帧时停在首帧且不排重绘。
    pub fn advance(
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

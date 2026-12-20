//! `TextEngine` 便捷扩展：以核心 `FontSpec` 为参数转发测量/度量（核心各模块统一调用）。

use crate::ports::TextEngine;
use crate::scene::{FontMetrics, FontSpec};

pub trait TextEngineExt {
    fn width(&self, font: FontSpec, text: &str) -> f32;
    fn font_metrics(&self, font: FontSpec) -> FontMetrics;
}

impl<T: TextEngine + ?Sized> TextEngineExt for T {
    fn width(&self, font: FontSpec, text: &str) -> f32 {
        self.measure(text, &font)
    }

    fn font_metrics(&self, font: FontSpec) -> FontMetrics {
        self.metrics(&font)
    }
}

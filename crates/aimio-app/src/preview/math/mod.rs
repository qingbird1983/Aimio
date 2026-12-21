//! 公式环节：自研 TeX 子集解析 + 盒子布局 → 公式盒；绘制统一走基座 `Scene`/`PaintBackend`。
//!
//! - 布局缓存 [`MathCache`]：键 = 源码 + 显示模式 + 字号 + 颜色。
//! - 解析/排版适配自 plinth（Apache-2.0，见 `tex/`、`layout/` 文件头声明）；字体为随包
//!   KaTeX 字体（SIL OFL 1.1，见 `assets/fonts/katex/OFL.txt`）。

mod layout;
mod paint;
mod tex;

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use cpui::{Color, FontSystem};

pub(crate) use layout::MathBox;

/// 编辑页等外部画布直接绘制公式盒（`origin_x` 左端、`baseline_y` 基线）。
pub(crate) fn draw_box(
    painter: &mut cpui::Painter<'_>,
    math: &MathBox,
    origin_x: f32,
    baseline_y: f32,
    system: &FontSystem,
) {
    paint::draw(painter, math, origin_x, baseline_y, system);
}

/// 公式布局缓存上限（条）。
const CACHE_LIMIT: usize = 128;

type CacheKey = (u64, bool, u32, [u32; 4]);

/// 公式布局缓存（按源码 + 显示模式 + 字号 + 颜色；失败结果 `None` 也缓存）。
#[derive(Default)]
pub(crate) struct MathCache {
    entries: Vec<(CacheKey, Option<Rc<MathBox>>)>,
}

impl MathCache {
    fn key(source: &str, display: bool, size: f32, color: Color) -> CacheKey {
        // 源码进 u64 哈希键。
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        (
            hasher.finish(),
            display,
            size.to_bits(),
            [
                color.r.to_bits(),
                color.g.to_bits(),
                color.b.to_bits(),
                color.a.to_bits(),
            ],
        )
    }

    /// 取布局结果：命中时把条目挪到队尾（LRU），返回 `None` 表示未缓存。
    fn lookup(&mut self, key: &CacheKey) -> Option<Option<Rc<MathBox>>> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index);
        let value = entry.1.clone();
        self.entries.push(entry);
        Some(value)
    }

    fn store(&mut self, key: CacheKey, value: Option<Rc<MathBox>>) {
        if self.entries.len() >= CACHE_LIMIT {
            self.entries.remove(0);
        }
        self.entries.push((key, value));
    }

    /// 布局（缓存命中直接返回同一 `Rc`；失败返回 `None` 并缓存）。
    pub(crate) fn layout(
        &mut self,
        source: &str,
        display: bool,
        size: f32,
        color: Color,
        system: &FontSystem,
    ) -> Option<Rc<MathBox>> {
        let key = Self::key(source, display, size, color);
        if let Some(hit) = self.lookup(&key) {
            return hit;
        }
        let value = layout::layout(source, display, size, color, system).map(Rc::new);
        self.store(key, value.clone());
        value
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

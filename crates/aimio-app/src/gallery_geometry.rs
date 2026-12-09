//! 宫格几何：列数与卡片尺寸（纯逻辑，不碰 UI）。
//!
//! 公式照 quiet-md `src/folder_page.rs:1049-1066`，不另造响应式规则：
//! `col_w` 是唯一随窗口等比的量，`card_h` 固定 1.2 倍；断点由 `wide >= 4` 决定。

/// 卡片高宽比（固定 5:6 反过来：高 = 宽 × 1.2）。
pub(crate) const CARD_RATIO: f32 = 1.2;
/// 宫格**一行**的左右内边距（quiet-md 的行级 `px(24)`）：边距长在行上，列表视口多宽
/// 行就多宽，卡片组永远从左 24 开始，右侧余量随视口伸缩——瞬时宽度不匹配时也不会把
/// 卡片挤出可视区（Q-052 反馈的右侧裁切）。
pub(crate) const ROW_PAD: f32 = 24.;
/// 宫格左右留白合计，参与可用宽公式。
const GRID_PADDING: f32 = ROW_PAD * 2.;
/// 含纯文件夹层时的列间距；纯文档层用 16。
const FOLDER_GAP: f32 = 24.;
const DOCUMENT_GAP: f32 = 16.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Grid {
    /// 宫格可用宽（视口 − 侧栏占位 − 左右 24）。
    pub(crate) avail: f32,
    pub(crate) gap: f32,
    pub(crate) columns: usize,
    pub(crate) col_w: f32,
    pub(crate) card_h: f32,
}

/// 按视口宽、侧栏占位宽与「当前层是否含文件夹」算列数与卡片尺寸。
pub(crate) fn grid(viewport: f32, rail: f32, has_folders: bool) -> Grid {
    let avail = (viewport - rail - GRID_PADDING).max(1.);
    let gap = if has_folders {
        FOLDER_GAP
    } else {
        DOCUMENT_GAP
    };
    let span = avail + gap;
    let wide = ((span / (200. + gap)).floor() as usize).max(1);
    let columns = if wide >= 4 {
        ((span / (240. + gap)).floor() as usize).max(4)
    } else {
        ((span / (160. + gap)).floor() as usize).clamp(1, 3)
    };
    let col_w = ((avail - gap * (columns as f32 - 1.)) / columns as f32).max(1.);
    Grid {
        avail,
        gap,
        columns,
        col_w,
        card_h: col_w * CARD_RATIO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_layer_breaks_at_1180() {
        // 侧栏 280：1440 → 4 列、1180 → 3 列（含文件夹层，gap 24）。
        let wide = grid(1440., 280., true);
        assert_eq!(wide.columns, 4);
        assert!((wide.col_w - 260.).abs() < 0.01, "col_w {}", wide.col_w);
        assert!((wide.card_h - 312.).abs() < 0.01, "card_h {}", wide.card_h);

        assert_eq!(grid(1180., 280., true).columns, 3);
    }

    #[test]
    fn document_layer_keeps_four_columns_at_1180() {
        // 纯文档层 gap 16：1180 仍在 >= 4 分支，列数保持 4。
        assert_eq!(grid(1440., 280., false).columns, 4);
        assert_eq!(grid(1180., 280., false).columns, 4);
    }

    #[test]
    fn narrow_windows_fall_back_to_one_to_three_columns() {
        // 700 − 280 − 48 = 372，wide = 1 → 2 列。
        assert_eq!(grid(700., 280., false).columns, 2);
        // 极窄时至少一列，col_w 不为 0。
        let tiny = grid(400., 280., false);
        assert_eq!(tiny.columns, 1);
        assert!(tiny.col_w > 0.);
    }

    #[test]
    fn minimum_window_keeps_two_columns_without_the_rail() {
        // 最小窗口 480：侧栏自动隐藏（占位 0），两侧各 24 后仍有 432，两列。
        assert_eq!(grid(480., 0., false).columns, 2);
        assert_eq!(grid(480., 0., true).columns, 2);
    }
}

//! 分栏滚动同步：编辑器 ↔ 右栏（原文滚动容器 / 译文块流）按进度双向跟随。
//!
//! cpui 的 `scroll_metrics` / `set_scroll_offset` 已在同一帧可读写，不需要原版的
//! 150ms 轮询线程。同步货币是内容进度比例；被动侧本轮被写入的值记入锚点，下一帧
//! 读回约等于写入值，不会反向拖拽。

use crate::app::{App, Layout};

const EPS: f64 = 0.002;

#[derive(Default)]
pub(crate) struct ScrollSyncAnchor {
    editor: Option<f64>,
    right: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum SyncStep {
    None,
    /// 编辑器主导：右栏滚到该进度。
    ToRight {
        progress: f64,
    },
    /// 右栏主导：编辑器滚到该进度。
    ToEditor {
        progress: f64,
    },
}

fn moved(now: Option<f64>, then: Option<f64>) -> bool {
    match (now, then) {
        (Some(now), Some(then)) => (now - then).abs() > EPS,
        (Some(_), None) => true,
        _ => false,
    }
}

/// 纯决策：两侧同动时编辑器优先（右栏常因窗口变化重排，不应反向拖编辑器）。
pub(crate) fn sync_step(
    editor: Option<f64>,
    right: Option<f64>,
    anchor: &mut ScrollSyncAnchor,
) -> SyncStep {
    let editor_moved = moved(editor, anchor.editor);
    let right_moved = moved(right, anchor.right);
    match (editor_moved, right_moved) {
        (true, _) => {
            let progress = editor.unwrap_or(0.).clamp(0., 1.);
            anchor.editor = editor;
            anchor.right = Some(progress);
            SyncStep::ToRight { progress }
        }
        (false, true) => {
            let progress = right.unwrap_or(0.).clamp(0., 1.);
            anchor.right = right;
            anchor.editor = Some(progress);
            SyncStep::ToEditor { progress }
        }
        _ => {
            anchor.editor = editor;
            anchor.right = right;
            SyncStep::None
        }
    }
}

/// 一帧同步：只在分栏、开关打开、且没有目录跳转动画时工作。
pub(crate) fn tick(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.layout != Layout::Split {
        app.scroll_sync_anchor = ScrollSyncAnchor::default();
        return;
    }
    if !app.config.scroll_sync_enabled() || app.scroll_jump.is_some() {
        return;
    }
    let (Some(editor), Some(right)) = (app.editor_response, app.reading_scroll_response) else {
        return;
    };
    let editor_progress = ui
        .scroll_metrics(&editor)
        .map(|metrics| f64::from(metrics.progress()));
    let right_progress = ui
        .scroll_metrics(&right)
        .map(|metrics| f64::from(metrics.progress()));
    match sync_step(editor_progress, right_progress, &mut app.scroll_sync_anchor) {
        SyncStep::None => {}
        SyncStep::ToRight { progress } => {
            if let Some(metrics) = ui.scroll_metrics(&right) {
                let offset = metrics.max_offset() * progress as f32;
                ui.set_scroll_offset(&right, offset);
            }
        }
        SyncStep::ToEditor { progress } => {
            if let Some(metrics) = ui.scroll_metrics(&editor) {
                let offset = metrics.max_offset() * progress as f32;
                ui.set_scroll_offset(&editor, offset);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_movement_produces_no_step() {
        let mut anchor = ScrollSyncAnchor::default();
        assert_eq!(
            sync_step(Some(0.3), Some(0.3), &mut anchor),
            SyncStep::ToRight { progress: 0.3 }
        );
        assert_eq!(sync_step(Some(0.3), Some(0.3), &mut anchor), SyncStep::None);
    }

    #[test]
    fn editor_scroll_drags_the_right_side() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.8), Some(0.2), &mut anchor),
            SyncStep::ToRight { progress: 0.8 }
        );
        assert_eq!(sync_step(Some(0.8), Some(0.8), &mut anchor), SyncStep::None);
    }

    #[test]
    fn right_scroll_drags_the_editor() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.2), Some(0.7), &mut anchor),
            SyncStep::ToEditor { progress: 0.7 }
        );
        assert_eq!(sync_step(Some(0.7), Some(0.7), &mut anchor), SyncStep::None);
    }

    #[test]
    fn editor_wins_when_both_move_and_tiny_jiggles_are_ignored() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.9), Some(0.1), &mut anchor),
            SyncStep::ToRight { progress: 0.9 }
        );
        assert_eq!(
            sync_step(Some(0.9005), Some(0.9005), &mut anchor),
            SyncStep::None
        );
    }
}

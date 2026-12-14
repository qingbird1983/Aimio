//! 通知层(M6):cpui toast(底部;`duration` 自动消失,同类 key 替换)。
//!
//! 原版 notice.rs 的 NoticeKind 同类替换由 toast 的 `key` 承担;持久条目
//! (解析中)沿用同机制。

use crate::app::App;

/// 消息停留时长。
const MESSAGE_DURATION: std::time::Duration = std::time::Duration::from_secs(3);

/// toast 渲染:有 message 时声明(取出即注册,自动消失)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if let Some(message) = app.message.take() {
        ui.toast(message)
            .key("app-message")
            .duration(MESSAGE_DURATION);
    }
}

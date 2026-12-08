//! 全局通知：瞬时消息 / 翻译失败 / 解析中 / 配置读取错误统一走 gpui-kit 的通知组件。
//!
//! 位置在窗口底部居中（`boot.rs` 里设 `theme.notification`），进场 / 退场滑动与多条堆叠
//! 由组件自带；本文件只负责把应用状态同步成通知条目，并接住其它模块的一次性通知。

use std::collections::HashMap;
use std::time::Duration;

use aimio_i18n::{Text, fill, tr};
use gpui_kit::AppContext as _;
use gpui_kit::component::notification::{Notification, NotificationList, NotificationType};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Styled as _, Task, Window, div,
};

use crate::app::App;
use crate::boot::ConfigFailure;

/// 常驻通知的种类：同一类只占一条（内容变化时替换）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NoticeKind {
    Parsing,
    Message,
    Failures,
    Config,
}

struct NoticeItem {
    kind: NoticeKind,
    text: String,
    tone: NotificationType,
    autohide: bool,
}

/// 一次性通知（连接测试等），没有对应状态，推完即走。
pub(crate) struct PendingNotice {
    tone: NotificationType,
    text: String,
}

/// 通知列表与常驻条目的状态；App 只持有它，渲染与同步都在本文件。
pub(crate) struct NoticeState {
    list: Entity<NotificationList>,
    handles: HashMap<NoticeKind, Entity<Notification>>,
    pending: Vec<PendingNotice>,
    last: HashMap<NoticeKind, String>,
    last_message: Option<String>,
    task: Option<Task<()>>,
}

impl NoticeState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<App>) -> Self {
        Self {
            list: cx.new(|cx| NotificationList::new(window, cx)),
            handles: HashMap::new(),
            pending: Vec::new(),
            last: HashMap::new(),
            last_message: None,
            task: None,
        }
    }
}

/// 给常驻通知一个稳定的 id 类型，同一类重复推送时替换旧条目。
struct AppNotice;

/// 通知层：铺满窗口但不参与布局，否则会被主区挤成零高。
pub(crate) fn layer(app: &App) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(app.notice.list.clone())
        .into_any_element()
}

impl App {
    /// 排队一条一次性通知；界面渲染时再送进通知列表（没有 `Window` 的调用点也能用）。
    pub(crate) fn notify_success(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.push_pending(NotificationType::Success, text.into(), cx);
    }

    pub(crate) fn notify_error(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.push_pending(NotificationType::Error, text.into(), cx);
    }

    fn push_pending(&mut self, tone: NotificationType, text: String, cx: &mut Context<Self>) {
        self.notice.pending.push(PendingNotice { tone, text });
        cx.notify();
    }
}

/// 应用状态 → 通知条目；「未配置模型」不常驻，只有用户点翻译时才推一条瞬时消息。
fn notice_items(app: &App) -> Vec<NoticeItem> {
    let locale = app.locale;
    let mut items = Vec::new();
    if !app.units_ready {
        items.push(NoticeItem {
            kind: NoticeKind::Parsing,
            text: tr(locale, Text::Parsing).to_owned(),
            tone: NotificationType::Info,
            autohide: false,
        });
    }
    if let Some(message) = &app.message {
        items.push(NoticeItem {
            kind: NoticeKind::Message,
            text: message.clone(),
            tone: NotificationType::Info,
            autohide: false,
        });
    }
    if !app.failures.is_empty() {
        items.push(NoticeItem {
            kind: NoticeKind::Failures,
            text: fill(
                tr(locale, Text::TranslateFailures),
                &[
                    ("count", &app.failures.len().to_string()),
                    ("reason", &app.failures[0].1),
                ],
            ),
            tone: NotificationType::Warning,
            autohide: false,
        });
    }
    if let Some(failure) = &app.config_error {
        items.push(NoticeItem {
            kind: NoticeKind::Config,
            text: match failure {
                ConfigFailure::DirUnavailable => tr(locale, Text::ConfigDirUnavailable).to_owned(),
                ConfigFailure::Read(error) => fill(
                    tr(locale, Text::ConfigReadFailed),
                    &[("error", error.as_str())],
                ),
            },
            tone: NotificationType::Error,
            autohide: false,
        });
    }
    items
}

/// 把排队的一次性通知与状态变化同步进通知列表；瞬时消息 6 秒后关掉。
pub(crate) fn tick(app: &mut App, window: &mut Window, cx: &mut Context<App>) {
    for note in std::mem::take(&mut app.notice.pending) {
        app.notice.list.update(cx, |list, cx| {
            list.push(
                Notification::new().message(note.text).with_type(note.tone),
                window,
                cx,
            );
        });
    }

    let items = notice_items(app);
    let mut current = HashMap::new();
    for item in &items {
        current.insert(item.kind, item.text.clone());
    }

    // 状态消失的常驻条目：走组件自己的退场动画关掉。
    let gone: Vec<NoticeKind> = app
        .notice
        .handles
        .keys()
        .copied()
        .filter(|kind| !current.contains_key(kind))
        .collect();
    for kind in gone {
        if let Some(note) = app.notice.handles.remove(&kind) {
            note.update(cx, |note, cx| note.dismiss(window, cx));
        }
    }

    // 新出现或文案变化的条目：固定 id 替换旧条目。
    for item in items {
        if app.notice.last.get(&item.kind) == Some(&item.text) {
            continue;
        }
        let before = app.notice.list.read(cx).notifications();
        app.notice.list.update(cx, |list, cx| {
            list.push(
                Notification::new()
                    .message(item.text.clone())
                    .with_type(item.tone)
                    .autohide(item.autohide)
                    .id1::<AppNotice>(item.kind as usize),
                window,
                cx,
            );
        });
        let after = app.notice.list.read(cx).notifications();
        if let Some(note) = after.into_iter().find(|note| !before.contains(note)) {
            app.notice.handles.insert(item.kind, note);
        }
    }
    app.notice.last = current;

    // 瞬时消息内容变化时重新计时，6 秒后清掉（常驻条目不受影响）。
    let message = app.message.clone();
    if message == app.notice.last_message {
        return;
    }
    app.notice.last_message = message.clone();
    app.notice.task = None;
    if message.is_some() {
        app.notice.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            this.update(cx, |this, cx| {
                if this.message.is_some() {
                    this.message = None;
                    cx.notify();
                }
            })
            .ok();
        }));
    }
}

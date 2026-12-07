//! 文件操作的对话框（Q-052）：重命名输入、删除确认、移动目标选择。
//!
//! 三者的「执行」都在 `file_ops.rs`；这里只负责问与确认。删除用 `AlertDialog`，
//! 改名与移动用 `Dialog`；`Esc` 取消、`Enter` 确认（组件自带）。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};
use gpui_kit::AppContext as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
    input::{Input, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::gpui::{
    App as GpuiApp, ClickEvent, Context, Focusable as _, InteractiveElement as _,
    ParentElement as _, SharedString, Styled as _, Window, px,
};

use crate::app::App;
use crate::more_menu::{Tone, row};
use crate::sidebar::{hover_fills, ink2, muted};

impl App {
    /// 目录在菜单里的显示名：相对它所属的工作区根；不在任何工作区里时用绝对路径。
    pub(crate) fn display_dir(&self, dir: &Path) -> String {
        let root = self
            .workspaces
            .iter()
            .filter(|root| dir.starts_with(root))
            .max_by_key(|root| root.components().count());
        let Some(root) = root else {
            return dir.display().to_string();
        };
        let root_name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let rest = dir.strip_prefix(root).unwrap_or(Path::new(""));
        if rest.as_os_str().is_empty() {
            root_name.to_owned()
        } else {
            format!("{root_name}/{}", rest.display())
        }
    }

    /// 重命名对话框：目录预填全名，文档只预填主名（扩展名保持原样）。
    pub(crate) fn prompt_rename(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let is_document = path.is_file();
        let current = if is_document {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default()
        } else {
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
        }
        .to_owned();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(current)
                .placeholder(tr(locale, Text::RenamePlaceholder))
        });
        let first_frame = std::cell::Cell::new(true);
        let weak = cx.weak_entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            if first_frame.replace(false) {
                input.focus_handle(cx).focus(window, cx);
            }
            let submit = {
                let weak = weak.clone();
                let input = input.clone();
                let path = path.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut GpuiApp| {
                    let name = input.read(cx).value().to_string();
                    window.close_dialog(cx);
                    weak.update(cx, |this, cx| this.commit_rename(path.clone(), name, cx))
                        .ok();
                }
            };
            dialog
                .title(tr(locale, Text::MenuRename))
                .w(px(420.))
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("rename-cancel")
                                .ghost()
                                .label(tr(locale, Text::MenuCancel))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("rename-ok")
                                .primary()
                                .label(tr(locale, Text::MenuRename))
                                .on_click(submit),
                        ),
                )
        });
    }

    /// 移动目标对话框：列出工作区内的目录，点一个立即移动（一次点击 = 一次确认）。
    pub(crate) fn prompt_move(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let targets = self.move_targets_for(Some(&path));
        if targets.is_empty() {
            self.message = Some(tr(locale, Text::MoveEmpty).to_owned());
            cx.notify();
            return;
        }
        let labels: Vec<(PathBuf, String)> = targets
            .iter()
            .map(|dir| (dir.clone(), self.display_dir(dir)))
            .collect();
        let weak = cx.weak_entity();
        let (hover, _) = hover_fills(cx);
        let tone = Tone::new(hover, ink2(cx), muted(cx));
        window.open_dialog(cx, move |dialog, _, _| {
            let mut list = v_flex()
                .id("move-targets")
                .gap(px(2.))
                .max_h(px(320.))
                .overflow_y_scrollbar();
            for (index, (dir, label)) in labels.iter().enumerate() {
                let item_weak = weak.clone();
                let dir = dir.clone();
                let path = path.clone();
                list = list.child(row(
                    SharedString::from(format!("move-target-{index}")),
                    Some(IconName::FolderOpen),
                    SharedString::from(label.clone()),
                    None,
                    false,
                    tone,
                    move |_, window, cx| {
                        window.close_dialog(cx);
                        item_weak
                            .update(cx, |this, cx| {
                                this.commit_move(path.clone(), dir.clone(), cx)
                            })
                            .ok();
                    },
                ));
            }
            dialog
                .title(tr(locale, Text::MenuMoveTo))
                .w(px(520.))
                .child(list)
                .footer(
                    DialogFooter::new().child(
                        Button::new("move-cancel")
                            .ghost()
                            .label(tr(locale, Text::MenuCancel))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }

    /// 删除确认：文件夹说明会连内容一起进回收站。
    pub(crate) fn prompt_delete(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let is_dir = path.is_dir();
        let description = if is_dir {
            fill(
                tr(locale, Text::DeleteFolderDescription),
                &[("name", &name)],
            )
        } else {
            fill(tr(locale, Text::DeleteDescription), &[("name", &name)])
        };
        let weak = cx.weak_entity();
        let dialog_path = path.clone();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let confirm_weak = weak.clone();
            let confirm_path = dialog_path.clone();
            alert
                .title(tr(locale, Text::MenuDelete))
                .description(description.clone())
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("delete-cancel")
                                .ghost()
                                .label(tr(locale, Text::MenuCancel))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("delete-ok")
                                .danger()
                                .label(tr(locale, Text::DeleteConfirm))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    confirm_weak
                                        .update(cx, |this, cx| {
                                            this.perform_delete(confirm_path.clone(), window, cx)
                                        })
                                        .ok();
                                }),
                        ),
                )
        });
    }
}

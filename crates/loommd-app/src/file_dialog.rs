//! 文件对话框：打开文件、另存为、导出到指定路径。
//!
//! 三个动作都走平台原生对话框（gpui-pre 的 `prompt_for_paths` / `prompt_for_new_path`）；
//! Windows 的保存对话框自带覆盖确认，应用不再弹第二个确认框。写盘仍走
//! [`crate::save::write_document`]（原子写：临时文件 → fsync → rename）。

use std::path::{Path, PathBuf};

use gpui_kit::actions;
use gpui_kit::gpui::{Context, PathPromptOptions, Window};
use loommd_i18n::{Text, fill, tr};
use loommd_translate::{cache_path, export_path, export_translation};

use crate::app::App;
use crate::document::Document;
use crate::save::write_document;

actions!([OpenFile, SaveAs, ExportTo]);

impl App {
    /// 「打开文件」：选一个文件，先确认未保存改动，再切换到它。
    pub(crate) fn prompt_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr(self.locale, Text::OpenFilePrompt).into()),
        });
        let view = cx.entity();
        cx.spawn_in(window, async move |_, window| {
            // 三层 Result：接收失败 → 平台错误 → 用户取消（None）。
            let paths = receiver.await.ok()?.ok()??;
            let path = paths.into_iter().next()?;
            window
                .update(|window, cx| {
                    view.update(cx, |this, cx| {
                        // 与命令行打开一致：父目录进工作区，侧栏才看得到这篇文档。
                        if let Some(parent) = path.parent() {
                            this.add_workspace_path(parent.to_path_buf(), cx);
                        }
                        this.open_document(path, window, cx);
                    })
                })
                .ok()
        })
        .detach();
    }

    /// 「另存为」：选新路径，把编辑器当前内容写过去，当前文档切到新路径。
    pub(crate) fn prompt_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.document_path.clone() else {
            return;
        };
        let directory = current.parent().map(Path::to_path_buf).unwrap_or_default();
        let suggested = current
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("untitled.md")
            .to_owned();
        let receiver = cx.prompt_for_new_path(&directory, Some(&suggested));
        let view = cx.entity();
        cx.spawn_in(window, async move |_, window| {
            let path = receiver.await.ok()?.ok()??;
            window
                .update(|_, cx| {
                    view.update(cx, |this, cx| this.save_as(path, cx));
                })
                .ok()
        })
        .detach();
    }

    /// 「导出到」：选路径写译文；默认名是 `<文档名>.zh.md`。
    pub(crate) fn prompt_export_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document_path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let default = export_path(&document_path);
        let directory = default.parent().map(Path::to_path_buf).unwrap_or_default();
        let suggested = default
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("translation.zh.md")
            .to_owned();
        let receiver = cx.prompt_for_new_path(&directory, Some(&suggested));
        let view = cx.entity();
        cx.spawn_in(window, async move |_, window| {
            let path = receiver.await.ok()?.ok()??;
            window
                .update(|_, cx| {
                    view.update(cx, |this, cx| this.export_to(path, cx));
                })
                .ok()
        })
        .detach();
    }

    /// 另存为的落点：写新文件后把路径 / 标题 / 基线 / 缓存全部切过去。
    fn save_as(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path = with_md_extension(path);
        // 与保存一样取编辑器当前值，避开预览同步的 200ms 防抖。
        let text = self.editor_state.read(cx).value().to_string();
        self.apply_source(text.clone(), cx);
        let locale = self.locale;
        match write_document(&path, &text) {
            Ok(()) => {
                self.document = Document::Loaded {
                    name: path.display().to_string(),
                    text: text.clone(),
                };
                self.document_path = Some(path.clone());
                self.saved_text = text;
                self.dirty = false;
                // 译文缓存迁到新文档路径；失败只提示，不回滚已经写好的原文。
                let cache_file = cache_path(&path);
                let cache_error = self
                    .cache
                    .save(&cache_file)
                    .err()
                    .map(|error| error.to_string());
                self.cache_file = Some(cache_file);
                self.remember_document(&path, cx);
                if let Some(parent) = path.parent() {
                    self.add_workspace_path(parent.to_path_buf(), cx);
                }
                self.message = Some(match cache_error {
                    Some(error) => fill(tr(locale, Text::CacheWriteFailed), &[("error", &error)]),
                    None => tr(locale, Text::Saved).to_owned(),
                });
                cx.notify();
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::SaveFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    /// 导出到指定路径的落点。
    fn export_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path = with_md_extension(path);
        let text = export_translation(&self.source, &self.units, &self.cache, self.locale);
        let locale = self.locale;
        self.message = Some(match write_document(&path, &text) {
            Ok(()) => fill(
                tr(locale, Text::Exported),
                &[("path", &path.display().to_string())],
            ),
            Err(error) => fill(
                tr(locale, Text::ExportFailed),
                &[("error", &error.to_string())],
            ),
        });
        cx.notify();
    }
}

/// 保存对话框不限制扩展名：用户没写扩展名时补 `.md`，已有扩展名原样保留。
fn with_md_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.with_extension("md")
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_md_extension_only_when_missing() {
        assert_eq!(
            with_md_extension(PathBuf::from("a/b/note")),
            PathBuf::from("a/b/note.md")
        );
        assert_eq!(
            with_md_extension(PathBuf::from("a/b/note.md")),
            PathBuf::from("a/b/note.md")
        );
        assert_eq!(
            with_md_extension(PathBuf::from("a/b/note.markdown")),
            PathBuf::from("a/b/note.markdown")
        );
    }
}

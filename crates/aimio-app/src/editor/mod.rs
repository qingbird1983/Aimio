//! 编辑器侧功能：源码编辑器（模型/排版/着色/自绘视图）、选区命令与查找替换。

use std::ops::Range;

pub(crate) mod commands;
pub(crate) mod editor_commands;
pub(crate) mod find_replace;
pub(crate) mod layout;
pub(crate) mod model;
pub(crate) mod view;

use aimio_markdown::document::{EditKind, SourceSelection};

use crate::app::App;
use model::Join;

impl App {
    /// 从统一文本真源刷新 dirty（旧 `app.text.text()` 快照已删除）。
    pub(crate) fn sync_editor_snapshot(&mut self) {
        self.dirty = self.text.is_dirty_vs(&self.saved_text);
    }

    /// undo/redo 后按前后文本最小差异平移固定标记区间（`TextDoc` 不暴露撤销内部补丁）。
    pub(crate) fn shift_pins_after(&mut self, before: &str) {
        let after = self.text.text();
        if before != after {
            let (start, old_end, new_end) = aimio_editor::diff_bounds(before, after);
            self.display.shift_edits(start..old_end, new_end - start);
        }
    }

    /// 装载/替换整篇源码文本（外部切换、重载）：清历史、选区回文首。
    pub(crate) fn set_source_text(&mut self, text: impl Into<String>) {
        self.text.reset(text);
        self.sync_editor_snapshot();
    }

    fn join_kind(join: Join) -> EditKind {
        match join {
            Join::Typing => EditKind::Typing,
            Join::Deleting => EditKind::Deleting,
            Join::Never => EditKind::Paste,
        }
    }

    /// 源码编辑器统一替换入口：成功则按内容比对刷新 dirty（原文仅保存写回）。
    pub(crate) fn editor_replace(&mut self, range: Range<usize>, with: &str, join: Join) -> bool {
        let start = aimio_editor::clamp_pos(self.text.text(), range.start);
        let selection_after = SourceSelection::caret(start + with.len());
        let shifts = (range.clone(), with.len());
        let edit = aimio_editor::TextEdit::new(range, with, selection_after, Self::join_kind(join));
        let changed = self.text.apply(edit);
        if changed {
            self.display.shift_edits(shifts.0, shifts.1);
            self.sync_editor_snapshot();
        }
        changed
    }

    /// 一组互不重叠替换作为单步撤销提交。
    pub(crate) fn editor_replace_batch(
        &mut self,
        edits: Vec<(Range<usize>, String)>,
        selection_after: SourceSelection,
        kind: EditKind,
    ) -> bool {
        let mut shifts: Vec<(Range<usize>, usize)> = edits
            .iter()
            .map(|(range, with)| (range.clone(), with.len()))
            .collect();
        let changed = self.text.apply_batch(edits, selection_after, kind);
        if changed {
            // 按原始范围升序用累计 delta 换算到「前几次编辑后」的坐标再平移 pin（审计 47·11）。
            shifts.sort_by_key(|(range, _)| range.start);
            let mut delta: isize = 0;
            for (range, inserted) in shifts {
                let shift = |value: usize| -> usize {
                    if delta >= 0 {
                        value.saturating_add(delta as usize)
                    } else {
                        value.saturating_sub(delta.unsigned_abs())
                    }
                };
                let mapped = shift(range.start)..shift(range.end);
                self.display.shift_edits(mapped, inserted);
                delta += inserted as isize - range.len() as isize;
            }
            self.sync_editor_snapshot();
        }
        changed
    }

    /// 外部整篇替换为 `text` 并同步会话（任务勾选/链接改写等非编辑页路径）。
    pub(crate) fn replace_source_external(&mut self, text: impl Into<String>) {
        self.text.invalidate(text);
        self.rich_editor.clear();
        self.sync_editor_snapshot();
        self.editor_mutated = true;
    }

    /// 源码页 Tab/Shift+Tab：按当前选区缩进/反缩进，单步撤销。
    pub(crate) fn indent_source(&mut self, outdent: bool) -> bool {
        let selection = self.text.selection();
        let range = selection.range();
        let line_index = self.text.line_index().clone();
        let text = self.text.text();
        let first = line_index.line_of(range.start);
        let mut last = line_index.line_of(range.end);
        if !range.is_empty() && last > first && range.end == line_index.start_of(last) {
            last -= 1;
        }
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        if outdent {
            for line in first..=last {
                let line_range = line_index.line_range(line);
                let line_text = &text[line_range.clone()];
                let remove = if line_text.starts_with('\t') {
                    1
                } else {
                    line_text.bytes().take_while(|&b| b == b' ').count().min(4)
                };
                if remove > 0 {
                    edits.push((line_range.start..line_range.start + remove, String::new()));
                }
            }
            if edits.is_empty() {
                return false;
            }
            let shift = |pos: usize| -> usize {
                let mut removed = 0usize;
                for (range, _) in &edits {
                    if pos >= range.end {
                        removed += range.end - range.start;
                    } else if pos > range.start {
                        removed += pos - range.start;
                        break;
                    } else {
                        break;
                    }
                }
                pos.saturating_sub(removed)
            };
            let selection_after = if range.is_empty() {
                let at = shift(selection.caret);
                SourceSelection::caret(at)
            } else {
                map_selection(selection, shift)
            };
            self.editor_replace_batch(edits, selection_after, EditKind::Other)
        } else {
            if range.is_empty() {
                let caret = selection.caret;
                let selection_after = SourceSelection::caret(caret + aimio_editor::INDENT.len());
                return self.editor_replace_batch(
                    vec![(caret..caret, aimio_editor::INDENT.to_owned())],
                    selection_after,
                    EditKind::Other,
                );
            }
            for line in first..=last {
                let line_range = line_index.line_range(line);
                if !line_range.is_empty() {
                    edits.push((
                        line_range.start..line_range.start,
                        aimio_editor::INDENT.to_owned(),
                    ));
                }
            }
            if edits.is_empty() {
                return false;
            }
            let shift = |pos: usize| -> usize {
                let added: usize = edits
                    .iter()
                    .filter(|(range, _)| range.start < pos)
                    .map(|(_, insert)| insert.len())
                    .sum();
                pos + added
            };
            let selection_after = map_selection(selection, shift);
            self.editor_replace_batch(edits, selection_after, EditKind::Other)
        }
    }
}

fn map_selection(selection: SourceSelection, shift: impl Fn(usize) -> usize) -> SourceSelection {
    SourceSelection::new(shift(selection.anchor), shift(selection.caret))
}

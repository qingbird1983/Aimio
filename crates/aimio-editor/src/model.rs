//! 源码编辑器视图侧模型（纯逻辑，无 UI 依赖）：行索引、边界/按词导航、视图状态与高亮缓存。
//!
//! 文本真源与撤销历史归 [`crate::TextDoc`]；本模块只保留源码编辑器/只读查看器视图需要的
//! 状态（高亮、排版缓存、焦点/拖选/跟随标志）与纯函数导航（审计 47·13）。

use std::ops::Range;

use crate::highlight::Highlights;
use crate::layout::Layout;

/// Tab / Shift+Tab 的缩进单位（4 空格；所有者 grilling 定）。
pub const INDENT: &str = "    ";

pub fn clamp_pos(text: &str, pos: usize) -> usize {
    let mut pos = pos.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// 逻辑行偏移表：`starts[i]` = 第 i 行起始字节；末尾空行也占一行（`"a\n"` 有 2 行）。
/// `ends[i]` = 第 i 行内容结束（不含 `\n` 或 `\r\n` 换行符，CRLF 的 `\r` 留在行外）。
#[derive(Debug, Clone)]
pub struct LineIndex {
    starts: Vec<usize>,
    ends: Vec<usize>,
    len: usize,
}

impl Default for LineIndex {
    fn default() -> Self {
        Self {
            starts: vec![0],
            ends: vec![0],
            len: 0,
        }
    }
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut starts = vec![0];
        let mut ends = Vec::new();
        for (at, &byte) in bytes.iter().enumerate() {
            if byte == b'\n' {
                let end = if at > 0 && bytes[at - 1] == b'\r' {
                    at - 1
                } else {
                    at
                };
                ends.push(end.max(*starts.last().unwrap_or(&0)));
                starts.push(at + 1);
            }
        }
        ends.push(text.len().max(*starts.last().unwrap_or(&0)));
        Self {
            starts,
            ends,
            len: text.len(),
        }
    }
    pub fn count(&self) -> usize {
        self.starts.len().max(1)
    }
    pub fn start_of(&self, line: usize) -> usize {
        self.starts
            .get(line)
            .copied()
            .unwrap_or(self.len)
            .min(self.len)
    }
    pub fn line_of(&self, pos: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= pos)
            .saturating_sub(1)
    }
    /// 逻辑行范围（不含换行符；CRLF 的 `\r` 与 `\n` 都不属于行内容）。
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let start = self.start_of(line);
        let end = self
            .ends
            .get(line)
            .copied()
            .unwrap_or(self.len)
            .min(self.len)
            .max(start);
        start..end
    }
}

/// 一次编辑的合并类别（`TextDoc` 历史分组用；源码编辑器写 `TextEdit` 时传入）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    Typing,
    Deleting,
    Never,
}

/// 源码查找替换产生的文本补丁（`replacement_edits` 输出；`after` 为替换文本）。
#[derive(Debug, Clone)]
pub struct TextPatch {
    /// 编辑前文本中的起始字节。
    pub start: usize,
    pub before: String,
    pub after: String,
}

/// 源码编辑器视图状态（不含文本/选区/历史：那些归 `TextDoc`）。
#[derive(Default)]
pub struct EditorState {
    pub focused: bool,
    pub readonly: bool,
    pub dragging: bool,
    pub drag_anchor: Option<usize>,
    /// 上下移动保留的目标列 x（相对文本列起点）；其它光标操作清空。
    pub preferred_x: Option<f32>,
    pub scroll_top: bool,
    /// 下一帧把光标滚入视口（输入/移动后置位；滚轮滚动不置位，避免打架）。
    pub follow: bool,
    /// 下一帧把键盘焦点还给源码编辑区（查找条关闭回焦用）。
    pub refocus: bool,
    /// 回焦时记下的滚动偏移：程序回焦会让 cpui 把画布滚入视口，下一帧按此偏移恢复。
    pub refocus_scroll: Option<f32>,
    pub layout: Option<Layout>,
    pub highlights: Highlights,
    /// 词法语言（名称或扩展名；空 = Markdown 源码）。只读查看器打开代码/文本时设置。
    pub highlight_language: String,
}

impl EditorState {
    /// 视图侧高亮同步：文本、行索引与 revision 均来自唯一 `TextDoc`。
    pub fn sync_text(&mut self, doc: &crate::text_doc::TextDoc) {
        let language = if self.highlight_language.is_empty() {
            "markdown"
        } else {
            self.highlight_language.as_str()
        };
        self.highlights
            .sync_for(doc.text(), doc.line_index(), doc.revision(), language);
    }

    /// 设置词法语言（如 `"rs"` / `"text"` / `"markdown"`）；变化时清掉旧高亮缓存。
    pub fn set_highlight_language(&mut self, language: &str) {
        if self.highlight_language != language {
            self.highlight_language = language.to_owned();
            self.highlights.reset();
        }
    }

    /// 取消「首帧滚动归零」标记：布局切换按显式预置偏移进入源码页时调用。
    pub fn pin_scroll(&mut self) {
        self.scroll_top = false;
    }

    /// 切文档/清文档：清掉排版与高亮缓存及临时交互态（文本与选区由 `TextDoc` 重置）。
    pub fn reset(&mut self) {
        self.layout = None;
        self.highlights.reset();
        self.focused = false;
        self.dragging = false;
        self.drag_anchor = None;
        self.preferred_x = None;
    }
}

/// 前后字符边界（按 Unicode 标量边界；不额外拆/合组合字符簇）。
/// CRLF 视作一个换行单元：前进/后退都跳过整对 `\r\n`，不落在二者之间（审计 45·6）。
pub fn prev_boundary(text: &str, pos: usize) -> usize {
    let pos = clamp_pos(text, pos);
    if pos == 0 {
        return 0;
    }
    let mut prev = pos - 1;
    while prev > 0 && !text.is_char_boundary(prev) {
        prev -= 1;
    }
    let bytes = text.as_bytes();
    if bytes.get(prev) == Some(&b'\n') && prev > 0 && bytes[prev - 1] == b'\r' {
        prev -= 1;
    }
    prev
}

/// 文本换行风格：含 CRLF 即沿用 CRLF，否则 LF（源码编辑器插入新行/粘贴跟随文件）。
pub fn preferred_newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

pub use crate::word_nav::{next_boundary, word_left, word_right};

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;

//! 行内文本/样式 runs 与行内对象模型（Phase-10 §4.1）。

use std::ops::Range;

/// 文档内稳定块 ID（编辑/缓存/选区/撤销引用；重导入重置）。
pub type BlockId = u64;

/// 行内对象占位字符（原子，选区/光标不穿过内部）。
pub const OBJECT_CHAR: char = '\u{FFFC}';

/// 文档换行风格（从原文探测，序列化沿用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }

    /// 从原文探测：出现任意 CRLF 即按 CRLF 处理。
    pub fn detect(source: &str) -> Self {
        if source.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }
}

/// 链接/引用式链接目标。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LinkTarget {
    Inline {
        url: String,
        title: Option<String>,
    },
    Ref {
        identifier: String,
        label: Option<String>,
    },
}

/// 行内原子对象（占 `U+FFFC` 一个字符）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum InlineObject {
    Math(String),
    Image {
        url: String,
        alt: String,
        title: Option<String>,
    },
    ImageRef {
        identifier: String,
        label: Option<String>,
        alt: String,
    },
    FootnoteRef {
        identifier: String,
        label: Option<String>,
    },
    RawHtml {
        raw: String,
    },
    Break {
        hard: bool,
    },
}

impl InlineObject {
    pub fn is_break(&self) -> bool {
        matches!(self, Self::Break { .. })
    }

    /// 链接是否可以包住该行内对象（换行跨越链接边界不序列化）。
    pub fn allows_link(&self) -> bool {
        !self.is_break()
    }
}

/// 行内样式位标志 + 链接 + 原子对象元数据。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub delete: bool,
    pub highlight: bool,
    pub code: bool,
    /// 下标样式位（方言 `~x~`；Q-241·T6）。
    pub sub: bool,
    /// 上标样式位（方言 `^x^`；Q-241·T6）。
    pub sup: bool,
    pub link: Option<LinkTarget>,
    pub inline: Option<InlineObject>,
}

impl Marks {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// 文本样式位（行内对象 run 不允许携带这些位）。
    pub fn has_text_style(&self) -> bool {
        self.bold
            || self.italic
            || self.delete
            || self.highlight
            || self.code
            || self.sub
            || self.sup
    }

    /// 只保留文本样式位（丢弃链接与行内对象元数据）。
    pub fn text_style(&self) -> Marks {
        Marks {
            bold: self.bold,
            italic: self.italic,
            delete: self.delete,
            highlight: self.highlight,
            code: self.code,
            sub: self.sub,
            sup: self.sup,
            link: None,
            inline: None,
        }
    }
}

/// 覆盖文本字节范围的样式段；相邻同 marks 已合并，runs 连续无空洞。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    pub range: Range<usize>,
    pub marks: Marks,
}

/// 块自身文本：扁平 `text` + 样式 runs。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RichText {
    pub text: String,
    pub runs: Vec<Run>,
}

impl RichText {
    pub fn plain(text: impl Into<String>) -> Self {
        let text = text.into();
        let mut rich = Self::default();
        rich.push(&text, Marks::default());
        rich
    }

    /// 追加一段文本与样式；与上一 run 同 marks 且连续时合并。
    pub fn push(&mut self, text: &str, marks: Marks) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        if let Some(last) = self.runs.last_mut()
            && last.marks == marks
            && last.range.end == start
            && marks.inline.is_none()
        {
            last.range.end = end;
        } else {
            self.runs.push(Run {
                range: start..end,
                marks,
            });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// 按字节偏移查找所在 run 的 marks；落在字符边界外按最近 run 处理。
    pub fn marks_at(&self, offset: usize) -> Marks {
        self.runs
            .iter()
            .find(|run| run.range.contains(&offset))
            .or_else(|| self.runs.last())
            .map(|run| run.marks.clone())
            .unwrap_or_default()
    }

    /// 在 `offset` 处切分所在 run（`offset` 须在字符边界且在 text 范围内）。
    fn split_run_at(&mut self, offset: usize) {
        let Some(index) = self
            .runs
            .iter()
            .position(|run| run.range.start < offset && offset < run.range.end)
        else {
            return;
        };
        let marks = self.runs[index].marks.clone();
        let range = self.runs[index].range.clone();
        self.runs[index].range = range.start..offset;
        self.runs.insert(
            index + 1,
            Run {
                range: offset..range.end,
                marks,
            },
        );
    }

    /// 合并相邻同 marks 的 runs、去掉空 run、按偏移排序。
    fn normalize_runs(&mut self) {
        if self.text.is_empty() {
            self.runs.clear();
            return;
        }
        self.runs.retain(|run| run.range.start < run.range.end);
        self.runs.sort_by_key(|run| run.range.start);
        let mut merged: Vec<Run> = Vec::with_capacity(self.runs.len());
        for run in self.runs.drain(..) {
            if let Some(last) = merged.last_mut()
                && last.marks == run.marks
                && last.range.end == run.range.start
                && run.marks.inline.is_none()
            {
                last.range.end = run.range.end;
            } else {
                merged.push(run);
            }
        }
        self.runs = merged;
    }

    /// 在字符边界 `offset` 插入文本与样式。
    pub fn insert_text(&mut self, offset: usize, text: &str, marks: Marks) {
        if text.is_empty() {
            return;
        }
        debug_assert!(offset <= self.text.len() && self.text.is_char_boundary(offset));
        self.split_run_at(offset);
        let delta = text.len() as isize;
        for run in &mut self.runs {
            if run.range.start >= offset {
                run.range.start = (run.range.start as isize + delta) as usize;
                run.range.end = (run.range.end as isize + delta) as usize;
            }
        }
        self.text.insert_str(offset, text);
        self.runs.push(Run {
            range: offset..offset + text.len(),
            marks,
        });
        self.normalize_runs();
    }

    /// 删除字节范围（边界已由调用方校验）；跨 run 时按 run 保留余下样式。
    pub fn delete_range(&mut self, range: Range<usize>) {
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len()).max(start);
        if start >= end {
            return;
        }
        self.split_run_at(start);
        self.split_run_at(end);
        let removed = end - start;
        self.text.replace_range(start..end, "");
        self.runs
            .retain(|run| run.range.end <= start || run.range.start >= end);
        for run in &mut self.runs {
            if run.range.start >= end {
                run.range.start -= removed;
                run.range.end -= removed;
            }
        }
        self.normalize_runs();
    }

    /// 用文本与 marks 替换范围。
    pub fn replace_range(&mut self, range: Range<usize>, text: &str, marks: Marks) {
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len()).max(start);
        self.delete_range(start..end);
        self.insert_text(start, text, marks);
    }

    /// 对与范围相交的全部 runs 应用 marks 修改（范围边界自动切分 run）。
    pub fn edit_marks(&mut self, range: Range<usize>, mut update: impl FnMut(&mut Marks)) {
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len()).max(start);
        if start >= end {
            return;
        }
        self.split_run_at(start);
        self.split_run_at(end);
        for run in &mut self.runs {
            if run.range.start >= start && run.range.end <= end {
                update(&mut run.marks);
            }
        }
        self.normalize_runs();
    }

    /// 对与范围相交的文本 runs（跳过行内对象 run）应用 marks 修改；边界自动切分 run。
    pub fn edit_text_marks(&mut self, range: Range<usize>, mut update: impl FnMut(&mut Marks)) {
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len()).max(start);
        if start >= end {
            return;
        }
        self.split_run_at(start);
        self.split_run_at(end);
        for run in &mut self.runs {
            if run.range.start >= start && run.range.end <= end && run.marks.inline.is_none() {
                update(&mut run.marks);
            }
        }
        self.normalize_runs();
    }

    /// 在字符边界 `at` 切分：保留前半，返回后半（样式 runs 同步切开）。
    pub fn split_off(&mut self, at: usize) -> RichText {
        debug_assert!(at <= self.text.len() && self.text.is_char_boundary(at));
        let tail_text = self.text.split_off(at);
        let mut head = Vec::new();
        let mut tail = Vec::new();
        for run in self.runs.drain(..) {
            if run.range.start < at {
                let end = run.range.end.min(at);
                if run.range.start < end {
                    head.push(Run {
                        range: run.range.start..end,
                        marks: run.marks.clone(),
                    });
                }
            }
            if run.range.end > at {
                let start = run.range.start.max(at);
                if start < run.range.end {
                    tail.push(Run {
                        range: start - at..run.range.end - at,
                        marks: run.marks,
                    });
                }
            }
        }
        self.runs = head;
        self.normalize_runs();
        let mut tail_rich = RichText {
            text: tail_text,
            runs: tail,
        };
        tail_rich.normalize_runs();
        tail_rich
    }

    /// 追加另一段富文本（文本与 runs 偏移平移后合并，相邻同 marks 合并）。
    pub fn append(&mut self, other: RichText) {
        if other.text.is_empty() {
            return;
        }
        let base = self.text.len();
        self.text.push_str(&other.text);
        for run in other.runs {
            self.runs.push(Run {
                range: base + run.range.start..base + run.range.end,
                marks: run.marks,
            });
        }
        self.normalize_runs();
    }

    /// 截断到字节偏移 `at`（只保留前缀，`at` 须在字符边界）。
    pub fn truncate(&mut self, at: usize) {
        debug_assert!(at <= self.text.len() && self.text.is_char_boundary(at));
        let _ = self.split_off(at);
    }

    /// 去掉块首/块尾的换行对象（`InlineObject::Break`）：段落边界处的硬换行在
    /// Markdown 中没有表示，编辑/拆分产生时归一化以保证导出可重导入。
    pub(crate) fn trim_edge_breaks(&mut self) {
        loop {
            let Some(first) = self.runs.first() else {
                return;
            };
            if first.range.start == 0
                && first
                    .marks
                    .inline
                    .as_ref()
                    .is_some_and(InlineObject::is_break)
            {
                let range = first.range.clone();
                self.delete_range(range);
            } else {
                break;
            }
        }
        loop {
            let Some(last) = self.runs.last() else {
                return;
            };
            if last.range.end == self.text.len()
                && last
                    .marks
                    .inline
                    .as_ref()
                    .is_some_and(InlineObject::is_break)
            {
                let range = last.range.clone();
                self.delete_range(range);
            } else {
                break;
            }
        }
    }
}

//! 富文档模型（Phase-10 设计稿 §4.1）。
//!
//! 顶层块按原文顺序排列，块内文本是扁平 `String` + 覆盖字节范围的 `Marks` runs；
//! 行内对象（公式/图片/脚注/内联 HTML/换行）占一个 `U+FFFC` 字符（quiet-md 同口径）。
//! 所有偏移均为 UTF-8 字节。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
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

/// 行内样式位标志 + 链接 + 原子对象元数据。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub delete: bool,
    pub highlight: bool,
    pub code: bool,
    pub link: Option<LinkTarget>,
    pub inline: Option<InlineObject>,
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
}

/// 指向文档内某个位置的模型偏移。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DocPos {
    pub block: BlockId,
    pub path: PlacePath,
    /// 块自身文本（或目标子位置文本）内的字节偏移。
    pub offset: usize,
}

/// 块内子位置：块自身文本，或子块序号路径（顺序由文档序定义）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PlacePath {
    Text,
    Child(u32),
}

/// Callout 头信息（原样保留，首期不修改类型/标题）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CalloutHead {
    /// 首行原文（已去引用前缀），如 `[!NOTE] 标题`。
    pub raw: String,
}

/// 表格列对齐（模型自有，与 aimio-md 对齐语义一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    None,
    Left,
    Right,
    Center,
}

/// 块种类。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Paragraph,
    Heading {
        level: u8,
    },
    Blockquote {
        callout: Option<CalloutHead>,
    },
    List {
        ordered: bool,
        start: Option<u32>,
    },
    ListItem {
        checked: Option<bool>,
    },
    CodeBlock {
        lang: Option<String>,
    },
    Table {
        align: Vec<Align>,
        header: Vec<RichText>,
        rows: Vec<Vec<RichText>>,
    },
    MathBlock {
        tex: String,
    },
    HtmlBlock {
        raw: String,
    },
    ThematicBreak,
    FootnoteDefinition {
        identifier: String,
        label: Option<String>,
    },
    Frontmatter {
        raw: String,
    },
    Definition {
        raw: String,
    },
    Raw {
        raw: String,
    },
}

/// 顶层/嵌套块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    /// 块自身文本（段落/标题/代码文本/表格单元格由 kind 携带；容器可空）。
    pub text: RichText,
    /// 嵌套子块（列表项/引用/脚注正文）。
    pub children: Vec<Block>,
    /// 顶层块在原文 `source` 中的字节范围（嵌套/重解析块为相对范围或空）。
    pub source: Range<usize>,
    /// 导入时语义哈希（核对未改块）。
    pub origin_hash: u64,
}

impl Block {
    /// 构造一个块（id 与 source 由导入/文档分配；origin_hash 自动计算）。
    pub fn new(kind: BlockKind, text: RichText, children: Vec<Block>) -> Self {
        let mut block = Self {
            id: 0,
            kind,
            text,
            children,
            source: 0..0,
            origin_hash: 0,
        };
        block.origin_hash = semantic_hash(&block);
        block
    }
}

/// 富文档：顶层块 + 换行风格 + 文件投影快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichDoc {
    pub blocks: Vec<Block>,
    pub eol: Eol,
    /// 与 `App.editor` 同步的文件投影（源区间补丁的基准与导出结果）。
    pub source: String,
    next_id: BlockId,
}

impl RichDoc {
    pub(crate) fn new(blocks: Vec<Block>, source: String) -> Self {
        let max_id = blocks.iter().map(|block| block.id).max().unwrap_or(0);
        Self {
            blocks,
            eol: Eol::detect(&source),
            source,
            next_id: max_id + 1,
        }
    }

    pub(crate) fn alloc_id(&mut self) -> BlockId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// 整篇文档的语义哈希（不含 source/id/range）。
    pub fn semantic_hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.blocks.len().hash(&mut hasher);
        for block in &self.blocks {
            hash_block(block, &mut hasher);
        }
        hasher.finish()
    }
}

/// 块语义哈希：种类 + 文本 + 子块（不含 id/source/origin_hash）。
pub fn semantic_hash(block: &Block) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash_block(block, &mut hasher);
    hasher.finish()
}

fn hash_block(block: &Block, hasher: &mut DefaultHasher) {
    block.kind.hash(hasher);
    block.text.hash(hasher);
    block.children.len().hash(hasher);
    for child in &block.children {
        hash_block(child, hasher);
    }
}

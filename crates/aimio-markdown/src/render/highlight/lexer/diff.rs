// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
//! Unified diff（行结构语言）：整行按行首标记分类着色，无跨行状态、无词法递归。
//!
//! 分类与 GitHub diff 渲染对齐：`+` 行插入绿、`-` 行删除红、`@@` hunk 头琥珀、
//! `---`/`+++` 文件头与 `diff …`/`index …`/`\ No newline` 元信息行按注释灰；
//! 上下文行与空行不着色。

use super::{Lexer, LineState, TokenKind, starts_with};

impl Lexer<'_> {
    /// 按行首标记分类整行（diff 无跨行状态，恒返回 `Normal`）。
    pub(super) fn diff_line(&mut self) -> LineState {
        let n = self.chars.len();
        let kind = match self.chars.first().copied() {
            // `+++`/`---` 是文件头，单个 `+`/`-` 是增删行。
            Some('+') if self.chars.get(1) == Some(&'+') => TokenKind::Comment,
            Some('+') => TokenKind::Inserted,
            Some('-') if self.chars.get(1) == Some(&'-') => TokenKind::Comment,
            Some('-') => TokenKind::Deleted,
            Some('@') if self.chars.get(1) == Some(&'@') => TokenKind::Warning,
            Some('\\') if starts_with(self.chars, 0, "\\ No newline") => TokenKind::Comment,
            Some('d' | 'i') if self.meta_line() => TokenKind::Comment,
            _ => return LineState::Normal,
        };
        self.push(0, n, kind);
        LineState::Normal
    }

    /// git diff 元信息行（`diff --git …`、`index abc..def …`）。
    fn meta_line(&self) -> bool {
        starts_with(self.chars, 0, "diff ") || starts_with(self.chars, 0, "index ")
    }
}

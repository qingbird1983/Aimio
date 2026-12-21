//! 代码块编辑增量高亮（M3 性能回归）：新旧源码按行求公共前/后缀，复用未变行 token；
//! 只重算变化行并沿行状态向后传播，行首状态重新与旧行一致后复用剩余后缀。

use std::rc::Rc;

use super::{Language, LineState, Token, highlight_line};

/// 最近一次高亮结果（增量基线）：语言、原文、每行行首状态与每行 token。
pub(super) struct Recent {
    language: Option<&'static Language>,
    source: String,
    /// 行首状态，长度 = 行数 + 1（末项为整块结束状态）。
    states: Vec<LineState>,
    lines: Rc<Vec<Vec<Token>>>,
}

impl Recent {
    fn new(
        language: Option<&'static Language>,
        source: &str,
        states: Vec<LineState>,
        lines: Rc<Vec<Vec<Token>>>,
    ) -> Self {
        Self {
            language,
            source: source.to_owned(),
            states,
            lines,
        }
    }

    pub(super) fn lines(&self) -> &Rc<Vec<Vec<Token>>> {
        &self.lines
    }

    pub(super) fn matches(&self, language: Option<&'static Language>) -> bool {
        self.language.map(|language| language.id) == language.map(|language| language.id)
    }
}

fn full(language: Option<&'static Language>, source: &str) -> (Vec<Vec<Token>>, Vec<LineState>) {
    let count = source.split('\n').count();
    let mut states = Vec::with_capacity(count + 1);
    let mut lines = Vec::with_capacity(count);
    let mut state = LineState::Normal;
    states.push(state);
    for line in source.split('\n') {
        let (next, tokens) = highlight_line(language, line, state);
        state = next;
        states.push(state);
        lines.push(tokens);
    }
    (lines, states)
}

/// 用 `prev` 作增量基线计算 `source` 的逐行 token 与行首状态；语言变化/无基线走全量。
pub(super) fn update(
    prev: Option<&Recent>,
    language: Option<&'static Language>,
    source: &str,
) -> Recent {
    let Some(prev) = prev.filter(|prev| prev.matches(language)) else {
        let (lines, states) = full(language, source);
        return Recent::new(language, source, states, Rc::new(lines));
    };
    let new_lines: Vec<&str> = source.split('\n').collect();
    let old_lines: Vec<&str> = prev.source.split('\n').collect();
    let min_len = new_lines.len().min(old_lines.len());
    let mut prefix = 0;
    while prefix < min_len && new_lines[prefix] == old_lines[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < min_len - prefix
        && new_lines[new_lines.len() - 1 - suffix] == old_lines[old_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let mut lines: Vec<Vec<Token>> = Vec::with_capacity(new_lines.len());
    lines.extend(prev.lines[..prefix].iter().cloned());
    let mut states: Vec<LineState> = Vec::with_capacity(new_lines.len() + 1);
    states.extend_from_slice(&prev.states[..=prefix]);
    let mut state = prev.states[prefix];
    let new_mid_end = new_lines.len() - suffix;
    for line in &new_lines[prefix..new_mid_end] {
        let (next, tokens) = highlight_line(language, line, state);
        state = next;
        states.push(state);
        lines.push(tokens);
    }
    let mut old_index = old_lines.len() - suffix;
    let mut new_index = new_mid_end;
    while new_index < new_lines.len() {
        if state == prev.states[old_index] {
            lines.extend(prev.lines[old_index..].iter().cloned());
            states.extend_from_slice(&prev.states[old_index + 1..]);
            break;
        }
        let (next, tokens) = highlight_line(language, new_lines[new_index], state);
        state = next;
        states.push(state);
        lines.push(tokens);
        old_index += 1;
        new_index += 1;
    }
    Recent::new(language, source, states, Rc::new(lines))
}

#[cfg(test)]
mod tests {
    use super::super::{highlight_source, resolve_fence};
    use super::*;

    fn reference(language: Option<&'static Language>, source: &str) -> Vec<Vec<Token>> {
        highlight_source(language, source)
    }

    #[test]
    fn incremental_matches_full_highlight_across_edits() {
        let rust = resolve_fence("rust");
        let base = "fn main() {\n    let x = 1;\n    let y = 2;\n    println!(\"{}\", x + y);\n}\n";
        let cases = [
            // 同行编辑（状态不变，后缀复用）
            "fn main() {\n    let x = 12;\n    let y = 2;\n    println!(\"{}\", x + y);\n}\n",
            // 打开块注释：后续行状态传播变化
            "fn main() {\n    let x = 1;\n    /* let y = 2;\n    println!(\"{}\", x + y);\n}\n",
            // 增行（前缀 + 后缀重对齐）
            "fn main() {\n    let x = 1;\n    // added\n    let y = 2;\n    println!(\"{}\", x + y);\n}\n",
            // 删行
            "fn main() {\n    let x = 1;\n}\n",
        ];
        let mut recent = update(None, rust, base);
        let mut prev = base;
        for next in cases {
            let updated = update(Some(&recent), rust, next);
            assert_eq!(
                updated.lines().as_slice(),
                reference(rust, next).as_slice(),
                "incremental diverged for:\n{next}"
            );
            assert_eq!(
                updated.states,
                update(None, rust, next).states,
                "states diverged for:\n{next}"
            );
            recent = updated;
            prev = next;
        }
        // 语言变化/未识别语言走全量并与参考一致。
        for language in [None, resolve_fence("python")] {
            let text = match language {
                Some(_) => "def f():\n    return 1\n",
                None => prev,
            };
            let updated = update(Some(&recent), language, text);
            assert_eq!(
                updated.lines().as_slice(),
                reference(language, text).as_slice()
            );
        }
    }
}

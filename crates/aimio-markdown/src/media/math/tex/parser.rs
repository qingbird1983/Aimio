//! TeX 递归下降解析器主循环：分组、上下标、环境单元格、参数与括号。
//!
//! Adapted from plinth-markdown/src/math.rs (Apache-2.0, see licenses/plinth/).

use super::table::lookup;
use super::{Class, Font, MAX_DEPTH, Node, grid, symbol};

mod command;

/// 显式解析（不展开宏；宏表已裁剪）。
pub(crate) fn parse_raw(tex: &str) -> Node {
    let mut parser = Parser {
        chars: tex.chars().collect(),
        at: 0,
        right: String::new(),
        depth: 0,
    };
    let rows = parser.rows();
    match <[Vec<Node>; 1]>::try_from(rows) {
        Ok([row]) if row.len() == 1 => match row.into_iter().next() {
            // 只有一个节点（比如整个公式是一个环境）：不用再包一层。
            Some(Node::Row(mut nodes)) if nodes.len() == 1 => {
                nodes.pop().unwrap_or_else(Node::empty)
            }
            node => node.unwrap_or_else(Node::empty),
        },
        Ok([row]) => grid(vec![row], vec!['r', 'l']),
        Err(rows) => {
            let columns = rows.iter().any(|r| r.len() > 1);
            grid(rows, if columns { vec!['r', 'l'] } else { vec!['c'] })
        }
    }
}

/// 一串节点解析到哪里为止。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// 到 `}`。
    Brace,
    /// 到 `]`（根号的次数）。
    Bracket,
    /// 到 `\right`。
    Right,
    /// 到 `\end`、`&`、`\\`（环境里的一格）。
    Cell,
    /// 到 `}`、`&`、`\\`（`\substack` 里的几行）。
    CellBrace,
}

/// 一格（[`Stop::Cell`]）因为什么结束。
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// 到了要停的地方（或者结尾）。
    Done,
    /// `&`：下一格。
    Column,
    /// `\\`：下一行。
    Line,
}

pub(super) struct Parser {
    pub(super) chars: Vec<char>,
    pub(super) at: usize,
    /// 刚读到的 `\right` 后面的括号，`\left` 那边取走。
    pub(super) right: String,
    /// 当前的嵌套层数（层，见 [`MAX_DEPTH`]）。
    pub(super) depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// 一格一格、逐行读到 `\end` 或者结尾。末尾 `\\` 留下的空行不保留。
    fn rows(&mut self) -> Vec<Vec<Node>> {
        self.rows_stop(Stop::Cell)
    }

    /// 按停止记号 `stop` 读成几行几格。
    fn rows_stop(&mut self, stop: Stop) -> Vec<Vec<Node>> {
        let mut rows: Vec<Vec<Node>> = vec![Vec::new()];
        loop {
            let (cell, end) = self.row(stop);
            if let Some(row) = rows.last_mut() {
                row.push(cell);
            }
            match end {
                End::Column => {}
                End::Line => rows.push(Vec::new()),
                End::Done => break,
            }
        }
        if rows.len() > 1
            && rows
                .last()
                .is_some_and(|r| r.len() == 1 && r[0] == Node::empty())
        {
            rows.pop();
        }
        rows
    }

    /// 读一个命令名（`\` 已经读过）：一串字母，或者一个别的字。
    fn command(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        if self.at == start && self.at < self.chars.len() {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at].iter().collect();
        // `\operatorname*` 这类：星号算在名字里。
        if self.peek() == Some('*') && name.chars().all(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
            return name + "*";
        }
        name
    }

    /// 解析一串，到 `stop` 为止，并把结束的记号读掉。
    fn row(&mut self, stop: Stop) -> (Node, End) {
        if self.depth >= MAX_DEPTH {
            return (self.rest(), End::Done);
        }
        self.depth += 1;
        let row = self.nodes(stop);
        self.depth -= 1;
        row
    }

    /// 解析 [`Parser::row`] 的内容；调用方已经计入这一层嵌套。
    fn nodes(&mut self, stop: Stop) -> (Node, End) {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            self.skip_space();
            let Some(c) = self.peek() else {
                return (Node::Row(nodes), End::Done);
            };
            self.at += 1;
            match c {
                '}' if matches!(stop, Stop::Brace | Stop::CellBrace) => break,
                ']' if stop == Stop::Bracket => break,
                '&' if matches!(stop, Stop::Cell | Stop::CellBrace) => {
                    return (Node::Row(nodes), End::Column);
                }
                '{' => {
                    let (group, _) = self.row(Stop::Brace);
                    nodes.push(group);
                }
                '^' | '_' => {
                    let arg = self.argument();
                    attach(&mut nodes, c == '^', arg);
                }
                '\'' => {
                    let mut primes = String::from('′');
                    while self.peek() == Some('\'') {
                        self.at += 1;
                        primes.push('′');
                    }
                    let base = nodes.pop().unwrap_or_else(Node::empty);
                    // 连续上标链平铺进既有 Row（审计 43·3）：逐层包 Row 会让树深
                    // 随 `x''''…` 线性增长，排版递归与递归 Drop 都会栈溢出进程崩溃。
                    let node = match base {
                        Node::Row(mut items) => {
                            items.push(Node::Sym(primes, Class::Ord, Font::Roman));
                            Node::Row(items)
                        }
                        base => Node::Row(vec![base, Node::Sym(primes, Class::Ord, Font::Roman)]),
                    };
                    nodes.push(node);
                }
                '\\' => {
                    let name = self.command();
                    match name.as_str() {
                        "\\" if matches!(stop, Stop::Cell | Stop::CellBrace) => {
                            // `\\[2pt]` 这类行距：忽略。
                            if self.peek() == Some('[') {
                                self.skip_to(']');
                            }
                            return (Node::Row(nodes), End::Line);
                        }
                        "end" if stop == Stop::Cell => {
                            self.group_text();
                            return (Node::Row(nodes), End::Done);
                        }
                        "right" if stop == Stop::Right => {
                            self.right = self.delimiter();
                            return (Node::Row(nodes), End::Done);
                        }
                        "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => {
                            let (rest, end) = self.row(stop);
                            nodes.push(Node::Style(name == "displaystyle", Box::new(rest)));
                            return (Node::Row(nodes), end);
                        }
                        "color" => {
                            let color = self.group_text();
                            // `\color{red}{x}`，或 `\color{red}` 之后的全部内容。
                            self.skip_space();
                            if self.peek() == Some('{') {
                                let arg = self.argument();
                                nodes.push(Node::Color(color, Box::new(arg)));
                            } else {
                                let (rest, end) = self.row(stop);
                                nodes.push(Node::Color(color, Box::new(rest)));
                                return (Node::Row(nodes), end);
                            }
                        }
                        "limits" | "nolimits" => {
                            if let Some(Node::Op(_, _, limits)) = nodes.last_mut() {
                                *limits = Some(name == "limits");
                            }
                        }
                        _ => {
                            let node = self.command_node(&name);
                            nodes.push(node);
                        }
                    }
                }
                c => nodes.push(symbol(c)),
            }
        }
        (Node::Row(nodes), End::Done)
    }

    /// 嵌套超过 [`MAX_DEPTH`] 层时调用：剩余原文记为错误节点（整条公式回退）。
    fn rest(&mut self) -> Node {
        let text = self.chars[self.at..].iter().collect();
        self.at = self.chars.len();
        Node::Error(text)
    }

    /// 跳到 `close` 之后。
    fn skip_to(&mut self, close: char) {
        while let Some(c) = self.peek() {
            self.at += 1;
            if c == close {
                break;
            }
        }
    }

    /// `{…}` 里的原文（不解析）；不是 `{` 开头时取一个字。
    fn group_text(&mut self) -> String {
        self.skip_space();
        if self.peek() != Some('{') {
            return self
                .peek()
                .map(|c| {
                    self.at += 1;
                    c.to_string()
                })
                .unwrap_or_default();
        }
        self.at += 1;
        let start = self.at;
        let mut depth = 1;
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                '\\' => self.at += 1,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return self.chars[start..self.at - 1].iter().collect();
                    }
                }
                _ => {}
            }
        }
        self.chars[start..].iter().collect()
    }

    /// 一个参数：`{…}` 一组，或者一个符号、一个命令。
    fn argument(&mut self) -> Node {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Node::empty();
        };
        // 命令的参数也是命令（`\hat\hat x`）时不经过 `row`，因此在这里计入一层。
        if c == '\\' && self.depth >= MAX_DEPTH {
            return self.rest();
        }
        self.at += 1;
        match c {
            '{' => self.row(Stop::Brace).0,
            '\\' => {
                let name = self.command();
                self.depth += 1;
                let node = self.command_node(&name);
                self.depth -= 1;
                node
            }
            c => symbol(c),
        }
    }

    /// 可选参数 `[…]`。
    fn optional(&mut self) -> Option<Node> {
        self.skip_space();
        (self.peek() == Some('[')).then(|| {
            self.at += 1;
            self.row(Stop::Bracket).0
        })
    }

    /// `\left`、`\big` 后面的括号。
    fn delimiter(&mut self) -> String {
        self.skip_space();
        let Some(c) = self.peek() else {
            return String::new();
        };
        self.at += 1;
        if c != '\\' {
            return if c == '.' {
                String::new()
            } else {
                c.to_string()
            };
        }
        let name = self.command();
        match name.as_str() {
            "{" | "lbrace" => "{".into(),
            "}" | "rbrace" => "}".into(),
            "|" | "Vert" => "‖".into(),
            "vert" => "|".into(),
            "lparen" => "(".into(),
            "rparen" => ")".into(),
            "lbrack" => "[".into(),
            "rbrack" => "]".into(),
            "langle" => "⟨".into(),
            "rangle" => "⟩".into(),
            "lfloor" => "⌊".into(),
            "rfloor" => "⌋".into(),
            "lceil" => "⌈".into(),
            "rceil" => "⌉".into(),
            "backslash" => "\\".into(),
            _ => lookup(&name).map(|(s, _)| s.to_owned()).unwrap_or_default(),
        }
    }
}

/// 把 `arg` 接成前一个节点的上标（`sup`）或下标。
fn attach(nodes: &mut Vec<Node>, sup: bool, arg: Node) {
    let base = nodes.pop().unwrap_or_else(Node::empty);
    let node = match base {
        Node::Scripts(base, up, down) => {
            let (up, down) = if sup {
                (Some(merge(up, arg)), down)
            } else {
                (up, Some(merge(down, arg)))
            };
            Node::Scripts(base, up, down)
        }
        base => {
            let arg = Some(Box::new(arg));
            if sup {
                Node::Scripts(Box::new(base), arg, None)
            } else {
                Node::Scripts(Box::new(base), None, arg)
            }
        }
    };
    nodes.push(node);
}

fn merge(old: Option<Box<Node>>, new: Node) -> Box<Node> {
    // 连续上/下标链平铺进既有 Row（审计 43·3）：逐层包 Row 会让树深随
    // `x^^^^…` 线性增长，排版递归与递归 Drop 都会栈溢出进程崩溃
    //（MAX_DEPTH 只护 `{}` 嵌套入口，不覆盖上/下标链）。
    if let Some(mut boxed) = old {
        if let Node::Row(items) = &mut *boxed {
            items.push(new);
            return boxed;
        }
        return Box::new(Node::Row(vec![*boxed, new]));
    }
    Box::new(new)
}

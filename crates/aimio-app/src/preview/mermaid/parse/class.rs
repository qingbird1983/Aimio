//! Mermaid classDiagram 解析（类成员、关系类型、标签与多重性）。

use std::collections::HashMap;

use super::{MAX_EDGES, MAX_NODES, MermaidError, label};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Class {
    pub(crate) name: String,
    pub(crate) members: Vec<String>,
}

/// 关系两端的标记类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClassMarker {
    None,
    /// 开放箭头（关联/依赖）。
    Arrow,
    /// 空心三角（继承/实现）。
    Triangle,
    /// 实心菱形（组合）。
    FilledDiamond,
    /// 空心菱形（聚合）。
    HollowDiamond,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassRelation {
    /// 布局上层（父/拥有者/源）的类序号。
    pub(crate) from: usize,
    /// 布局下层（子/成员/目标）的类序号。
    pub(crate) to: usize,
    pub(crate) marker: ClassMarker,
    /// 标记是否画在 `from` 端（否则在 `to` 端）。
    pub(crate) marker_at_from: bool,
    pub(crate) dashed: bool,
    pub(crate) label: String,
    pub(crate) from_multiplicity: Option<String>,
    pub(crate) to_multiplicity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassDiagram {
    pub(crate) classes: Vec<Class>,
    pub(crate) relations: Vec<ClassRelation>,
}

pub(super) fn class_diagram(lines: &[&str]) -> Result<ClassDiagram, MermaidError> {
    let mut b = Builder {
        diagram: ClassDiagram {
            classes: Vec::new(),
            relations: Vec::new(),
        },
        ids: HashMap::new(),
        open: None,
    };
    for line in lines {
        b.line(line.trim());
        if b.diagram.classes.len() > MAX_NODES {
            return Err(MermaidError::TooManyNodes);
        }
        if b.diagram.relations.len() > MAX_EDGES {
            return Err(MermaidError::TooManyEdges);
        }
    }
    Ok(b.diagram)
}

struct Builder {
    diagram: ClassDiagram,
    ids: HashMap<String, usize>,
    open: Option<usize>,
}

impl Builder {
    fn line(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if line == "}" {
            self.open = None;
            return;
        }
        if let Some(rest) = line.strip_prefix("class").filter(|r| {
            r.starts_with(char::is_whitespace) || r.starts_with('{') || r.starts_with('~')
        }) {
            self.class_def(rest.trim());
            return;
        }
        if let Some(open) = self.open {
            self.members(open, line);
            return;
        }
        if is_ignored_keyword(line) {
            return;
        }
        if let Some(relation) = self.relation(line) {
            self.diagram.relations.push(relation);
            return;
        }
        if let Some((name, members)) = line.split_once(':') {
            let name = clean_name(name);
            if is_name(&name) {
                let idx = self.class_id(&name);
                self.members(idx, members);
            }
        }
    }

    fn class_def(&mut self, rest: &str) {
        let (head, inline) = match rest.split_once('{') {
            Some((head, tail)) => (head.trim(), Some(tail)),
            None => (rest, None),
        };
        let name = clean_name(head);
        if !is_name(&name) {
            return;
        }
        let idx = self.class_id(&name);
        if let Some(tail) = inline {
            let (content, closed) = match tail.rsplit_once('}') {
                Some((content, _)) => (content, true),
                None => (tail, false),
            };
            self.members(idx, content);
            if !closed {
                self.open = Some(idx);
            }
        }
    }

    fn class_id(&mut self, name: &str) -> usize {
        if let Some(&idx) = self.ids.get(name) {
            return idx;
        }
        let idx = self.diagram.classes.len();
        self.diagram.classes.push(Class {
            name: name.to_owned(),
            members: Vec::new(),
        });
        self.ids.insert(name.to_owned(), idx);
        idx
    }

    fn members(&mut self, idx: usize, text: &str) {
        // 成员数上限（审计 16·17）：`MAX_NODES` 只数类，64KB 源可把单个类塞进
        // ~3 万成员（3 万次 measure + 3 万 Text 绘制项）；超限截断。
        const MAX_MEMBERS: usize = 200;
        for part in text.split(';') {
            if self.diagram.classes[idx].members.len() >= MAX_MEMBERS {
                break;
            }
            let part = part.trim();
            if part.is_empty() || (part.starts_with("<<") && part.ends_with(">>")) {
                continue;
            }
            self.diagram.classes[idx].members.push(part.to_owned());
        }
    }

    fn relation(&mut self, line: &str) -> Option<ClassRelation> {
        let (head, label_text) = match line.split_once(':') {
            Some((head, rest)) => (head.trim(), label(rest)),
            None => (line.trim(), String::new()),
        };
        let tokens: Vec<&str> = head.split_whitespace().collect();
        let op_index = tokens.iter().position(|token| is_operator(token))?;
        if op_index == 0 || op_index + 1 >= tokens.len() {
            return None;
        }
        let left = parse_end(&tokens[..op_index], true)?;
        let right = parse_end(&tokens[op_index + 1..], false)?;
        let op = tokens[op_index];
        let (left_part, right_part, dashed) = split_operator(op)?;
        let left_marker = marker(left_part, true)?;
        let right_marker = marker(right_part, false)?;
        let (marker, at_left) = match (left_marker, right_marker) {
            (Some(marker), _) => (marker, true),
            (None, Some(marker)) => (marker, false),
            (None, None) => (ClassMarker::None, false),
        };
        // 三角/菱形所在端是上层（父/拥有者）；箭头端是下层（目标）。
        let (from, to, from_mult, to_mult, marker_at_from) = match marker {
            ClassMarker::Triangle | ClassMarker::FilledDiamond | ClassMarker::HollowDiamond => {
                if at_left {
                    (left.0, right.0, left.1, right.1, true)
                } else {
                    (right.0, left.0, right.1, left.1, true)
                }
            }
            ClassMarker::Arrow => {
                if at_left {
                    (right.0, left.0, right.1, left.1, false)
                } else {
                    (left.0, right.0, left.1, right.1, false)
                }
            }
            ClassMarker::None => (left.0, right.0, left.1, right.1, false),
        };
        let from_id = self.class_id(&from);
        let to_id = self.class_id(&to);
        Some(ClassRelation {
            from: from_id,
            to: to_id,
            marker,
            marker_at_from,
            dashed,
            label: label_text,
            from_multiplicity: from_mult,
            to_multiplicity: to_mult,
        })
    }
}

/// 去掉引号/反引号、`~泛型~` 与 `:::style` 后缀。
fn clean_name(raw: &str) -> String {
    let token = raw.split_whitespace().next().unwrap_or("");
    let token = token.split(":::").next().unwrap_or(token);
    let token = token.trim_matches('`').trim_matches('"');
    token.split('~').next().unwrap_or(token).trim().to_owned()
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
}

fn is_ignored_keyword(line: &str) -> bool {
    matches!(
        line.split_whitespace().next().unwrap_or(""),
        "direction"
            | "note"
            | "classDef"
            | "cssClass"
            | "style"
            | "link"
            | "click"
            | "callback"
            | "namespace"
    )
}

fn is_operator(token: &str) -> bool {
    (token.contains("--") || token.contains(".."))
        && token
            .chars()
            .all(|c| matches!(c, '<' | '>' | '|' | '*' | 'o' | '.' | '-'))
}

/// 关系一端的实体与可选多重性（左端实体在前，右端实体在后）。
fn parse_end(tokens: &[&str], left: bool) -> Option<(String, Option<String>)> {
    if tokens.is_empty() {
        return None;
    }
    let (name_token, mult_tokens) = if tokens.len() == 1 {
        (tokens[0], &tokens[..0])
    } else if left {
        (tokens[0], &tokens[1..])
    } else {
        (tokens[tokens.len() - 1], &tokens[..tokens.len() - 1])
    };
    let name = clean_name(name_token);
    if !is_name(&name) {
        return None;
    }
    let mult = if mult_tokens.is_empty() {
        None
    } else {
        let joined = mult_tokens.join(" ");
        let trimmed = joined.trim().trim_matches('"').trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    };
    Some((name, mult))
}

/// 把 `-->` / `<|--` / `..|>` 拆成左右标记与线型。
fn split_operator(op: &str) -> Option<(&str, &str, bool)> {
    let mut split = None;
    let bytes = op.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        if (bytes[i] == b'-' && bytes[i + 1] == b'-') || (bytes[i] == b'.' && bytes[i + 1] == b'.')
        {
            split = Some(i);
            break;
        }
    }
    let i = split?;
    Some((&op[..i], &op[i + 2..], op[i..].starts_with("..")))
}

fn marker(part: &str, left: bool) -> Option<Option<ClassMarker>> {
    if part.is_empty() {
        return Some(None);
    }
    let marker = match (left, part) {
        (true, "<|") | (false, "|>") => ClassMarker::Triangle,
        (true, "*") | (false, "*") => ClassMarker::FilledDiamond,
        (true, "o") | (false, "o") => ClassMarker::HollowDiamond,
        (true, "<") | (false, ">") => ClassMarker::Arrow,
        _ => return None,
    };
    Some(Some(marker))
}

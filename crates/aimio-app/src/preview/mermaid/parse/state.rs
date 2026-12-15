//! Mermaid stateDiagram / stateDiagram-v2 解析（状态、起止点、转换与复合块忽略）。

use std::collections::HashMap;

use super::{MAX_EDGES, MAX_NODES, MermaidError, label};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StateKind {
    Normal,
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) kind: StateKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateTransition {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateDiagram {
    pub(crate) states: Vec<State>,
    pub(crate) transitions: Vec<StateTransition>,
}

pub(super) fn state_diagram(lines: &[&str]) -> Result<StateDiagram, MermaidError> {
    let mut b = Builder {
        diagram: StateDiagram {
            states: Vec::new(),
            transitions: Vec::new(),
        },
        ids: HashMap::new(),
        skip_depth: 0,
    };
    for line in lines {
        b.line(line.trim());
        if b.diagram.states.len() > MAX_NODES {
            return Err(MermaidError::TooManyNodes);
        }
        if b.diagram.transitions.len() > MAX_EDGES {
            return Err(MermaidError::TooManyEdges);
        }
    }
    Ok(b.diagram)
}

struct Builder {
    diagram: StateDiagram,
    ids: HashMap<String, usize>,
    /// `state S { ... }` 复合块内部忽略（按花括号深度跳过）。
    skip_depth: usize,
}

impl Builder {
    fn line(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if self.skip_depth > 0 {
            self.skip_depth = adjust_depth(self.skip_depth, line);
            return;
        }
        if line.starts_with("--") {
            return;
        }
        if let Some(rest) = line
            .strip_prefix("state")
            .filter(|r| r.starts_with(char::is_whitespace) || r.starts_with('{'))
        {
            self.state_def(rest.trim());
            return;
        }
        if is_ignored_keyword(line) {
            return;
        }
        if let Some(transition) = self.transition(line) {
            self.diagram.transitions.push(transition);
        }
    }

    fn state_def(&mut self, rest: &str) {
        let (head, block) = match rest.split_once('{') {
            Some((head, tail)) => (head.trim(), Some(tail)),
            None => (rest, None),
        };
        if !head.is_empty() && head != "[" && !head.starts_with('-') {
            let (id, desc) = parse_state_head(head);
            if !id.is_empty() {
                let idx = self.state_id(&id);
                if let Some(desc) = desc {
                    self.diagram.states[idx].label = desc;
                }
            }
        }
        if let Some(tail) = block {
            let opens = 1 + tail.matches('{').count();
            let closes = tail.matches('}').count();
            self.skip_depth = opens.saturating_sub(closes);
        }
    }

    fn state_id(&mut self, id: &str) -> usize {
        let key = if id == "[*]" { "__start__" } else { id };
        if let Some(&idx) = self.ids.get(key) {
            return idx;
        }
        let idx = self.diagram.states.len();
        self.diagram.states.push(State {
            id: key.to_owned(),
            label: if id == "[*]" {
                String::new()
            } else {
                id.to_owned()
            },
            kind: StateKind::Normal,
        });
        self.ids.insert(key.to_owned(), idx);
        idx
    }

    fn endpoint(&mut self, raw: &str, start: bool) -> Option<usize> {
        let raw = raw.trim().trim_matches('"');
        if raw.is_empty() {
            return None;
        }
        if raw == "[*]" {
            let key = if start { "__start__" } else { "__end__" };
            if let Some(&idx) = self.ids.get(key) {
                return Some(idx);
            }
            let idx = self.diagram.states.len();
            self.diagram.states.push(State {
                id: key.to_owned(),
                label: String::new(),
                kind: if start {
                    StateKind::Start
                } else {
                    StateKind::End
                },
            });
            self.ids.insert(key.to_owned(), idx);
            return Some(idx);
        }
        Some(self.state_id(raw))
    }

    fn transition(&mut self, line: &str) -> Option<StateTransition> {
        let (head, text) = match line.split_once(':') {
            Some((head, rest)) => (head.trim(), label(rest)),
            None => (line.trim(), String::new()),
        };
        let (at, arrow_len) = if let Some(at) = head.find("-->") {
            (at, 3)
        } else {
            (head.find("->")?, 2)
        };
        let left = head[..at].trim();
        let right = head[at + arrow_len..].trim();
        if left.is_empty() || right.is_empty() {
            return None;
        }
        let from = self.endpoint(left, true)?;
        let to = self.endpoint(right, false)?;
        Some(StateTransition {
            from,
            to,
            label: text,
        })
    }
}

/// 解析 `"描述" as S` 或 `S <<choice>>`。
fn parse_state_head(head: &str) -> (String, Option<String>) {
    let head = head.trim();
    if let Some(rest) = head.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        let desc = label(&rest[..end]);
        let after = rest[end + 1..].trim();
        let id = after.strip_prefix("as").map(str::trim).unwrap_or("");
        let id = id.split_whitespace().next().unwrap_or("");
        return (id.to_owned(), Some(desc));
    }
    let id = head.split_whitespace().next().unwrap_or("");
    (id.trim_matches('`').to_owned(), None)
}

fn adjust_depth(mut depth: usize, line: &str) -> usize {
    for c in line.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

fn is_ignored_keyword(line: &str) -> bool {
    matches!(
        line.split_whitespace().next().unwrap_or(""),
        "direction"
            | "note"
            | "classDef"
            | "class"
            | "style"
            | "click"
            | "scale"
            | "accTitle"
            | "accDescr"
    )
}

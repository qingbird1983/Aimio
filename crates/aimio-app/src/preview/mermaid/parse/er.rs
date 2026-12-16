//! Mermaid erDiagram 解析（实体属性块、关系基数与标签）。

use std::collections::HashMap;

use super::{MAX_EDGES, MAX_NODES, MermaidError, label};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cardinality {
    One,
    ZeroOrOne,
    OneOrMany,
    ZeroOrMany,
}

impl Cardinality {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Cardinality::One => "1",
            Cardinality::ZeroOrOne => "0..1",
            Cardinality::OneOrMany => "1..*",
            Cardinality::ZeroOrMany => "0..*",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErAttribute {
    pub(crate) ty: String,
    pub(crate) name: String,
    pub(crate) keys: Vec<String>,
}

impl ErAttribute {
    pub(crate) fn text(&self) -> String {
        let mut out = format!("{} {}", self.ty, self.name);
        for key in &self.keys {
            out.push(' ');
            out.push_str(key);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErEntity {
    pub(crate) name: String,
    pub(crate) attributes: Vec<ErAttribute>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErRelation {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) from_cardinality: Cardinality,
    pub(crate) to_cardinality: Cardinality,
    pub(crate) dashed: bool,
    pub(crate) label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErDiagram {
    pub(crate) entities: Vec<ErEntity>,
    pub(crate) relations: Vec<ErRelation>,
}

pub(super) fn er_diagram(lines: &[&str]) -> Result<ErDiagram, MermaidError> {
    let mut b = Builder {
        diagram: ErDiagram {
            entities: Vec::new(),
            relations: Vec::new(),
        },
        ids: HashMap::new(),
        open: None,
    };
    for line in lines {
        b.line(line.trim());
        if b.diagram.entities.len() > MAX_NODES {
            return Err(MermaidError::TooManyNodes);
        }
        if b.diagram.relations.len() > MAX_EDGES {
            return Err(MermaidError::TooManyEdges);
        }
    }
    Ok(b.diagram)
}

struct Builder {
    diagram: ErDiagram,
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
        if let Some(idx) = self.open {
            let (content, closed) = match line.rsplit_once('}') {
                Some((content, _)) => (content.trim(), true),
                None => (line, false),
            };
            self.attribute(idx, content);
            if closed {
                self.open = None;
            }
            return;
        }
        if let Some((head, tail)) = line.split_once('{')
            && !head.contains("--")
            && !head.contains("..")
        {
            let name = clean_name(head);
            if !name.is_empty() {
                let idx = self.entity_id(&name);
                let (content, closed) = match tail.rsplit_once('}') {
                    Some((content, _)) => (content.trim(), true),
                    None => (tail.trim(), false),
                };
                if !content.is_empty() {
                    self.attribute(idx, content);
                }
                if !closed {
                    self.open = Some(idx);
                }
                return;
            }
        }
        if let Some(relation) = self.relation(line) {
            self.diagram.relations.push(relation);
        }
    }

    fn entity_id(&mut self, name: &str) -> usize {
        if let Some(&idx) = self.ids.get(name) {
            return idx;
        }
        let idx = self.diagram.entities.len();
        self.diagram.entities.push(ErEntity {
            name: name.to_owned(),
            attributes: Vec::new(),
        });
        self.ids.insert(name.to_owned(), idx);
        idx
    }

    fn attribute(&mut self, idx: usize, line: &str) {
        // 属性数上限（审计 16·17）：同 class 成员上限口径。
        const MAX_ATTRIBUTES: usize = 200;
        if self.diagram.entities[idx].attributes.len() >= MAX_ATTRIBUTES {
            return;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            return;
        }
        let ty = tokens[0].trim_matches('"').to_owned();
        let name = tokens[1].trim_matches('"').trim_matches('`').to_owned();
        if ty.is_empty() || name.is_empty() {
            return;
        }
        let keys = tokens[2..]
            .iter()
            .map(|token| token.trim_matches(',').trim_matches('"'))
            .filter(|key| !key.is_empty() && !key.starts_with('"'))
            .map(str::to_owned)
            .collect();
        self.diagram.entities[idx]
            .attributes
            .push(ErAttribute { ty, name, keys });
    }

    fn relation(&mut self, line: &str) -> Option<ErRelation> {
        let (head, label_text) = match line.split_once(':') {
            Some((head, rest)) => (head.trim(), label(rest)),
            None => (line.trim(), String::new()),
        };
        let tokens: Vec<&str> = head.split_whitespace().collect();
        let op_index = tokens.iter().position(|token| is_operator(token))?;
        if op_index == 0 || op_index + 1 >= tokens.len() {
            return None;
        }
        let left_name = clean_name(tokens[op_index - 1]);
        let right_name = clean_name(tokens[op_index + 1]);
        if left_name.is_empty() || right_name.is_empty() {
            return None;
        }
        let op = tokens[op_index];
        let sep = op.find("--").or_else(|| op.find(".."))?;
        let left_card = cardinality(&op[..sep])?;
        let right_card = cardinality(&op[sep + 2..])?;
        let dashed = op[sep..].starts_with("..");
        let from = self.entity_id(&left_name);
        let to = self.entity_id(&right_name);
        Some(ErRelation {
            from,
            to,
            from_cardinality: left_card,
            to_cardinality: right_card,
            dashed,
            label: label_text,
        })
    }
}

fn clean_name(raw: &str) -> String {
    raw.trim()
        .trim_matches('`')
        .trim_matches('"')
        .split('~')
        .next()
        .unwrap_or("")
        .trim()
        .to_owned()
}

fn is_operator(token: &str) -> bool {
    (token.contains("--") || token.contains(".."))
        && token
            .chars()
            .all(|c| matches!(c, '|' | 'o' | '{' | '}' | '.' | '-'))
}

fn cardinality(symbol: &str) -> Option<Cardinality> {
    match symbol {
        "||" => Some(Cardinality::One),
        "|o" | "o|" => Some(Cardinality::ZeroOrOne),
        "}|" | "|{" => Some(Cardinality::OneOrMany),
        "}o" | "o{" => Some(Cardinality::ZeroOrMany),
        _ => None,
    }
}

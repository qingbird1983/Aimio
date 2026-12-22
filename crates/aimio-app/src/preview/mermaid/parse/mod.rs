//! Mermaid 子集解析（Phase-3 W3 / Phase-6 W5）：flowchart / sequenceDiagram / pie /
//! classDiagram / stateDiagram / erDiagram。
//!
//! Adapted from plinth-markdown/src/mermaid.rs (Apache-2.0, see licenses/plinth/).
//! 其余图类型报错回退。适配：解析失败返回 [`MermaidError`]（错误原因 + 源码回退），
//! 来源/长度/节点数上限保护。

mod class;
mod er;
mod flow;
mod sequence;
mod state;

pub(crate) use class::{ClassDiagram, ClassMarker};
#[cfg(test)]
pub(crate) use er::Cardinality;
pub(crate) use er::ErDiagram;
pub(crate) use flow::{Dir, Flow, Head, Line, Shape};
pub(crate) use sequence::{Arrow, Event, Sequence, Side};
pub(crate) use state::{StateDiagram, StateKind};

/// 单张图源码上限（字节）。
pub(crate) const MAX_MERMAID_BYTES: usize = 64 * 1024;
/// 新增图类型的节点与连线上限。
pub(super) const MAX_NODES: usize = 300;
pub(super) const MAX_EDGES: usize = 500;

/// 每行处理后的节点/关系上限校验（classDiagram 与 erDiagram 共用口径）。
pub(super) fn check_limits(nodes: usize, edges: usize) -> Result<(), MermaidError> {
    if nodes > MAX_NODES {
        return Err(MermaidError::TooManyNodes);
    }
    if edges > MAX_EDGES {
        return Err(MermaidError::TooManyEdges);
    }
    Ok(())
}

/// 把关系行 `A op B : 标签` 拆成（token 列表, 运算符下标, 标签文本）。
/// 无运算符或运算符贴边（缺一端实体）时返回 `None`；
/// `is_operator` 由调用方提供——class 与 ER 的运算符字符集不同。
pub(super) fn split_relation_head(
    line: &str,
    is_operator: impl Fn(&str) -> bool,
) -> Option<(Vec<&str>, usize, String)> {
    let (head, label_text) = match line.split_once(':') {
        Some((head, rest)) => (head.trim(), label(rest)),
        None => (line.trim(), String::new()),
    };
    let tokens: Vec<&str> = head.split_whitespace().collect();
    let op_index = tokens.iter().position(|token| is_operator(token))?;
    if op_index == 0 || op_index + 1 >= tokens.len() {
        return None;
    }
    Some((tokens, op_index, label_text))
}

/// 解析/子集失败原因（渲染层显示本地化错误 + 源码）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MermaidError {
    /// 空内容。
    Empty,
    /// 源码超过 [`MAX_MERMAID_BYTES`]。
    TooLong,
    /// 不支持的图类型（附带首行关键字）。
    UnsupportedDiagram(String),
    /// 首行缺失或没有有效图内容。
    ParseFailed(String),
    /// 连线超过 500 条上限。
    TooManyEdges,
    /// 新增图类型节点超过 300 个上限。
    TooManyNodes,
}

/// 子集内解析出的图。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Diagram {
    Flow(Flow),
    Sequence(Sequence),
    Pie(Pie),
    Class(ClassDiagram),
    State(StateDiagram),
    Er(ErDiagram),
}

/// 饼图结构。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pie {
    pub(crate) title: Option<String>,
    pub(crate) slices: Vec<(String, f64)>,
    pub(crate) show_data: bool,
}

/// 解析一份 mermaid 源码；首行关键字决定图类型。
pub(crate) fn parse(source: &str) -> Result<Diagram, MermaidError> {
    if source.len() > MAX_MERMAID_BYTES {
        return Err(MermaidError::TooLong);
    }
    let raw: Vec<&str> = source
        .lines()
        .map(strip_comment)
        .filter(|line| !line.trim().is_empty())
        .collect();
    let Some(first_line) = raw.first() else {
        return Err(MermaidError::Empty);
    };
    // front matter `---` 里只取 title，其余内容忽略。
    let mut at = 0;
    let mut title = None;
    if first_line.trim() == "---" {
        at = 1;
        while let Some(line) = raw.get(at).map(|line| line.trim()) {
            at += 1;
            if line == "---" {
                break;
            }
            if let Some(t) = line.strip_prefix("title:") {
                title = Some(unquote(t.trim()).to_owned());
            }
        }
    }
    let Some(first) = raw.get(at).map(|line| line.trim()) else {
        return Err(MermaidError::ParseFailed("missing diagram header".into()));
    };
    let rest: Vec<&str> = raw[at + 1..].iter().map(|line| line.trim()).collect();
    let (kind, args) = first.split_once(char::is_whitespace).unwrap_or((first, ""));
    match kind {
        "graph" | "flowchart" | "flowchart-elk" => {
            let flow = flow::flowchart(direction(args.trim()), &rest)?;
            if flow.nodes.is_empty() {
                return Err(MermaidError::ParseFailed("empty flowchart".into()));
            }
            Ok(Diagram::Flow(flow))
        }
        "sequenceDiagram" => {
            let mut seq = sequence::sequence(&rest);
            seq.title = seq.title.or(title);
            if seq.actors.is_empty() {
                return Err(MermaidError::ParseFailed("empty sequence".into()));
            }
            Ok(Diagram::Sequence(seq))
        }
        "pie" => {
            let mut pie = pie(args, &rest);
            pie.title = pie.title.or(title);
            if pie.slices.is_empty() {
                return Err(MermaidError::ParseFailed("pie has no slices".into()));
            }
            Ok(Diagram::Pie(pie))
        }
        "classDiagram" => {
            let class = class::class_diagram(&rest)?;
            if class.classes.is_empty() {
                return Err(MermaidError::ParseFailed("empty class diagram".into()));
            }
            Ok(Diagram::Class(class))
        }
        "stateDiagram" | "stateDiagram-v2" => {
            let state = state::state_diagram(&rest)?;
            if state.states.is_empty() {
                return Err(MermaidError::ParseFailed("empty state diagram".into()));
            }
            Ok(Diagram::State(state))
        }
        "erDiagram" => {
            let er = er::er_diagram(&rest)?;
            if er.entities.is_empty() {
                return Err(MermaidError::ParseFailed("empty er diagram".into()));
            }
            Ok(Diagram::Er(er))
        }
        other => Err(MermaidError::UnsupportedDiagram(other.to_owned())),
    }
}

/// 返回去掉开头 `%%` 注释后的行内容。
fn strip_comment(line: &str) -> &str {
    if line.trim_start().starts_with("%%") {
        ""
    } else {
        line
    }
}

/// 返回去掉首尾一对双引号后的字符串。
fn unquote(s: &str) -> &str {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
}

/// 返回节点或连线上的显示文字：去掉引号和反引号，把 `<br>` 与实体转成文字。
fn label(raw: &str) -> String {
    let s = unquote(raw.trim());
    let s = s
        .strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or(s);
    let mut out = s
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<br>", "\n")
        .replace("\\n", "\n");
    for (entity, c) in [
        ("#quot;", "\""),
        ("#amp;", "&"),
        ("#lt;", "<"),
        ("#gt;", ">"),
    ] {
        out = out.replace(entity, c);
    }
    if s.len() != unquote(raw.trim()).len() {
        out = out.replace("**", "").replace('*', "");
    }
    out.trim().to_owned()
}

fn direction(s: &str) -> Dir {
    match s.split_whitespace().next().unwrap_or("") {
        "LR" => Dir::Right,
        "RL" => Dir::Left,
        "BT" => Dir::Up,
        _ => Dir::Down,
    }
}

/// 解析饼图：`pie showData`、`title …`、`"名字" : 数`。
fn pie(args: &str, lines: &[&str]) -> Pie {
    let mut pie = Pie {
        title: None,
        slices: Vec::new(),
        show_data: args.contains("showData"),
    };
    let trimmed_args = args.trim();
    let after_show = trimmed_args
        .strip_prefix("showData")
        .unwrap_or(trimmed_args)
        .trim();
    if let Some(t) = after_show.strip_prefix("title") {
        pie.title = Some(label(t));
    }
    for line in lines {
        if let Some(t) = line.strip_prefix("title") {
            pie.title = Some(label(t.trim_start_matches(':').trim()));
            continue;
        }
        if *line == "showData" {
            pie.show_data = true;
            continue;
        }
        if let Some((name, value)) = line.rsplit_once(':')
            && let Ok(value) = value.trim().parse::<f64>()
            && value >= 0.0
            && value.is_finite()
        {
            pie.slices.push((label(name), value));
        }
    }
    pie
}

//! Mermaid sequenceDiagram 解析（参与者、消息、注释、框）。
//!
//! Adapted from plinth-markdown/src/mermaid.rs (Apache-2.0, see licenses/plinth/).

use super::label;

/// 时序图参与者。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Actor {
    pub(crate) id: String,
    pub(crate) label: String,
    /// `actor` 声明（否则 `participant`）。
    pub(crate) person: bool,
}

/// 消息线头样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrow {
    Filled,
    Plain,
    Cross,
    Open,
}

/// 注释相对参与者的位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
    Over,
}

/// 时序图事件（按源码顺序）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    Message {
        from: usize,
        to: usize,
        text: String,
        dotted: bool,
        arrow: Arrow,
        both: bool,
        activate: Option<bool>,
    },
    Note {
        side: Side,
        actors: (usize, usize),
        text: String,
    },
    Begin(String, String),
    Divide(String),
    End,
    Activate(usize, bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sequence {
    pub(crate) actors: Vec<Actor>,
    pub(crate) events: Vec<Event>,
    pub(crate) numbered: bool,
    pub(crate) title: Option<String>,
}

/// 解析时序图正文。
pub(super) fn sequence(lines: &[&str]) -> Sequence {
    let mut seq = Sequence {
        actors: Vec::new(),
        events: Vec::new(),
        numbered: false,
        title: None,
    };
    fn actor(seq: &mut Sequence, id: &str) -> usize {
        let id = id.trim();
        match seq.actors.iter().position(|a| a.id == id) {
            Some(i) => i,
            None => {
                seq.actors.push(Actor {
                    id: id.to_owned(),
                    label: id.to_owned(),
                    person: false,
                });
                seq.actors.len() - 1
            }
        }
    }
    for line in lines {
        let line = line.trim();
        let (word, rest) = line
            .split_once(char::is_whitespace)
            .map_or((line, ""), |(w, r)| (w, r.trim()));
        match word {
            "participant" | "actor" => {
                let (id, name) = rest.split_once(" as ").unwrap_or((rest, rest));
                let i = actor(&mut seq, id);
                seq.actors[i].label = label(name);
                seq.actors[i].person = word == "actor";
                continue;
            }
            "autonumber" => {
                seq.numbered = true;
                continue;
            }
            "title" => {
                seq.title = Some(label(rest.trim_start_matches(':').trim()));
                continue;
            }
            "activate" | "deactivate" => {
                let i = actor(&mut seq, rest);
                seq.events.push(Event::Activate(i, word == "activate"));
                continue;
            }
            "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" => {
                seq.events.push(Event::Begin(word.to_owned(), label(rest)));
                continue;
            }
            "else" | "and" | "option" => {
                seq.events.push(Event::Divide(label(rest)));
                continue;
            }
            "end" => {
                seq.events.push(Event::End);
                continue;
            }
            "box" | "create" | "destroy" | "links" | "link" | "properties" | "details" => {
                continue;
            }
            _ => {}
        }
        if word.eq_ignore_ascii_case("note") {
            let (place, text) = rest.split_once(':').unwrap_or((rest, ""));
            let place = place.trim();
            let after = |prefix: &str| {
                place
                    .get(..prefix.len())
                    .filter(|part| part.eq_ignore_ascii_case(prefix))
                    .map(|_| place[prefix.len()..].trim())
            };
            let (side, who) = if let Some(who) = after("left of") {
                (Side::Left, who)
            } else if let Some(who) = after("right of") {
                (Side::Right, who)
            } else {
                (Side::Over, after("over").unwrap_or(place))
            };
            let (a, b) = who.split_once(',').unwrap_or((who, who));
            let a = actor(&mut seq, a);
            let b = actor(&mut seq, b);
            seq.events.push(Event::Note {
                side,
                actors: (a, b),
                text: label(text),
            });
            continue;
        }
        if let Some(event) = message(&mut seq, line, actor) {
            seq.events.push(event);
        }
    }
    seq
}

/// 一条消息 `A->>+B: 文字`。
fn message(
    seq: &mut Sequence,
    line: &str,
    actor: fn(&mut Sequence, &str) -> usize,
) -> Option<Event> {
    const ARROWS: &[(&str, bool, Arrow, bool)] = &[
        ("<<-->>", true, Arrow::Filled, true),
        ("<<->>", false, Arrow::Filled, true),
        ("-->>", true, Arrow::Filled, false),
        ("->>", false, Arrow::Filled, false),
        ("--x", true, Arrow::Cross, false),
        ("-x", false, Arrow::Cross, false),
        ("--)", true, Arrow::Open, false),
        ("-)", false, Arrow::Open, false),
        ("-->", true, Arrow::Plain, false),
        ("->", false, Arrow::Plain, false),
    ];
    let (head, text) = line.split_once(':').unwrap_or((line, ""));
    let (at, &(mark, dotted, arrow, both)) = ARROWS
        .iter()
        .filter_map(|entry| head.find(entry.0).map(|i| (i, entry)))
        .min_by_key(|&(i, entry)| (i, std::cmp::Reverse(entry.0.len())))?;
    let from = head[..at].trim();
    let mut to = head[at + mark.len()..].trim();
    let mut activate = None;
    if let Some(rest) = to.strip_prefix('+') {
        activate = Some(true);
        to = rest.trim();
    } else if let Some(rest) = to.strip_prefix('-') {
        activate = Some(false);
        to = rest.trim();
    }
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let from = actor(seq, from);
    let to = actor(seq, to);
    Some(Event::Message {
        from,
        to,
        text: label(text),
        dotted,
        arrow,
        both,
        activate,
    })
}

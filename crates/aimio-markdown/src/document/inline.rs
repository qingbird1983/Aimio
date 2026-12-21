//! 行内 Markdown 序列化（样式定界符、转义、行内对象）。
//!
//! 文本转义为规范形式：行首/行尾空白与 Tab 用字符引用（`&#32;` / `&#9;`）保住，
//! 其余 Markdown 标点用反斜杠转义；行内对象只允许携带链接标记（换行对象除外）。

use crate::document::model::*;

pub(crate) fn table_cell(cell: &RichText, eol: Eol) -> String {
    let render = |html_tags: bool| {
        render_inline(cell, eol, html_tags, true)
            .replace("\r\n", " ")
            .replace('\n', " ")
    };
    let conventional = render(false);
    if inline_roundtrips(cell, &conventional) {
        conventional
    } else {
        render(true)
    }
}

/// 渲染一个 `RichText` 为行内 Markdown。
///
/// 优先规范 Markdown 定界符；若强调/删除类定界符在标点/字母边界无法按 CommonMark
/// 侧翼规则还原（或其它解析差异），自动退回 HTML 标签形式（`<strong>`/`<em>`/`<del>`），
/// 导入侧对应配对成 marks，保证「序列化→重导入」语义等价。
pub fn inline_markdown(rich: &RichText, eol: Eol) -> String {
    let conventional = render_inline(rich, eol, false, false);
    if inline_roundtrips(rich, &conventional) {
        conventional
    } else {
        render_inline(rich, eol, true, false)
    }
}

fn render_inline(rich: &RichText, eol: Eol, html_tags: bool, table_cell: bool) -> String {
    let mut writer = InlineWriter::new(eol);
    writer.table_cell = table_cell;
    write_inline(rich, &mut writer, html_tags);
    writer.finish()
}

fn inline_roundtrips(rich: &RichText, candidate: &str) -> bool {
    let needs_verify = rich.runs.iter().any(|run| {
        run.marks.bold
            || run.marks.italic
            || run.marks.delete
            || run.marks.highlight
            || run.marks.link.is_some()
    });
    if !needs_verify || rich.text.is_empty() {
        return true;
    }
    // 结果 memo（审计 27·11）：带样式段落每次按键都会重走完整解析验证，
    // 相同 (RichText, 候选串) 直接取上次结论；超上限整体清空防泄漏。
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    thread_local! {
        static ROUNDTRIP_MEMO: RefCell<HashMap<(u64, u64), bool>> = RefCell::new(HashMap::new());
    }
    const ROUNDTRIP_MEMO_LIMIT: usize = 4096;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    rich.hash(&mut hasher);
    let rich_key = hasher.finish();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    candidate.hash(&mut hasher);
    let candidate_key = hasher.finish();
    if let Some(hit) =
        ROUNDTRIP_MEMO.with(|memo| memo.borrow().get(&(rich_key, candidate_key)).copied())
    {
        return hit;
    }
    let verdict = verify_roundtrip(rich, candidate);
    ROUNDTRIP_MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.len() >= ROUNDTRIP_MEMO_LIMIT {
            memo.clear();
        }
        memo.insert((rich_key, candidate_key), verdict);
    });
    verdict
}

fn verify_roundtrip(rich: &RichText, candidate: &str) -> bool {
    let mut fragment = candidate.to_owned();
    let definitions = reference_definitions(rich);
    if !definitions.is_empty() {
        fragment.push_str("\n\n");
        fragment.push_str(&definitions);
    }
    let Ok(doc) = crate::document::import::import(&fragment) else {
        return false;
    };
    doc.blocks
        .first()
        .is_some_and(|block| matches!(block.kind, BlockKind::Paragraph) && block.text == *rich)
}

fn reference_definitions(rich: &RichText) -> String {
    let mut defs: Vec<String> = Vec::new();
    let mut add = |line: String| {
        if !defs.contains(&line) {
            defs.push(line);
        }
    };
    for run in &rich.runs {
        if let Some(LinkTarget::Ref { identifier, label }) = &run.marks.link {
            let label = label.as_deref().unwrap_or(identifier);
            add(format!("[{label}]: https://example.invalid"));
        }
        if let Some(object) = &run.marks.inline {
            match object {
                InlineObject::ImageRef {
                    identifier, label, ..
                } => {
                    let label = label.as_deref().unwrap_or(identifier);
                    add(format!("[{label}]: https://example.invalid"));
                }
                InlineObject::FootnoteRef { identifier, label } => {
                    let label = label.as_deref().unwrap_or(identifier);
                    add(format!("[^{label}]: x"));
                }
                _ => {}
            }
        }
    }
    defs.join("\n")
}

/// 标记每行行首/行尾空白（空格与 Tab）的字节偏移，用字符引用保住；
/// `\n` 与换行行内对象都视为逻辑换行。
fn space_escape_flags(rich: &RichText) -> Vec<bool> {
    let mut flags = vec![false; rich.text.len()];
    let mut leading = true;
    let mut trailing: Vec<usize> = Vec::new();
    let flush = |flags: &mut Vec<bool>, trailing: &mut Vec<usize>| {
        for off in trailing.drain(..) {
            flags[off] = true;
        }
    };
    for run in &rich.runs {
        if let Some(object) = &run.marks.inline {
            if object.is_break() {
                flush(&mut flags, &mut trailing);
                leading = true;
            } else {
                leading = false;
                trailing.clear();
            }
            continue;
        }
        let Some(slice) = rich.text.get(run.range.clone()) else {
            continue;
        };
        for (rel, ch) in slice.char_indices() {
            let off = run.range.start + rel;
            match ch {
                '\n' => {
                    flush(&mut flags, &mut trailing);
                    leading = true;
                }
                ' ' | '\t' => {
                    if leading {
                        flags[off] = true;
                    } else {
                        trailing.push(off);
                    }
                }
                _ => {
                    leading = false;
                    trailing.clear();
                }
            }
        }
    }
    flush(&mut flags, &mut trailing);
    flags
}

fn common_prefix(a: &[Wrapper], b: &[Wrapper]) -> usize {
    a.iter()
        .zip(b.iter())
        .take_while(|(left, right)| left == right)
        .count()
}

fn write_inline(rich: &RichText, writer: &mut InlineWriter, html_tags: bool) {
    let flags = space_escape_flags(rich);
    if rich.runs.is_empty() {
        if !rich.text.is_empty() {
            writer.write_escaped(&rich.text, 0, &flags);
        }
        return;
    }
    let mut stack: Vec<Wrapper> = Vec::new();
    for (index, run) in rich.runs.iter().enumerate() {
        let Some(text) = rich.text.get(run.range.clone()) else {
            continue;
        };
        let want = desired_wrappers(&run.marks);
        let common = common_prefix(&stack, &want);
        while stack.len() > common {
            if let Some(wrapper) = stack.pop() {
                close_wrapper(&wrapper, writer, html_tags);
            }
        }
        for wrapper in &want[common..] {
            open_wrapper(wrapper, writer, html_tags);
            stack.push(wrapper.clone());
        }
        if let Some(object) = &run.marks.inline {
            // 行首/行尾/相邻的换行对象无法用 `  \n` 表达（Markdown 会吞掉空行处的硬换行），
            // 改用行内 `<br>`（导入侧同还原为 Break），保证导出→重导入语义不变。
            if matches!(object, InlineObject::Break { .. })
                && !writer.table_cell
                && break_needs_tag(rich, index)
            {
                writer.raw("<br>");
            } else {
                write_object(object, writer);
            }
        } else if run.marks.code {
            write_code_span(text, writer);
        } else {
            writer.write_escaped(text, run.range.start, &flags);
        }
    }
    while let Some(wrapper) = stack.pop() {
        close_wrapper(&wrapper, writer, html_tags);
    }
}

/// 换行对象前后是否都有同一行/下一行的可见内容；缺一侧即无法用 `  \n` 往返。
fn break_needs_tag(rich: &RichText, index: usize) -> bool {
    let has_before = rich.runs[..index].iter().rev().find_map(|run| {
        if let Some(object) = &run.marks.inline {
            return match object {
                InlineObject::Break { .. } => Some(false),
                _ => Some(true),
            };
        }
        let slice = rich.text.get(run.range.clone())?;
        if slice.is_empty() {
            return None;
        }
        Some(slice.rfind('\n').is_none_or(|at| at + 1 < slice.len()))
    });
    let has_after = rich.runs[index + 1..].iter().find_map(|run| {
        if let Some(object) = &run.marks.inline {
            return match object {
                InlineObject::Break { .. } => Some(false),
                _ => Some(true),
            };
        }
        let slice = rich.text.get(run.range.clone())?;
        if slice.is_empty() {
            return None;
        }
        Some(slice.find('\n').is_none_or(|at| at > 0))
    });
    has_before != Some(true) || has_after != Some(true)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Wrapper {
    Link(LinkTarget),
    Highlight,
    Delete,
    Italic,
    Bold,
}

fn desired_wrappers(marks: &Marks) -> Vec<Wrapper> {
    // 外层→内层：Link 最外；Delete 放在 `*` 类定界符内侧（`**~~x~~**` 可往返，
    // 反之 `~~**x**~~` 在字母后会被 markdown-rs 判为不可开强调）。
    let mut out = Vec::new();
    if let Some(link) = &marks.link {
        out.push(Wrapper::Link(link.clone()));
    }
    if marks.highlight {
        out.push(Wrapper::Highlight);
    }
    if marks.italic {
        out.push(Wrapper::Italic);
    }
    if marks.bold {
        out.push(Wrapper::Bold);
    }
    if marks.delete {
        out.push(Wrapper::Delete);
    }
    out
}

fn open_wrapper(wrapper: &Wrapper, writer: &mut InlineWriter, html_tags: bool) {
    match wrapper {
        Wrapper::Link(_) => writer.raw("["),
        Wrapper::Highlight => writer.raw(if html_tags { "<mark>" } else { "==" }),
        Wrapper::Delete => writer.raw(if html_tags { "<del>" } else { "~~" }),
        Wrapper::Italic => writer.raw(if html_tags { "<em>" } else { "*" }),
        Wrapper::Bold => writer.raw(if html_tags { "<strong>" } else { "**" }),
    }
}

fn close_wrapper(wrapper: &Wrapper, writer: &mut InlineWriter, html_tags: bool) {
    match wrapper {
        Wrapper::Link(link) => write_link_close(link, writer),
        Wrapper::Highlight => writer.raw(if html_tags { "</mark>" } else { "==" }),
        Wrapper::Delete => writer.raw(if html_tags { "</del>" } else { "~~" }),
        Wrapper::Italic => writer.raw(if html_tags { "</em>" } else { "*" }),
        Wrapper::Bold => writer.raw(if html_tags { "</strong>" } else { "**" }),
    }
}

struct InlineWriter {
    out: String,
    eol: Eol,
    line_start: bool,
    digits: bool,
    table_cell: bool,
}

impl InlineWriter {
    fn new(eol: Eol) -> Self {
        Self {
            out: String::new(),
            eol,
            line_start: true,
            digits: false,
            table_cell: false,
        }
    }

    fn finish(self) -> String {
        self.out
    }

    fn newline(&mut self) {
        self.out.push_str(self.eol.as_str());
        self.line_start = true;
        self.digits = false;
    }

    /// 原样写入（定界符/URL/原始 HTML）：不转义，跟踪行首状态。
    fn raw(&mut self, text: &str) {
        for ch in text.chars() {
            if ch == '\n' {
                self.newline();
            } else {
                self.out.push(ch);
                self.line_start = false;
                self.digits = false;
            }
        }
    }

    fn entity(&mut self, entity: &str) {
        self.out.push_str(entity);
        self.line_start = false;
        self.digits = false;
    }

    fn write_escaped(&mut self, text: &str, base: usize, flags: &[bool]) {
        for (rel, ch) in text.char_indices() {
            let offset = base + rel;
            if ch == '\n' {
                self.newline();
                continue;
            }
            if ch == '\t' || (ch == ' ' && flags.get(offset).copied().unwrap_or(false)) {
                self.entity(if ch == '\t' { "&#9;" } else { "&#32;" });
                continue;
            }
            if self.line_start && ch.is_ascii_digit() {
                self.digits = true;
                self.out.push(ch);
                self.line_start = false;
                continue;
            }
            if self.digits && ch.is_ascii_digit() {
                self.out.push(ch);
                continue;
            }
            let escape = matches!(
                ch,
                '\\' | '`'
                    | '*'
                    | '_'
                    | '['
                    | ']'
                    | '<'
                    | '>'
                    | '&'
                    | '~'
                    | '='
                    | '$'
                    | '|'
                    | '#'
                    | '-'
                    | '+'
            ) || (self.digits && (ch == '.' || ch == ')'))
                || escapes_gfm_autolink(text, rel, ch);
            if escape {
                self.out.push('\\');
            }
            self.out.push(ch);
            self.line_start = false;
            self.digits = false;
        }
    }
}

fn escapes_gfm_autolink(text: &str, at: usize, ch: char) -> bool {
    let prefix = &text[..at];
    let rest = &text[at + ch.len_utf8()..];
    match ch {
        ':' => {
            let bytes = prefix.as_bytes();
            let ends = |word: &[u8]| {
                bytes.len() >= word.len()
                    && bytes[bytes.len() - word.len()..].eq_ignore_ascii_case(word)
            };
            (ends(b"http") || ends(b"https")) && rest.starts_with("//")
        }
        '.' => {
            let bytes = prefix.as_bytes();
            bytes.len() >= 3 && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b"www")
        }
        '@' => {
            prefix.chars().next_back().is_some_and(|prev| {
                prev.is_ascii_alphanumeric() || matches!(prev, '.' | '_' | '+' | '-')
            }) && rest
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_alphanumeric())
        }
        _ => false,
    }
}

fn write_link_close(link: &LinkTarget, writer: &mut InlineWriter) {
    match link {
        LinkTarget::Inline { url, title } => {
            writer.raw("](");
            write_link_dest(url, title.as_deref(), writer);
            writer.raw(")");
        }
        LinkTarget::Ref { identifier, label } => {
            writer.raw("][");
            writer.raw(label.as_deref().unwrap_or(identifier));
            writer.raw("]");
        }
    }
}

fn write_code_span(text: &str, writer: &mut InlineWriter) {
    let mut max_run = 0usize;
    let mut run = 0usize;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    let all_spaces = !text.is_empty() && text.chars().all(|ch| ch == ' ');
    let needs_pad = !all_spaces && (text.starts_with(['`', ' ']) || text.ends_with(['`', ' ']));
    writer.raw(&fence);
    if needs_pad {
        writer.raw(" ");
    }
    if writer.table_cell {
        writer.raw(&text.replace('|', "\\|"));
    } else {
        writer.raw(text);
    }
    if needs_pad {
        writer.raw(" ");
    }
    writer.raw(&fence);
}

fn write_link_dest(url: &str, title: Option<&str>, writer: &mut InlineWriter) {
    if !url.is_empty() {
        if url
            .chars()
            .any(|ch| matches!(ch, ' ' | '(' | ')' | '<' | '>'))
        {
            writer.raw("<");
            writer.raw(&url.replace('<', "\\<").replace('>', "\\>"));
            writer.raw(">");
        } else {
            writer.raw(url);
        }
    }
    if let Some(title) = title {
        writer.raw(" \"");
        writer.raw(&title.replace('\\', "\\\\").replace('"', "\\\""));
        writer.raw("\"");
    }
}

fn write_alt(alt: &str, writer: &mut InlineWriter) {
    for ch in alt.chars() {
        if matches!(ch, '[' | ']' | '\\') {
            writer.out.push('\\');
        }
        writer.out.push(ch);
        // alt 内换行同样推进行首状态（审计 27·20）：否则后续文本的
        // 行首转义/数字序判定沿用旧状态。
        if ch == '\n' {
            writer.line_start = true;
            writer.digits = false;
        } else {
            writer.line_start = false;
            writer.digits = false;
        }
    }
}

fn write_object(object: &InlineObject, writer: &mut InlineWriter) {
    match object {
        InlineObject::Math(tex) => {
            writer.raw("$");
            writer.raw(tex);
            writer.raw("$");
        }
        InlineObject::Image { url, alt, title } => {
            writer.raw("![");
            write_alt(alt, writer);
            writer.raw("](");
            write_link_dest(url, title.as_deref(), writer);
            writer.raw(")");
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => {
            writer.raw("![");
            write_alt(alt, writer);
            writer.raw("][");
            writer.raw(label.as_deref().unwrap_or(identifier));
            writer.raw("]");
        }
        InlineObject::FootnoteRef { identifier, label } => {
            writer.raw("[^");
            writer.raw(label.as_deref().unwrap_or(identifier));
            writer.raw("]");
        }
        InlineObject::RawHtml { raw } => writer.raw(raw),
        InlineObject::Break { hard } => {
            if writer.table_cell {
                writer.raw("<br>");
            } else {
                if *hard {
                    writer.raw("  ");
                }
                writer.newline();
            }
        }
    }
}

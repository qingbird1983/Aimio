//! 行内 Markdown 序列化（样式定界符、转义、行内对象）。

use crate::model::*;

pub(crate) fn table_cell(cell: &RichText, eol: Eol) -> String {
    let mut writer = InlineWriter::new(eol);
    writer.table_cell = true;
    write_inline(cell, &mut writer);
    let text = writer.finish();
    text.replace("\r\n", " ").replace('\n', " ")
}

// ---------------------------------------------------------------------------
// 行内序列化
// ---------------------------------------------------------------------------

/// 渲染一个 `RichText` 为行内 Markdown。
pub fn inline_markdown(rich: &RichText, eol: Eol) -> String {
    let mut writer = InlineWriter::new(eol);
    write_inline(rich, &mut writer);
    writer.finish()
}

fn write_inline(rich: &RichText, writer: &mut InlineWriter) {
    if rich.runs.is_empty() {
        if !rich.text.is_empty() {
            writer.write_escaped(&rich.text);
        }
        return;
    }
    for run in &rich.runs {
        let Some(text) = rich.text.get(run.range.clone()) else {
            continue;
        };
        write_run(text, &run.marks, writer);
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

    fn write_escaped(&mut self, text: &str) {
        for ch in text.chars() {
            if ch == '\n' {
                self.newline();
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
            ) || (self.digits && (ch == '.' || ch == ')'));
            if escape {
                self.out.push('\\');
            }
            self.out.push(ch);
            self.line_start = false;
            self.digits = false;
        }
    }
}

fn write_run(text: &str, marks: &Marks, writer: &mut InlineWriter) {
    if let Some(object) = &marks.inline {
        write_object(object, writer);
        return;
    }
    if text.is_empty() {
        return;
    }
    if marks.link.is_some() {
        writer.raw("[");
    }
    if marks.highlight {
        writer.raw("==");
    }
    if marks.delete {
        writer.raw("~~");
    }
    if marks.italic {
        writer.raw("*");
    }
    if marks.bold {
        writer.raw("**");
    }
    if marks.code {
        write_code_span(text, writer);
    } else {
        writer.write_escaped(text);
    }
    if marks.bold {
        writer.raw("**");
    }
    if marks.italic {
        writer.raw("*");
    }
    if marks.delete {
        writer.raw("~~");
    }
    if marks.highlight {
        writer.raw("==");
    }
    if let Some(link) = &marks.link {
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
    let needs_pad = text.starts_with(['`', ' ']) || text.ends_with(['`', ' ']);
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
    }
    writer.line_start = false;
    writer.digits = false;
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
            if *hard {
                writer.raw("  ");
            }
            writer.newline();
        }
    }
}

// ---------------------------------------------------------------------------

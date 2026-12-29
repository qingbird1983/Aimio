//! 行内对象出口的序列化（链接/代码/图片/公式/HTML/换行；审计 43·2 的表格 cell
//! `|` 转义出口全部在本模块)。

use super::InlineWriter;
use crate::document::model::*;

pub(super) fn write_link_close(link: &LinkTarget, writer: &mut InlineWriter) {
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

pub(super) fn write_code_span(text: &str, writer: &mut InlineWriter) {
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

pub(super) fn write_link_dest(url: &str, title: Option<&str>, writer: &mut InlineWriter) {
    // 表格 cell 内裸 `|` 会截断列、重导入塌表丢内容（审计 43·2）：
    // url 与 title 与 write_code_span 同口径转义。
    let pipe_escaped = |table_cell: bool, text: &str| -> String {
        if table_cell {
            text.replace('|', "\\|")
        } else {
            text.to_owned()
        }
    };
    let table_cell = writer.table_cell;
    if !url.is_empty() {
        if url
            .chars()
            .any(|ch| matches!(ch, ' ' | '(' | ')' | '<' | '>'))
        {
            writer.raw("<");
            writer.raw(&pipe_escaped(
                table_cell,
                &url.replace('<', "\\<").replace('>', "\\>"),
            ));
            writer.raw(">");
        } else {
            writer.raw(&pipe_escaped(table_cell, url));
        }
    }
    if let Some(title) = title {
        writer.raw(" \"");
        writer.raw(&pipe_escaped(
            table_cell,
            &title.replace('\\', "\\\\").replace('"', "\\\""),
        ));
        writer.raw("\"");
    }
}

pub(super) fn write_alt(alt: &str, writer: &mut InlineWriter) {
    for ch in alt.chars() {
        if matches!(ch, '[' | ']' | '\\') {
            writer.out.push('\\');
        } else if ch == '|' && writer.table_cell {
            // 表格 cell 内裸 `|` 截断列（审计 43·2），与 write_code_span 同口径。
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

pub(super) fn write_object(object: &InlineObject, writer: &mut InlineWriter) {
    match object {
        InlineObject::Math(tex) => {
            writer.raw("$");
            if writer.table_cell {
                // tex 内 `\|` 是双竖线符号 ∥，用 `\vert ` 语义等价转义（审计 43·2）；
                // 带尾空格防 TeX 命令名贪婪吞字母（`\verty` 是未知命令），命令后的
                // 空格被 TeX 消费，渲染不受影响。
                writer.raw(&tex.replace('|', "\\vert "));
            } else {
                writer.raw(tex);
            }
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
        InlineObject::RawHtml { raw } => {
            if writer.table_cell {
                // 表格 cell 内裸 `|` 截断列（审计 43·2）。行内 HTML 用实体
                // `&#124;` 而非 `\|`：CommonMark 不解码 tag 内部的反斜杠转义
                //（`\|` 会原样留在 raw 里，第二轮序列化无限增长），实体在
                // HTML 属性值内语义等价且第二轮无裸 `|`、序列化稳定。
                writer.raw(&raw.replace('|', "&#124;"));
            } else {
                writer.raw(raw);
            }
        }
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

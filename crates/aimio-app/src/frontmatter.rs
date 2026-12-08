//! 文首 YAML frontmatter → 元数据表。
//!
//! 解析逻辑源自 gpui-kit 0.12 的 `text::FrontmatterPlugin`
//! （Apache-2.0 / MIT，见 gpui-kit 仓库），渲染改为 Aimio 的飞书文档主题：
//! key 列灰底、行分隔线、圆角容器，对应验收稿 `briefs/LoomMD验收/112.png`。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast as mdast,
};
use gpui_kit::gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, Styled as _, Window, div, px, rems, rgb,
};

use crate::document_theme;

const NODE_NAME: &str = "aimio-frontmatter";

#[derive(Debug, Clone, PartialEq)]
struct FrontmatterEntry {
    key: SharedString,
    value: SharedString,
}

#[derive(Debug, Clone, PartialEq)]
struct Frontmatter {
    entries: Vec<FrontmatterEntry>,
}

impl Frontmatter {
    fn text(&self) -> String {
        self.entries
            .iter()
            .map(|entry| format!("{}: {}", entry.key, entry.value))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Default)]
pub(crate) struct FrontmatterPlugin;

impl MarkdownPlugin for FrontmatterPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        NODE_NAME
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Yaml(yaml) = node else {
            return None;
        };
        let frontmatter = parse_frontmatter(&yaml.value)?;
        Some(
            MarkdownNode::new(NODE_NAME, frontmatter.clone())
                .text(frontmatter.text())
                .markdown(cx.node_source(node).unwrap_or(yaml.value.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let frontmatter = node.data::<Frontmatter>().expect("frontmatter node data");
        let colors = document_theme::meta_colors(cx.theme().is_dark());

        // 折叠状态按文档内位置做 key：切换文档不会串状态。
        let key = frontmatter_state_key(
            node.source_range().map(|range| range.start).unwrap_or(0),
            &frontmatter.text(),
        );
        let expanded =
            window.use_keyed_state(ElementId::Name(key.clone().into()), cx, |_, _| false);
        let is_open = *expanded.read(cx);
        let toggle = expanded.clone();

        let summary = frontmatter
            .entries
            .iter()
            .find(|entry| entry.key == "title")
            .map(|entry| entry.value.clone())
            .unwrap_or_else(|| SharedString::from("文档信息"));

        let header = div()
            .id(ElementId::Name(format!("{key}-toggle").into()))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(12.))
            .py(px(8.))
            .cursor_pointer()
            .hover(|this| this.bg(rgb(colors.key_bg)))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                toggle.update(cx, |open, cx| {
                    *open = !*open;
                    cx.notify();
                });
                cx.refresh_windows();
            })
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(colors.key_text))
                    .child(summary),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(colors.key_text))
                    .child(if is_open { "收起 ▴" } else { "展开 ▾" }),
            );

        let mut table = div()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(colors.border))
            .overflow_hidden()
            .mb(px(24.))
            .child(header);
        if is_open {
            table = table.children(frontmatter.entries.iter().map(|entry| {
                div()
                    .flex()
                    .flex_row()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(
                        div()
                            .w(rems(8.))
                            .flex_none()
                            .bg(rgb(colors.key_bg))
                            .text_color(rgb(colors.key_text))
                            .text_size(px(14.))
                            .px(px(12.))
                            .py(px(12.))
                            .child(entry.key.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(colors.value_text))
                            .text_size(px(14.))
                            .px(px(12.))
                            .py(px(12.))
                            .child(entry.value.clone()),
                    )
            }));
        }
        table
    }
}

fn frontmatter_state_key(start: usize, content: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    start.hash(&mut hasher);
    content.hash(&mut hasher);
    format!("frontmatter-{start}-{:016x}", hasher.finish())
}

/// 解析顶层简单映射与 `>-` / `|-` 块标量。
///
/// 拒绝嵌套映射、引号 / 流式 / 锚点等无法保真的语法——调用方会回退成
/// YAML 代码块（与 gpui-kit 的 FrontmatterPlugin 同一取舍）。
fn parse_frontmatter(value: &str) -> Option<Frontmatter> {
    #[derive(Clone, Copy)]
    enum ScalarStyle {
        Plain,
        Folded,
        Literal,
        Empty,
    }

    struct Entry {
        key: String,
        value: String,
        style: ScalarStyle,
        indent: Option<usize>,
        lines: usize,
    }

    fn push_continuation(entry: &mut Entry, line: &str) -> Option<()> {
        let line = if line.is_empty() {
            ""
        } else {
            let indent = line.bytes().take_while(|byte| *byte == b' ').count();
            if indent == line.len() && entry.indent.is_none() {
                return None;
            }
            let required = *entry.indent.get_or_insert(indent);
            if required == 0 || (indent < required && indent != line.len()) {
                return None;
            }
            &line[required.min(line.len())..]
        };
        match entry.style {
            ScalarStyle::Folded => {
                if line.starts_with([' ', '\t']) {
                    return None;
                }
                if line.is_empty() {
                    entry.value.push('\n');
                    entry.lines += 1;
                    return Some(());
                }
                if !entry.value.is_empty() && !entry.value.ends_with('\n') {
                    entry.value.push(' ');
                }
            }
            ScalarStyle::Literal => {
                if entry.lines > 0 {
                    entry.value.push('\n');
                }
            }
            ScalarStyle::Plain | ScalarStyle::Empty => return None,
        }
        entry.value.push_str(line);
        entry.lines += 1;
        Some(())
    }

    fn is_plain_key(key: &str) -> bool {
        !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    }

    let mut entries = Vec::new();
    let mut current: Option<Entry> = None;

    for line in value.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if current.as_ref().is_some_and(|entry| {
                matches!(entry.style, ScalarStyle::Folded | ScalarStyle::Literal)
            }) {
                push_continuation(current.as_mut()?, line)?;
            }
            continue;
        }

        let is_top_level = !line.starts_with([' ', '\t']);
        if trimmed.starts_with('#')
            && (is_top_level
                || !current.as_ref().is_some_and(|entry| {
                    matches!(entry.style, ScalarStyle::Folded | ScalarStyle::Literal)
                }))
        {
            continue;
        }

        if is_top_level {
            let (key, raw_value) = line.split_once(':')?;
            if !raw_value.is_empty() && !raw_value.starts_with([' ', '\t']) {
                return None;
            }
            let key = key.trim();
            if !is_plain_key(key) {
                return None;
            }

            if let Some(entry) = current.take() {
                entries.push(entry);
            }

            let raw_value = raw_value.trim();
            let (value, style) = match raw_value {
                ">-" => (String::new(), ScalarStyle::Folded),
                "|-" => (String::new(), ScalarStyle::Literal),
                "" => (String::new(), ScalarStyle::Empty),
                _ => {
                    if raw_value.starts_with([
                        '\'', '"', '[', ']', '{', '}', '&', '*', '!', '|', '>', '#', '%', '@', '`',
                    ]) || ["- ", "? ", ": ", "-\t", "?\t", ":\t"]
                        .iter()
                        .any(|prefix| raw_value.starts_with(prefix))
                        || raw_value.ends_with(':')
                        || [" #", "\t#", ": ", ":\t"]
                            .iter()
                            .any(|pattern| raw_value.contains(pattern))
                    {
                        return None;
                    }
                    (raw_value.to_string(), ScalarStyle::Plain)
                }
            };
            current = Some(Entry {
                key: key.to_string(),
                value,
                style,
                indent: None,
                lines: 0,
            });
        } else if current
            .as_ref()
            .is_some_and(|entry| matches!(entry.style, ScalarStyle::Folded | ScalarStyle::Literal))
        {
            push_continuation(current.as_mut()?, line)?;
        } else {
            return None;
        }
    }

    if let Some(entry) = current {
        entries.push(entry);
    }
    if entries.is_empty() {
        return None;
    }

    Some(Frontmatter {
        entries: entries
            .into_iter()
            .map(|entry| FrontmatterEntry {
                key: entry.key.into(),
                value: if matches!(entry.style, ScalarStyle::Folded | ScalarStyle::Literal) {
                    entry.value.trim_end_matches('\n').to_owned().into()
                } else {
                    entry.value.into()
                },
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_mapping_as_metadata() {
        let frontmatter = parse_frontmatter(
            "title: Aimio Markdown 功能参考文档\nauthor: 测试作者\ndate: 2026-08-18",
        )
        .expect("frontmatter mapping");

        assert_eq!(frontmatter.entries.len(), 3);
        assert_eq!(frontmatter.entries[0].key.as_ref(), "title");
        assert_eq!(
            frontmatter.entries[0].value.as_ref(),
            "Aimio Markdown 功能参考文档"
        );
        assert_eq!(frontmatter.entries[1].value.as_ref(), "测试作者");
    }

    #[test]
    fn parses_block_scalars() {
        let frontmatter = parse_frontmatter(
            "description: >-\n  第一行\n  第二行\nnotes: |-\n  # 字面内容\n\n  第二行",
        )
        .expect("frontmatter mapping");

        assert_eq!(frontmatter.entries[0].value.as_ref(), "第一行 第二行");
        assert_eq!(
            frontmatter.entries[1].value.as_ref(),
            "# 字面内容\n\n第二行"
        );
    }

    #[test]
    fn rejects_nested_mappings_and_compound_values() {
        assert!(parse_frontmatter("config:\n  theme: dark").is_none());
        assert!(parse_frontmatter("tags: [one, two]").is_none());
        assert!(parse_frontmatter("title: 'quoted'").is_none());
        assert!(parse_frontmatter("title: Hello # comment").is_none());
    }

    #[test]
    fn empty_mapping_is_not_frontmatter() {
        assert!(parse_frontmatter("").is_none());
        assert!(parse_frontmatter("# only a comment").is_none());
    }

    #[test]
    fn distinct_frontmatters_at_offset_zero_have_distinct_state_keys() {
        assert_ne!(
            frontmatter_state_key(0, "title: Doc A"),
            frontmatter_state_key(0, "title: Doc B")
        );
    }
}

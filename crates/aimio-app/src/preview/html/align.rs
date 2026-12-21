//! HTML `align` 跨顶层块传播状态栈（包装核心 `semantic::html::track_align`）。

use aimio_markdown::semantic::Align;

/// 跨 Markdown 顶层块的 HTML 对齐状态栈（`<div align="center">` 开、`</div>` 闭）。
///
/// 每遇到一个顶层 `Html` 块更新栈并返回当前生效对齐；空白外壳标签不渲染内容但会改变
/// 后续块的继承对齐。换段落/闭合后回到外层层级，显式闭合边界。
pub(crate) fn track_align(
    value: &str,
    stack: &mut Vec<(String, Option<cpui::Align>)>,
) -> cpui::Align {
    let mut core_stack: Vec<(String, Option<Align>)> = stack
        .iter()
        .map(|(name, align)| {
            (
                name.clone(),
                align.map(|align| match align {
                    cpui::Align::Center => Align::Center,
                    cpui::Align::End => Align::Right,
                    _ => Align::Left,
                }),
            )
        })
        .collect();
    let current = aimio_markdown::semantic::html::track_align(value, &mut core_stack);
    *stack = core_stack
        .into_iter()
        .map(|(name, align)| {
            (
                name,
                align.map(|align| match align {
                    Align::Center => cpui::Align::Center,
                    Align::Right => cpui::Align::End,
                    Align::Left => cpui::Align::Start,
                }),
            )
        })
        .collect();
    match current.unwrap_or(Align::Left) {
        Align::Center => cpui::Align::Center,
        Align::Right => cpui::Align::End,
        Align::Left => cpui::Align::Start,
    }
}

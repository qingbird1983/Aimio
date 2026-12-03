//! Markdown → AST（块 / 行内 / 样式段）+ 原文偏移对照。
//!
//! 依赖边界（standards/01 §2）：只依赖 Markdown 解析库；零 UI、零网络、零框架依赖。
//! 解析库选型（与 gpui-kit 渲染同源的 `markdown` crate mdast vs pulldown-cmark）随 Q-003 定，
//! 见方案 §6「风险与开放问题」。

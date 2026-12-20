# aimio-md

> 迁移期门面（Phase-12 M1，2026-12-21）：实现已迁入 `aimio-markdown::parse`，本 crate 仅重导出；
> 调用方改经 `aimio-markdown` 后删除门面（ADR-0015）。

Markdown → AST（块 / 行内 / 样式段）+ 原文偏移对照。Q-003 交付。

## 用途

- 解析 CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注 / 字面自动链接）+ frontmatter 为 AST。
- 每个节点带**原文字节范围**：AST 节点 → 原文偏移可定位（`Document::slice`，译文对照映射的键）。
- 顶层块（`Document::blocks()`）是 Q-004 块切分与内容哈希键的输入单位。
- Phase-3 扩展：`$$...$$` / `$...$` 公式（`Math` / `InlineMath`）、`==高亮==` 行内样式段
  （`NodeKind::Highlight`，range 含两侧 `==`，保留原文偏移）、引用式链接/图片与脚注定义查找
  （`Document::link_definition` / `Document::footnote_definition`）。

## 安装 / 用法

workspace 内依赖：`aimio-md = { workspace = true }`；单独构建 `cargo build -p aimio-md`。

```rust
use aimio_md::{Document, NodeKind};

let doc = Document::parse("# 标题\n\n正文").unwrap();
assert!(matches!(doc.blocks()[0].kind(), NodeKind::Heading { depth: 1 }));

// 节点 → 原文
assert_eq!(doc.slice(&doc.blocks()[0]), "# 标题");
```

解析失败返回 `ParseError`（`Syntax` / `Panic`）——解析库在个别输入上会 panic（wooorm/markdown-rs#275），
本 crate 以 `catch_unwind` 拦截，调用方不必担心进程崩溃。

## 测试

```bash
cargo test -p aimio-md
```

## 依赖边界

只依赖 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 的 Markdown 渲染同源；
准入理由与版本线见 standards/02 附录 A）；零 UI、零网络、零框架依赖。
偏移语义与解析库行为坑见 `.agents/pitfalls/P-002-markdown-rs-解析行为与偏移语义.md`。

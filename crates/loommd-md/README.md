# loommd-md

Markdown → AST（块 / 行内 / 样式段）+ 原文偏移对照。Q-003 交付。

## 用途

- 解析 CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注 / 字面自动链接）为 AST。
- 每个节点带**原文字节范围**：AST 节点 ↔ 原文偏移可双向定位（译文对照映射的键）。
- 顶层块（`Document::blocks()`）是 Q-004 块切分与内容哈希键的输入单位。

## 安装 / 用法

workspace 内依赖：`loommd-md = { workspace = true }`；单独构建 `cargo build -p loommd-md`。

```rust
use loommd_md::{Document, NodeKind};

let doc = Document::parse("# 标题\n\n正文").unwrap();
assert!(matches!(doc.blocks()[0].kind(), NodeKind::Heading { depth: 1 }));

// 节点 → 原文
assert_eq!(doc.slice(&doc.blocks()[0]), "# 标题");
// 原文偏移 → 最深节点 / 顶层块
let node = doc.node_at(2).unwrap();
let block = doc.block_at(2).unwrap();
```

解析失败返回 `ParseError`（`Syntax` / `Panic`）——解析库在个别输入上会 panic（wooorm/markdown-rs#275），
本 crate 以 `catch_unwind` 拦截，调用方不必担心进程崩溃。

## 测试

```bash
cargo test -p loommd-md
```

## 依赖边界

只依赖 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 的 Markdown 渲染同源；
准入理由与版本线见 standards/02 附录 A）；零 UI、零网络、零框架依赖。
偏移语义与解析库行为坑见 `.agents/pitfalls/P-002-markdown-rs-解析行为与偏移语义.md`。

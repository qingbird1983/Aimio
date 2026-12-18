# aimio-richtext

所见即所得富文档模型与 Markdown 往返编解码（Phase-10；零 UI、零网络）。

## 用途

- **富文档模型**（`model.rs`）：顶层块 + 扁平 `RichText { text, runs }`（runs 携带 `Marks`：
  粗体/斜体/删除线/高亮/行内代码/链接/行内对象）；行内对象（公式/图片/引用图/脚注引用/内联 HTML/
  换行）占一个 `U+FFFC` 字符；块有稳定 `BlockId`、原文范围与语义哈希。
- **导入**（`import.rs`）：复用 `aimio-md`/markdown-rs 的 AST 与原文字节范围，不自建第二解析器；
  覆盖标题/段落/列表/任务/引用/callout/代码围栏/GFM 表格/公式/Mermaid（代码块 lang）/HTML/脚注/
  引用定义/frontmatter/分隔线；callout 按预览同口径保留头原文。
- **导出与源区间补丁**（`export.rs`）：未编辑顶层块不重序列化（导出即文件投影 `source`，字节一致）；
  编辑过的顶层块规范化重序列化，经源区间补丁写回，其余字节不变；支持拆分为多个新块（默认块分隔
  `eol + eol`）。序列化失败/为空时拒绝并保持文档不变。
- **W0 范围**：模型 + 导入 + 序列化 + 补丁 + 往返语料测试；编辑规则/事务/撤销在 W1 补齐。

## 用法

```rust
use aimio_richtext::{RichText, import};

let mut doc = import("# 标题\n\n正文 **粗体**\n").unwrap();
assert_eq!(doc.export(), "# 标题\n\n正文 **粗体**\n");
doc.edit_block(1, |block| block.text = RichText::plain("改后的正文")).unwrap();
assert_eq!(doc.export(), "# 标题\n\n改后的正文\n");
```

## 测试

```bash
cargo test -p aimio-richtext
```

## 依赖边界

只依赖 workspace 内 `aimio-md`（markdown-rs AST）；零 UI、零网络、无新外部依赖。W2 接入
`aimio-app` 时再在根 `Cargo.toml` 的 `[workspace.dependencies]` 登记依赖（当前作为 workspace 成员
由 `crates/*` 纳入）。设计见 `docs/design/specs/phase-10/00-wysiwyg-editor.md` 与 ADR-0013。

# aimio-markdown

Markdown 总后端（Phase-12 / ADR-0015）：零 UI、零 cpui、零 `aimio-app`。

## 模块

| 模块 | 职责 |
|---|---|
| `parse/` | 原 `aimio-md`：CommonMark+GFM 解析 AST + 原文字节偏移 + 大纲 + 引用定义索引（依赖 `markdown`） |
| `document/` | 原 `aimio-richtext`：`RichDoc` 富文档模型、Markdown 往返/导出、编辑事务/撤销/结构规则/查找/剪贴板、`DocMeta` |
| `semantic/` | L1 语义归一（Phase-12 M1）：`RichDoc + DocMeta → SemanticDoc`；块族/行内语义节点/对齐/链接/图片分类与媒体状态；纯 HTML 片段解析（`html/`，迁自 app `preview/html` 纯逻辑） |
| `render/` | L2 渲染样式单一真源（Phase-12 M2a）：阅读偏好范围（`reading`）、排版规格（`typography`：`Typography`/`TYPOGRAPHY`/`from_reading`/`scaled`）、调色板（`colors`/`diagram`：`DocumentColors`/`SyntaxColors`/`DiagramColors`/`CalloutTone`，自有 `scene::Color`）、语法高亮词法与语言表（`highlight/`，迁自 app `preview/highlight`）；app 只做 cpui 颜色映射与 `ReadingStyle` 适配 |
| `scene/` | L4 自有出口类型：几何/颜色/字体规格/`DrawOp`/`HitRegion`/`A11yNode`/`Scene`（不依赖 cpui；场景生成器随 M2 接入） |
| `ports.rs` | 端口 trait：`TextEngine`/`MediaProvider`/`Localizer`/`PaintBackend`（app 适配器实现） |

## 迁移期门面

旧 `crates/aimio-md` → 重导出 `aimio-markdown::parse`；旧 `crates/aimio-richtext` → 重导出
`aimio-markdown::document`；迁移完成、调用方改经 `aimio-markdown` 后删除门面（ADR-0015）。

## 测试

```bash
cargo test -p aimio-markdown
```

- `tests/semantic_normalize.rs`：覆盖矩阵 §3 等价写法矩阵（粗/斜/删/高亮、代码/键帽/上下标、链接/自动链接/标题、
  图片 6+ 写法与链接包图、徽标链、换行、HTML 对齐、标题/代码/表格/列表/任务/callout/frontmatter/脚注/公式/未知标签）。
- `tests/dependency_guard.rs`：依赖与层级守卫（禁 cpui/aimio-app/preview 等、`semantic`~`scene` 禁 `crate::parse`、
  `parse`/`document` 单向下行）；另用 `cargo tree -p aimio-markdown` 复核无 cpui/aimio-app。
- 核心单测：`render::{reading,typography,typography_tests,colors,highlight}`（规格/缩放/clamp/调色板/21 类语法色/词法高亮）、
  `semantic/image`、`semantic/html/parse`、`scene` 等。
- 原 `aimio-md`/`aimio-richtext` 单测与集成测试随源码迁入并在本 crate 运行；旧门面 crate 集成测试保持全过。

设计见 `docs/design/specs/phase-12/01-md-backend-layering.md`、`02-syntax-coverage-matrix.md`、ADR-0015/0016。

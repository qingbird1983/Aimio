# aimio-editor

编辑器后端（Phase-15 / ADR-0016 P2）：零 UI、零 cpui、零 `aimio-app`。
内部模块私有，对外只经 `lib.rs` 重导出的公开入口调用。文档真源仍在 `aimio-markdown::document`。

## 模块

| 模块 | 职责 |
|---|---|
| `model` | 源码编辑器视图侧模型：`EditorState` 只读查看器状态（`highlight_language`/`set_highlight_language`/高亮与排版缓存/焦点拖选标志）、`LineIndex`、`Join`/`TextPatch`（查找替换补丁）、按词/边界移动；文本真源与撤销历史归 `TextDoc` |
| `layout` | 可视行布局（软折行、可见范围、命中、光标/行几何；字体量测经回调注入）与 `ensure_layout` |
| `highlight` | 源码语法着色缓存：复用核心 `render::highlight` 词法，按逻辑行增量重算；`sync` 按 markdown，`sync_for(..., language)` 按语言（扩展名/语言名；变化时丢弃旧缓存整份重算，供文本/代码只读查看器高亮） |
| `find` | 源码查找状态 `FindState`、命中重算、循环跳转、全部替换编辑计划 |
| `commands` | 选区包裹/解包裹 `wrap_plan`、链接 `link_plan`、选区翻译载荷类型 |
| `source_box` | 富文本公式/Mermaid/源码块源码框上下文解析与插入/退格/删除/剪切纯计算 |
| `find_edit` | 富文本编辑页查找状态 `FindEdit`（按 query/revision 重算）与替换后下一命中定位 |

## 依赖

`aimio-markdown`（公开入口：`render::highlight`、`document::{RichEditor, search, ...}`、`query::caret`）；
不依赖 `cpui`/`aimio-app`（`tests/dependency_guard.rs` 守卫）。

## 测试

```bash
cargo test -p aimio-editor
```

模块单测随源码（模型/布局/高亮/查找/命令计划/源码框/富文本查找）；`tests/dependency_guard.rs` 守卫零 UI 边界。

详见 `docs/design/specs/phase-15/00-backend-remaining.md`、ADR-0016、03 清单。

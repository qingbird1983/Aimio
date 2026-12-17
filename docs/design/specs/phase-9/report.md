# Phase-9 阶段进度报告：源码编辑器（自研轻量 Markdown 源码编辑器）

- 日期：2026-12-18
- 状态：**所有者实机验收通过（2026-12-18）**；验收后按规则构建安装版 `dist/aimio-md-0.1.0-setup.exe`
  （6,685,585 字节，版本 0.1.0 未升；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）
- 本阶段目标（一句话）：把文档源码页从 cpui `textarea` 换成 `aimio-app` 内自研的轻量 Markdown 源码编辑器
  （行号、语法着色、页边滚动条、当前行高亮、Tab 4 空格缩进），保留既有编辑/查找/翻译/保存/同步能力。

## 完成了什么

- 源码页现在有行号、Markdown 语法着色（含代码块里按语言着色，例如 Rust/Python 关键字与字符串）与
  当前行高亮；长行自动折行，行号只标在逻辑行上。
- 滚动条贴在面板边缘，原文页的左右留白仍在；查找命中和选区直接在编辑器里画出来。
- Tab / Shift+Tab 按 4 空格缩进或反缩进（支持多行选区）；撤销/重做由编辑器自己管理：连续打字合并一步、
  粘贴与命令独立一步、「全部替换」与多行缩进一步撤销。
- 原有能力保持：查找/替换、右键四项（加粗/行内代码/链接/翻译选区）、选区翻译插入、翻译中只读冻结、
  保存与外部修改检查、分栏滚动同步、切换文档清空编辑态、中文输入法（含候选窗跟光标）。
- 新增纯源码离屏页 `editor`（亮暗冒烟 + 自检截图）；亮暗实拍自查 `tmp/shots/p9-editor-{light,dark}.png`
  与 `tmp/shots/selfcheck/editor.png`。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 行号/软折行/亮暗 | AI 侧通过，实机待验收 | 离屏页 `editor` 亮暗 shot 自查：行号右对齐、续行行号留空、当前行淡底；行号栏宽度有数值单测 |
| A2 语法着色/围栏嵌套/降级 | AI 侧通过，实机待验收 | 高亮单测对比批量词法一致；编辑后增量重算（开头围栏影响后续行）；>512KiB 关着色 |
| A3 滚动条贴边/滚动 | AI 侧通过，实机待验收 | 滚动容器占满 pane（自带滚动条/滚轮/拖拽）；PageUp/PageDown 已接；分栏同步集成测试通过 |
| A4 输入/撤销/IME/切换文档 | 部分通过 | 输入/保存/撤销/重做/IME 提交（`input_and_dialogs`）与重置清历史已测；真实剪贴板复制/粘贴、切换文档清历史走读 + 单测，待实机确认 |
| A5 Tab/Shift+Tab | 通过（测试） | `tests/source_editor.rs`：多行缩进/反缩进、选区保持、焦点不被 Tab 带走 |
| A6 查找替换/选区命令/右键/选区翻译 | 通过（测试），实机待验收 | 全部替换一步撤销、加粗包裹/解包裹、右键菜单四项、选区翻译落地走模型（旧测试全过）；拖拽/双击选词已测 |
| A7 保存/外部修改/dirty/分栏同步/只读 | 部分通过 | 保存、分栏同步测试通过；只读冻结（翻译中）按代码走读并短路全部修改入口，未见专门自动化，待实机确认 |
| A8 性能 | 通过 | release 实测：205KB 输入 p95 3.08ms / 滚动 p95 0.54ms；259KB 4.02/0.75ms；1.27MB 输入 p95 9.54ms / 滚动 0.60ms（着色降级）；`xtask perf` 长文档 p95 1.4ms、宫格 11.3ms |
| A9 门禁与自检 | 通过 | `cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、`cargo test --workspace --locked`、`check-size`、`check-secrets`、`cargo xtask selfcheck --shots`（含 `editor` 页）、`cargo xtask selfcheck --perf` 全通过 |

## UI 走查

| 页面/视图 | 目标等级 | 达成等级 | 走查清单（10 §6） | 所有者目测 |
|---|---|---|---|---|
| 文档源码页（源码 / 分栏左栏） | L2 | 待所有者目测 | 亮暗 shot 自查通过；四态：只读（翻译中）按代码走读 | 待验收 |

## 架构接缝核对

- `editor/` 组：新增模型（`model.rs` + `model_tests.rs`）、排版（`layout.rs`）、着色（`highlight.rs`）、
  视图（`view/{mod,paint,input}.rs`）；`architecture/02-app-modules.md` 已同步（保持 300 行上限）。
- `preview/highlight`：新增逐行 API `highlight_line`（批量 `highlight_source` 改走同一实现，测试不变）；
  编辑器复用 `document_theme::colors(is_dark).syntax.of(kind)`。
- 其它 cpui 输入框未动（设置页/查找输入框仍 `text_input`）；cpui 源码未改。

## 体量核对（standards/04 §7）

- 活文档：新增 3 篇（phase-9 合同/设计稿/报告）；总数 69（软上限 150）；无超限
- 账本：ADR 新增 1 篇（ADR-0011，INDEX 已更新：是）；research 无新增
- `.agents/`：工作文件 2（上限 10）；CONTEXT 行数 ≤150（重写后核对）；新增 pitfall P-038（本轮另加 P-039 cpui 实测）
- 代码：新增文件均 ≤600 行（`model.rs` ~598、`view/input.rs` ~380、`layout.rs` ~347 等）；
  `app.rs` 599/600；`architecture/02-app-modules.md` 300/300（已压行）；无豁免登记
- 依赖：新增 0；配置字段：新增 0
- tmp/：文件数 476（>20 提醒，既有本地产物）

## 已知问题与风险

- 输入帧耗里排版仍是全量重排（`layout::ensure_layout`）：当前 1.27MB 输入 p95 9.5ms 达标；若常见文档
  超过 1MB 且连续输入，再做增量重排（记 backlog 顺延，触发条件）。
- 画面细节（当前行底透明度、匹配淡黄底、行号色）由 AI 对照设计稿与亮暗 shot 定，等待所有者目测按
  喜好微调。
- 只读冻结（翻译进行中）与真实系统剪贴板复制/粘贴仅代码走读 + 既有通路，无专门自动化测试。
- `cargo test --workspace` 存在既有 flaky（`gallery::thumb::state` 并行偶发，非本轮引入，已记 backlog）。

## 对下阶段的影响

- 源码编辑器回填了 ADR-0001 的「富编辑器」降级项（WYSIWYG 不在范围）；后续如需列表续行/自动配对/
  查找增强/软折行开关，按 backlog 单独立 Q。

## 文档更新清单

- 新增：`docs/design/plans/phase-9-source-editor.md`、`docs/design/specs/phase-9/00-source-editor.md`、
  `docs/design/specs/phase-9/report.md`、`docs/design/adr/ADR-0011-self-built-source-editor.md`、
  `.agents/pitfalls/P-038-…`、`.agents/pitfalls/P-039-…`
- 修订：`docs/design/roadmap/00-roadmap.md`、`CHANGELOG.md`、`docs/design/adr/README.md`、
  `docs/architecture/02-app-modules.md`、`.agents/CONTEXT.md`、`crates/aimio-i18n/locales/{zh-CN,en-US}/editor.ftl`

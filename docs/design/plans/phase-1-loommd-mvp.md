# 方案：Phase 1 LoomMD MVP（外文 Markdown 译中阅读编辑器）

- 状态：v2 修订（2026-12-04 框架重选型：cpui → gpui-kit；决策见 [00-roadmap.md](../roadmap/00-roadmap.md) §4）
- 日期：2026-12-04
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [standards/01 §2](../standards/01-repo-structure.md)（crate 分层）· [standards/02 §1](../standards/02-coding.md)（工具链与依赖）· [standards/10](../standards/10-ui-delivery.md)（UI 交付）· 参考实现 Winc 与 quiet-md、框架 gpui-kit（路径见 `local/paths.md`）
- 何时读：接手本阶段工作、查"当初定了什么、为什么这么定"时

## 1. 目标

交付一个可用的桌面应用：打开外文 Markdown 文档，逐段翻译成中文并对照阅读，同时保留源码编辑能力。

- 给谁用：需要阅读外文技术文档、项目说明、论文草稿的中文读者（自己写文档、也读别人文档的开发者）。
- 解决什么问题：外文 Markdown 文档用通用翻译工具翻译会破坏结构（代码块、表格、链接被译坏），
  "复制到翻译器再粘回来"又丢失排版与上下文；而现有编辑器要么没有翻译，要么把译文写回原文。
  LoomMD 让译文成为**派生的、可核对的、不伤原文的**一层：原文是唯一真源，译文按块缓存、可导出、可重译。

## 2. 范围

### 做

- 打开 / 保存 / 拖入 Markdown 文件；目录文件树侧栏
- 三视图：源码编辑 / 预览 / 分屏（编辑 + 预览）
- CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注）渲染
- 源码编辑器：撤销重做、等宽字体、行号、Markdown 语法高亮（gpui-kit `Editor` + tree-sitter）
- 翻译：可插拔 provider，首发内置 LLM（OpenAI 兼容接口）；手动一键译全文 / 只译当前段，可中断
- 译文呈现：逐段对照（原文下紧跟译文），可切换「仅译文 / 仅原文」
- 译文缓存（按块内容哈希落盘）+ 导出 `<文档>.zh.md`；原文永不被译文改写
- light / dark 主题；provider 与 API key 配置（密钥存配置目录、不入库）

### 不做（明确排除）

- Git、终端、SSH、Vim 模式、LSP —— 本项目是阅读编辑器，不是 IDE
- 数学公式（LaTeX）排版、Mermaid 图渲染 —— 各是独立大工程，进 backlog
- 可编辑预览（WYSIWYG）—— 编辑只落在源码上，预览是派生视图
- 多光标、代码折叠、查找替换、选区命令 —— 编辑器只做"基本可用"线
- 打开即自动翻译 —— 翻译成本由用户控制，进 backlog
- macOS / Linux 验证与打包 —— 代码不写死平台，验证后置
- PDF / Word / EPUB 输入 —— 只支持 Markdown
- 代码块内语言高亮 —— 首轮只做 Markdown 语法高亮
- 系统托盘、原生菜单栏、应用内更新 —— MVP 聚焦阅读翻译主线；gpui-kit 生态后续有现成能力时再评估（backlog）

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 用 gpui-kit 组件库，不自建 UI 层 | 依赖 `gpui-kit ^0.12`：组件、主题、编辑器、Markdown 渲染、虚拟列表、可嵌套 resizable、文件对话框 | 编辑器（20 万行级）、Markdown 渲染（GFM + 高亮 + 流式）、布局（任意嵌套分割）、IME 全部开箱即用；Longbridge Pro 商业在用，Apache-2.0 |
| 解析 / 对照 / 视图三层分离 | `loommd-md`（AST + 原文偏移对照）→ `loommd-translate`（块映射 + 译文缓存）→ `loommd-app`（gpui-kit 视图组装） | 纯逻辑层可无窗口单测；**排版与折行不再自研**——由 gpui-kit 的 TextView / Editor 承担，原 `loommd-typeset` 取消 |
| 编辑器直接集成 gpui-kit `Editor` | tree-sitter-markdown 高亮、行号、等宽、撤销重做、选区读写全部用组件自带能力 | 原"自绘编辑器"方案（canvas + IME 自管）整体取消——那是为绕开 cpui 输入框短板设计的，gpui-kit 无此短板 |
| 预览直接集成 gpui-kit `TextView` | `TextView::markdown`：GFM（表格 / 任务列表 / 删除线）、代码高亮、内置虚拟化渲染 | LLM 流式译文可直接复用其流式渲染能力（`stream-markdown` 示例） |
| 逐段对照视图是本项目唯一重 UI 自研点 | 以原文块（AST 坍缩后的段落键）+ 内容哈希建立「原文块 → 译文块」映射；对照视图按块组装、虚拟化渲染、滚动同步 | 这是产品差异化所在，组件库不内置该业务逻辑；映射是纯逻辑放 `loommd-translate`，视图组装放 `loommd-app` |
| 翻译只在后台执行 | 后台任务发请求（reqwest 流式）→ 结果经 GPUI 异步回传（`cx.spawn` / 后台线程 + channel）触发重绘 | LLM SSE 流式响应天然异步；UI 线程只消费结果，不做阻塞 IO |
| UI 风格参考 quiet-md，学风格不搬代码 | 视觉与布局参考 quiet-md（shadcn 系设计语言，与 gpui-kit 同源）：安静的阅读排版密度、侧栏 + 主区骨架、克制的配色与圆角 | quiet-md 为 MIT；但它构建在裸 GPUI 上（vendor Zed），组件代码与 gpui-kit API 不同——只参考视觉语言与交互模式；`assets/icons/` 的 Nucleo 图标为商业授权，禁止提取 |
| Winc 降级为次要参考 | 架构学习价值下降（gpui-kit 自带分层与编辑器），仅必要时查阅；GPL 红线不变 | 全部自研、不复制 Winc 代码的决策继续有效 |

> 详细取舍过程见看板决策日志 §4（此处只留结论）。

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-001 | 根 `Cargo.toml`（members = `crates/*` + `xtask` + `loommd`）+ 各库 crate 的 `src/lib.rs` 空壳 + 入口 `loommd/src/main.rs` + `rust-toolchain.toml` + 每 crate README | fmt / clippy / test 三条全绿 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-002 | gpui-kit Windows 风险验证原型（基于 `examples/markdown` 改造）+ 结论 | IME 候选窗位置、中文标题粗体、10 万字滚动性能、`h_resizable` 三栏嵌套——四项各有实测数据与结论；并回填 standards/02 HTTP 选型与 standards/10 token 字段 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-003 | `loommd-md` + 单元测试 | CommonMark + GFM 用例全过；文字偏移与原文偏移可双向定位 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-004 | `loommd-translate` 块映射层（原排版层职责收窄重定义）+ 单元测试 | 块切分与哈希键用例全过；原文改动后失效块判定可测；缓存命中可测 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-005 | 预览视图（gpui-kit `TextView` 集成）+ `xtask samples` | 样本文档渲染正确可滚动；10 万字滚动达 Q-002 实测修正后的预算 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-006 | 编辑器集成（gpui-kit `Editor` 配置：等宽、行号、tree-sitter-markdown） | 撤销重做、等宽、行号、Markdown 语法高亮可用；按键响应达 Q-002 实测修正后的预算 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-007 | `loommd-app` 翻译界面 + 对照视图 | 可中断；同段不重译；逐段对照与滚动同步可用；可导出；原文不被改写 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-008 | 配置 / 主题 / i18n / `xtask bench` | light/dark 可切；密钥不入库；预算判定可跑 | [roadmap §1](../roadmap/00-roadmap.md) |

依赖顺序：Q-001 → Q-002 →（Q-003 → Q-004 → Q-005）∥（Q-006）→ Q-007 → Q-008。
**Q-002 是其余任务的前置**——它验证的是技术栈可行性，结论可能修订本方案。

## 5. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。

- [ ] A1 前置 Q-001 完成 → 运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` → 三条全绿
- [x] A2 前置 Q-002 完成（2026-12-04 实测通过）→ 风险原型四项实测：
  ①输入法候选窗**贴随光标**（微软拼音组字串显示正确、选词上屏无重复丢字——全屏截图核实候选窗位于组字串正下方）；
  ②中文标题粗体为**真实字形加粗**（多级标题、表格 Bold/Regular 对比、行内粗体）；
  ③10 万字中文文档滚动流畅（103,994 字符 release 实测：滚动帧耗峰值预览 11.4ms / 编辑器含语法高亮 13.1ms，
  均低于 60FPS 帧预算 16.7ms；MEM 稳定无泄漏；双向滚动与分栏独立滚动正常，无白屏错位）；
  ④分割布局可用（嵌套 v_resizable 真拖动通过、面板宽度限制生效；三栏渲染正确；
  外层 h_resizable 拖拽手感自动化未能触发，留所有者日常首用时顺手确认——同一拖拽机制在嵌套 handle 实测可用）。
  **预算定案**：滚动帧耗峰值 ≤ 16.7 ms（60 FPS 一帧）；A4 按键到出帧 ≤ 33 ms（两帧）。
- [ ] A3 前置 Q-005 完成 → 打开含表格、任务列表、删除线、脚注、代码块、图片的样本文档 → 各块渲染正确；分屏模式下编辑源码，预览随之更新
- [ ] A4 前置 Q-006 完成 → 在编辑器中输入、删除、撤销、重做、跨行选择、复制粘贴、中文输入 → 行为符合预期；按键到出帧 ≤ 33 ms（A2 定案，Q-006 实测回填数字）
- [ ] A5 前置 Q-007 完成 → 配置 provider 后点击「翻译全文」→ 逐段出现译文；中途点击中断 → 已译段落保留、未译段落显示原文；重复翻译同一文档 → 命中缓存不重复请求；导出 `<文档>.zh.md` → 文件为纯译文且原文文件未被修改
- [ ] A6 前置 Q-007 完成 → 断开网络后翻译 → 失败段落保留原文并显示原因与重试入口，不表现为整体失败
- [ ] A7 前置 Q-008 完成 → 切换 light/dark → 界面随之切换且无裸色残留；检查配置目录 → API key 存于配置目录且未进入仓库（`bash scripts/check-secrets` 通过）
- [ ] A8 全程 → 每轮收尾跑 `bash scripts/check-size` 与 `bash scripts/check-secrets` → 均通过

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| gpui-kit 0.x minor 可能破坏 API（当前 0.12，3 个月 12 个 minor） | 风险 | 锁 `^0.12`；gpui-kit 接触面尽量收在 `loommd-app`；升级时按 CHANGELOG 逐项核对 |
| GPUI 快照升级破坏 | 风险 | gpui-kit 对上游 GPUI 采用精确锁版（CI 强制校验），应用侧只需跟随 gpui-kit 版本线，不直接对齐 Zed 上游 |
| 工具链要求随上游上涨（gpui-kit 近期要求 Rust 1.100+） | 风险 | `rust-toolchain.toml` 跟随 gpui-kit 的 MSRV 调整；standards/02 同步修订 |
| Windows 上 IME / 中文粗体实测仍未知（README 宣称 ≠ 实测） | 已消除 | 2026-12-04 Q-002 实测通过：候选窗贴随光标、组字/上屏正确、中文粗体真实字形（见 A2） |
| 对照视图滚动同步的复杂度被低估 | 风险 | 块映射先行（Q-004 纯逻辑可单测）；同步滚动从「按块比例」近似起步，精修后置 |
| 10 万字滚动预算需按 gpui-kit 实测重定 | 已定案 | 2026-12-04 Q-002 实测：滚动帧耗峰值 11.4~13.1 ms（103,994 字符 release），预算定为 ≤16.7 ms（A2）；原 2 ms/帧（cpui CPU 渲染所定）作废 |
| LLM 翻译成本与限流 | 风险 | 块级缓存 + 手动触发 + 可中断；provider 抽象便于换更便宜的引擎 |
| quiet-md 图标与品牌素材不可复制（Nucleo 商业授权） | 风险 | 图标一律走 gpui-kit 内置 Lucide 资产（`assets` feature）；只参考视觉参数（间距/圆角/配色），不提取素材文件 |
| 解析库选型：与 gpui-kit 渲染同源（`markdown` crate mdast）还是独立（pulldown-cmark） | 已定案 | 2026-12-04 Q-003 定 `markdown`（wooorm/markdown-rs 1.0.0）：与 gpui-kit 内部解析同源，块结构与 TextView 渲染天然对齐；mdast 节点自带 `position` 满足映射键与偏移对照（理由与风险见 roadmap §4 决策日志） |
| 术语表 / "不翻译"标记 | 待定 | 进 backlog；触发条件：专有名词误译成为实际痛点 |

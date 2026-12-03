# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-003 解析层 + Q-004 映射与缓存 + Q-005 只读预览视图全部完成**；
  所有者授权"自测合格后主动提交"已固化进 AGENTS.md）

## 当前状态（对照 roadmap 看板）

- **Q-003 ✅**：解析库 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 渲染同源）；`loommd-md`
  自有 AST（块 / 行内 / 样式段，每节点带原文字节范围）+ 双向定位；解析库 panic 转 `ParseError::Panic`。
- **Q-004 ✅**：`split_units`（可翻译叶子块 + 原样保留块）、`content_key`（归一化后 SHA-256 hex）、
  `TranslationCache`（JSON 落盘 + 版本校验）、`plan`（hits / missing，同键只送译一次）。
- **Q-005 ✅**：`loommd <文档.md>` 打开文档，gpui-kit `TextView` 渲染 CommonMark + GFM，可滚动可选中；
  gpui-kit / gpui-fps 挪回 `loommd-app` 的 `[dependencies]`；`xtask samples` 生成 `tmp/samples/sample.md`
  （GFM 全覆盖 + 内联 SVG 图片）与 `long.md`（104,006 字符）。**真机实测（release）**：
  - 渲染：标题 / 粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表三态、表格（左中右对齐）、
    围栏代码块（rust 高亮）、引用、内联 SVG 图片、脚注定义与引用——全部正确。
  - 滚动：104,006 字符双向滚动正常；**帧耗峰值 4.9~6.2ms、P95 ≤ 10.1ms**（预算 16.7ms）；
    MEM 161~164MB 稳定无泄漏。
  - 状态：空态（未打开文档）、错误态（读取失败：原因 + 修复提示）均给出下一步指引；窗口标题随之变化。
  - 实测发现并修复：性能 HUD 默认锚右上会遮挡顶栏开关按钮 → 改锚右下，并按 16.7ms 预算刻度显示。
  - 视觉等级按 standards/10 记 **L1**（待所有者目测，助手不代判"视觉完成"）。
- 看板：Q-001 ~ Q-005 ✅；Q-006 ~ Q-008 未开始。
- git：main，无远端；Q-003 / 授权规则 / Q-004 已提交，Q-005 按授权主动提交。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。
- 门禁本轮实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- Q-003 解析层、Q-004 映射与缓存层、Q-005 预览视图三连落地（详见上）。
- 真机验证手法复用并补充进 P-001（滚动需每次刷新 state、大 delta 限幅、滚到底 DROP 虚高、End 键无效）。
- 所有者授权固化进 AGENTS.md + 决策日志；新增 backlog 三条（换行归一化、文件树与对话框归属）。
- pitfall：P-002（markdown-rs 行为与偏移语义）新增"单元格范围含前导/尾管道"的精确定义。

## 下一步（按优先级，注明阻塞项）

1. **Q-006（编辑器集成）**——无阻塞：gpui-kit `Editor`（等宽 / 行号 / tree-sitter-markdown / 撤销重做），
   与预览组成主窗口；A4「按键到出帧 ≤ 33ms」在此实测回填。**预览视图已就位，可直接做分屏**。
2. **Q-007（翻译闭环）**——Q-003 / Q-004 / Q-005 前置已齐：provider 抽象（ureq，后台线程 + SSE，
   中断 = drop reader）、翻译界面、逐段对照视图、导出 `<文档>.zh.md`。开工前补齐附录 A 的 ureq 版本线。
3. 所有者顺手项（非阻塞）：日常首用原型时拖一下外层三栏分割线确认手感
   （`cargo run -p loommd-app --example q002-probe --release`）；对预览视图做一次目测（standards/10 §5）。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- **文件树侧栏与打开 / 保存 / 导出对话框的归属**：页面清单标 Q-005，看板 Q-005 交付形态未列——已记 backlog，
  待所有者确认归 Q-005 补做还是并入 Q-007。
- Q-007 译文回填策略：译文保留 Markdown 标记（Q-004 按此定哈希键），实际 LLM 输出若丢标记需在 provider 层加固。
- "计划引入"依赖（fluent-bundle / unic-langid、ureq ^3）引入前补齐 standards/02 附录 A；ureq 需核对 MSRV 与最新 minor。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）——对外发布前拍板。
- 远端未建：push 需所有者先建远端仓库并明确授权。
- `markdown` 1.0.0 的 panic 缺陷无修复版；本项目以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-002**：任何解析入口都必须走 `Document::parse` 的 `catch_unwind`；`unist` 的 `offset` 是**字节偏移**；
  TableCell 范围含前导管道、行末单元格还含尾管道（纯内容取其 `Text` 子节点）；Code 的 `value` 无尾换行。
- **P-001**：release 全量编译内存——`RUSTC_WRAPPER= cargo build --release -j 2`；gpui-kit 的 trait 需显式引入
  （`AppContext` / `InteractiveElement` / `Focusable` / `ActiveTheme`）；ResizablePanel 禁用 `.overflow_hidden()`；
  computer-use 实测手法（截图 id 会失效、滚动需刷新 state 等）见坑 5。
- **gpui-fps 的 HUD 默认锚右上**（会遮挡顶栏右侧控件）——本项目锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。

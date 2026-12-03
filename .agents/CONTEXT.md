# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-003 解析层 / Q-004 映射缓存 / Q-005 预览 / Q-006 编辑器 四连完成**；
  所有者授权"自测合格后主动提交"已固化进 AGENTS.md）

## 当前状态（对照 roadmap 看板）

- **Q-003 ✅**：`markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 渲染同源）→ 自有 AST + 原文字节范围
  双向定位；解析库 panic 转 `ParseError::Panic`。
- **Q-004 ✅**：`split_units`（可翻译叶子块 + 原样保留块）、`content_key`（归一化后 SHA-256 hex）、
  `TranslationCache`（JSON 落盘 + 版本校验）、`plan`（hits / missing，同键只送译一次）。
- **Q-005 ✅**：gpui-kit `TextView` 渲染 CommonMark + GFM；`xtask samples` 生成 `tmp/samples/sample.md`
  与 `long.md`（104,006 字符）。真机实测：GFM 全部块渲染正确；10 万字滚动帧耗峰值 4.9~6.2ms（预算 16.7ms）；
  空态 / 错误态齐；HUD 遮挡顶栏问题已修（锚右下 + 16.7ms 预算刻度）。
- **Q-006 ✅**：左编辑器（gpui-kit `Editor`：等宽 / 行号 / tree-sitter-markdown / 内置撤销重做）
  右预览的 `h_resizable` 两栏；预览随编辑 **200ms 防抖**同步。真机实测（release）：
  - 撤销 `Ctrl+Z` / 重做 `Ctrl+Y`（Windows 键位）生效；输入、删除、中文输入（直通路径）生效并同步预览；
    跨行选择与复制粘贴生效（a11y 不暴露选中文本，精确语义未核验）。
  - 按键性能：863 字符文档 FRAME 2.7~2.8ms / P95 ≤ 5.0ms；**10 万字连按 20 键 FRAME 峰值 22.7ms
    （< 33ms 预算）但 P95 36.2ms、DROP 99%**——根因在 gpui-kit `Editor` 重绘 + 高亮，非本项目代码。
  - 实测暴露并修复：预览每次按键全量重解析 → 10 万字 FRAME 37.2ms / P95 90.9ms 超预算 → 加防抖。
  - IME 组字路径沿用 Q-002 结论，本轮未复测（computer-use 禁用 Windows 键切输入法）。
- 看板：Q-001 ~ Q-006 ✅；**Q-007、Q-008 未开始**。视觉等级：编辑器 / 预览 / 分屏均记 L1（待所有者目测）。
- git：main，无远端；Q-003 / 授权规则 / Q-004 / Q-005 已提交，Q-006 按授权主动提交。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。
- 门禁本轮实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- Q-003 / Q-004 / Q-005 / Q-006 四个任务落地并各自真机验证（详见上）。
- 沉淀 P-002（markdown-rs 行为与偏移语义）、P-003（编辑器集成与按键性能实测），并补充 P-001 的
  computer-use 手法（截图 id 失效、滚动需刷新 state、滚到底 DROP 虚高、TextView 不响应 End）。
- backlog 新增四条：换行归一化、文件树与对话框归属、分屏滚动同步、（另见 roadmap §3）。

## 下一步（按优先级，注明阻塞项）

1. **Q-007（翻译闭环）**——Q-003 / Q-004 / Q-005 / Q-006 前置全部就绪，无阻塞：
   provider 抽象（ureq，后台线程 + SSE，中断 = drop reader）、翻译界面、逐段对照视图（用
   `split_units` + `plan` + `TranslationCache`）、导出 `<文档>.zh.md`。开工前补齐附录 A 的 ureq 版本线。
   对照视图的滚动同步从"按块比例"近似起步（方案 §6 风险项）。
2. **Q-008（打磨）**：主题切换、配置、i18n、`xtask bench` 预算判定（滚动 16.7ms / 按键 33ms）。
3. 所有者顺手项（非阻塞）：对编辑器 / 预览 / 分屏做一次目测（standards/10 §5，助手不代判"视觉完成"）；
   日常首用原型时拖一下外层三栏分割线确认手感。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- **文件树侧栏与打开 / 保存 / 导出对话框的归属**：页面清单标 Q-005，看板未列——已记 backlog，待所有者确认。
- **保存功能**：方案 §2 范围内但 Q-005 / Q-006 交付形态均未列，编辑器改动目前不落盘——待所有者确认归哪一轮。
- Q-007 译文回填策略：译文保留 Markdown 标记（Q-004 按此定哈希键），LLM 输出若丢标记需在 provider 层加固。
- "计划引入"依赖（fluent-bundle / unic-langid、ureq ^3）引入前补齐 standards/02 附录 A；ureq 需核对 MSRV。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-003（Q-006 新增）**：编辑 → 全量重建派生视图必须防抖（10 万字每键重解析 = FRAME 37ms 超预算）；
  Windows 重做是 `Ctrl+Y`；a11y 不暴露编辑器选中文本；性能结论必须写"文档规模 + 峰值/P95/DROP"。
- **P-002**：解析入口必须走 `Document::parse` 的 `catch_unwind`；`offset` 是**字节偏移**；
  TableCell 范围含前导管道、行末单元格还含尾管道；Code 的 `value` 无尾换行。
- **P-001**：release 全量编译用 `RUSTC_WRAPPER= cargo build --release -j 2`；gpui-kit 的 trait 需显式引入
  （`AppContext` / `InteractiveElement` / `Focusable` / `ActiveTheme`）；ResizablePanel 禁用 `.overflow_hidden()`；
  computer-use 手法见坑 5。
- **gpui-fps 的 HUD 默认锚右上**（遮挡顶栏右侧控件）——本项目锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。

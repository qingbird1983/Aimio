# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-003 解析层完成**——解析库选型定案 + `loommd-md` 实现与测试全绿；
  Q-004 与 Q-006 解锁）

## 当前状态（对照 roadmap 看板）

- **Q-003 ✅ 完成（2026-12-04）**：
  - 解析库定案 **`markdown`（wooorm/markdown-rs）1.0.0**：与 gpui-kit 渲染同源（gpui-kit 内部即
    `to_mdast` + `ParseOptions::gfm()`）、已在依赖树、MIT、`ParseOptions::gfm()` 一次覆盖
    表格/任务列表/删除线/脚注/字面自动链接。否决 pulldown-cmark（事件流需自建树、与 TextView 不同源）。
  - 交付：`crates/loommd-md` —— `Document::parse` / `blocks()` / `slice()` / `node_at()` /
    `block_at()`，自有 `Node` + `NodeKind`（块 / 行内 / 样式段，每节点带原文字节范围）；
    解析库 panic 以 `catch_unwind` 转 `ParseError::Panic`。
  - 自验：13 项集成（`tests/parse.rs`）+ 4 项单元 + 1 项 doctest 全绿；覆盖 CommonMark 基础、
    GFM 四项、整树范围切片回原文、中文/emoji 多字节偏移、CRLF、空文档、panic 输入。
  - 文档回填：roadmap §4 决策日志、standards/02 附录 A（已准入）、方案 §6（选型待定 → 已定案）、
    `crates/loommd-md/README.md`。
- 看板：Q-001 ✅；Q-002 ✅；**Q-003 ✅**；Q-004 ~ Q-008 未开始。依赖顺序解锁 Q-004 ∥ Q-006。
- git：main，无远端；本轮 Q-003 已提交（`e54531c`）。**所有者 2026-12-04 授权：每轮自测合格后主动提交，
  不必逐次询问**（已写入 AGENTS.md 授权边界）；推送 / 开 PR / 发布 / 改仓库设置仍须明确授权。
- 质量门禁本轮实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- 解析库选型定案并落三处文档（决策日志 / 依赖准入表 / 方案风险项）。
- 实现 `loommd-md`：自有 AST（不向上层泄漏 mdast 类型）+ 字节范围双向定位 + panic 防护。
- 测试锁定解析库行为：offset 为**字节偏移**、TableCell 范围含管道符、Code 的 `value` 无尾换行、
  `markdown` 1.0.0 在 `"a\n===\n---\nb\n==="` 上 panic。
- 沉淀 `.agents/pitfalls/P-002-markdown-rs-解析行为与偏移语义.md`（4 条坑）。

## 下一步（按优先级，注明阻塞项）

1. **Q-004（`loommd-translate`：块切分 + 内容哈希键 + 失效判定 + 译文缓存）**——Q-003 已解锁，无阻塞。
   开工前按 standards/02 附录 A 补齐 serde / serde_json 的版本线与许可证。
   待定设计点：哈希键取**原文切片**还是**可见文字**（前者含标记、改动即失效；后者容忍纯标记改动）——
   建议按"块原文切片 + 归一化空白"起步，实测翻译缓存命中行为后再定。
2. **Q-006（编辑器集成）**可并行：gpui-kit `Editor`（等宽/行号/tree-sitter-markdown），
   A4 按键到出帧 ≤ 33ms 在此实测回填。
3. 所有者顺手项（非阻塞）：日常首用原型时拖一下外层三栏分割线确认手感
   （`cargo run -p loommd-app --example q002-probe --release`）。
4. git：每轮自测合格后主动提交（已授权）；推送需所有者先建远端并另行授权。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- Q-004 哈希键的输入定义（原文切片 vs 可见文字 vs 归一化空白）——Q-004 开工时定并记决策日志。
- "计划引入"依赖（serde / serde_json、fluent-bundle / unic-langid、ureq ^3）引入前补齐 standards/02 附录 A。
- ureq 具体版本线（^3 下取最新 minor）与 MSRV 核对——Q-007 引入前确认。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）——对外发布前拍板。
- 远端未建：push 需所有者先建远端仓库并明确授权。
- `markdown` 1.0.0 的 panic 缺陷无修复版；本项目以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-002（Q-003 新增）**：`markdown` 1.0.0 会在个别输入 panic——**任何解析入口都必须走
  `Document::parse` 的 `catch_unwind`**，不得直接调 `markdown::to_mdast`；`unist` 的 `offset` 是
  **字节偏移**（文档写 "character" 易误读），`column` 才是字符数；TableCell 范围含管道符，
  纯内容范围取其 `Text` 子节点；Code 的 `value` 无尾换行。
- **P-001（Q-002）**：release 全量编译内存——`RUSTC_WRAPPER= cargo build --release -j 2`；
  gpui-kit 的 trait 需显式引入（`AppContext` / `InteractiveElement` / `Focusable` / `ActiveTheme`）；
  ResizablePanel 禁用 `.overflow_hidden()`；examples 专用依赖挂 `[dev-dependencies]`。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq（standards/02 选型记录）。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；`SRC_DIRS` 已覆盖 `crates`（examples 在内）。
- 管道（`| tail`）会吃掉真实 exit code——判门禁成败要看退出码或错误行，别只看尾部输出。

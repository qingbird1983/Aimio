# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-003 解析层 + Q-004 映射与缓存层完成**；所有者授权"自测合格后主动提交"
  并已固化进 AGENTS.md；Q-005 ∥ Q-006 解锁）

## 当前状态（对照 roadmap 看板）

- **Q-003 ✅ 完成（2026-12-04）**：解析库定 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 渲染同源）；
  `loommd-md` 产出自有 AST（块 / 行内 / 样式段，每节点带原文字节范围）+ 双向定位
  （`blocks()` / `slice()` / `node_at()` / `block_at()`）；解析库 panic 以 `catch_unwind` 转
  `ParseError::Panic`。13 集成 + 4 单元 + 1 doctest 绿。
- **Q-004 ✅ 完成（2026-12-04）**：
  - `split_units`：递归切到可翻译叶子块（段落 / 标题 / 表格单元格），代码块 / 数学 / HTML / 分隔线 /
    链接定义标为 `Verbatim` 原样保留；单元按原文顺序覆盖全文（块间空行除外）。
  - `content_key`：单元原文切片归一化（CRLF / CR → LF、去首尾空白）后的 SHA-256 hex。
  - `TranslationCache`：内存 + JSON 落盘（格式版本校验；文件缺失视为空缓存）。
  - `plan`：对照缓存给 `hits` / `missing`，同内容键只送译一次（同段不重译）。
  - 13 集成 + 4 单元 + 1 doctest 绿：切分顺序与种类、范围切片回原文、换行风格不改键、标记/内容改动改键、
    改一块只失效该块、块重排译文仍有效、重复块只送译一次、缓存落盘往返 / 缺失 / 版本不符 / 损坏。
  - 设计决策已落 roadmap §4（单元粒度、哈希键定义、缓存格式）；serde / serde_json / sha2 已登记
    standards/02 附录 A（全部 MIT OR Apache-2.0，均已在依赖树）。
- 看板：Q-001 ✅；Q-002 ✅；Q-003 ✅；**Q-004 ✅**；Q-005 ~ Q-008 未开始。依赖顺序解锁 Q-005 ∥ Q-006。
- git：main，无远端；已提交 Q-003 与授权规则修订，Q-004 按授权主动提交。**提交无需再问**；
  推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。
- 门禁本轮实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- Q-003 解析层落地（含选型定案、依赖登记、pitfall P-002）。
- Q-004 映射与缓存层落地（切分 / 哈希键 / 失效判定 / JSON 缓存），并把单元格范围的真实行为补进 P-002。
- 所有者授权固化：AGENTS.md 授权边界改为"自测合格后主动提交"，roadmap 决策日志同步。
- 新增 backlog：仓库换行归一化（`.gitattributes`，当前 `core.autocrlf=true` 且无该文件）。

## 下一步（按优先级，注明阻塞项）

1. **Q-005（只读预览视图，M1 收口）**——Q-003 / Q-004 前置已解除，无阻塞：
   - `loommd-app` 集成 gpui-kit `TextView::markdown`（与 `loommd-md` 同解析库 → 渲染结构与块切分天然对齐）；
     **gpui-kit 从 `[dev-dependencies]` 挪到 `[dependencies]`**（lib 真用后才挂，见 P-001 坑 4）。
   - `xtask samples` 生成样本文档：须覆盖表格 / 任务列表 / 删除线 / 脚注 / 代码块 / 图片（验收 A3）。
   - 验收按 Q 行"交付形态"：打开样本文档渲染正确可滚动；10 万字滚动帧耗 ≤ 16.7ms（Q-002 定案）；
     UI 类交付走 standards/10 交付循环（所有者目测，助手不得代判"视觉完成"）。
2. **Q-006（编辑器集成）**可并行：gpui-kit `Editor`（等宽 / 行号 / tree-sitter-markdown），
   A4 按键到出帧 ≤ 33ms 在此实测回填。
3. 所有者顺手项（非阻塞）：日常首用原型时拖一下外层三栏分割线确认手感
   （`cargo run -p loommd-app --example q002-probe --release`）。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- Q-007 译文回填策略：译文保留 Markdown 标记（Q-004 按此定哈希键），实际 LLM 输出若丢标记，
  需要在 provider 层做校验或提示词加固——Q-007 开工时定。
- "计划引入"依赖（fluent-bundle / unic-langid、ureq ^3）引入前补齐 standards/02 附录 A。
- ureq 具体版本线（^3 下取最新 minor）与 MSRV 核对——Q-007 引入前确认。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）——对外发布前拍板。
- 远端未建：push 需所有者先建远端仓库并明确授权。
- `markdown` 1.0.0 的 panic 缺陷无修复版；本项目以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-002（Q-003/Q-004）**：任何解析入口都必须走 `Document::parse` 的 `catch_unwind`；
  `unist` 的 `offset` 是**字节偏移**（文档写 "character" 易误读）；TableCell 范围含前导管道、
  行末单元格还含尾管道（纯内容取其 `Text` 子节点）；Code 的 `value` 无尾换行。
- **P-001（Q-002）**：release 全量编译内存——`RUSTC_WRAPPER= cargo build --release -j 2`；
  gpui-kit 的 trait 需显式引入（`AppContext` / `InteractiveElement` / `Focusable` / `ActiveTheme`）；
  ResizablePanel 禁用 `.overflow_hidden()`；examples 专用依赖挂 `[dev-dependencies]`。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq（standards/02 选型记录）；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；`SRC_DIRS` 已覆盖 `crates`（examples 在内）。
- 管道（`| tail`）会吃掉真实 exit code——判门禁成败要看退出码或错误行。

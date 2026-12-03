# 路线图：总览

- 状态：草稿
- 日期：2026-12-04
- 关联：[docs/design/plans/phase-1-loommd-mvp.md](../plans/phase-1-loommd-mvp.md)
- 何时读：接手工作、领任务、查决策或风险时——本表是唯一进度看板

## 1. 任务看板（本表是**唯一进度看板**）

> 状态变更同步 CHANGELOG（里程碑条目）与 `.agents/CONTEXT.md`。**最近更新：2026-12-04。**

| 编号 | 一句话目标 | 交付形态 | 自验方式 | 状态 |
|---|---|---|---|---|
| Q-001 | 建立 cargo workspace 骨架并让 CI 可绿 | 根 `Cargo.toml`（members = `crates/*` + `xtask` + `loommd`）+ 各库 crate 的 `src/lib.rs` 空壳 + 入口 `loommd/src/main.rs` + `rust-toolchain.toml` + 每 crate README 说明书 | `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 三条全绿 | ✅ 完成（2026-12-04；三连 + `cargo xtask` alias + check-size/check-secrets 实测通过；gpui-kit 依赖随 Q-002/Q-005 真正使用时挂入） |
| Q-002 | gpui-kit Windows 风险验证：IME 候选窗、中文粗体、长文滚动、三栏嵌套分割 | 基于 gpui-kit `examples/markdown` 改造的原型 + 结论（数据与判断写进本看板备注或方案文档） | 四项各有实测数据与明确结论；并回填 standards/02 HTTP 选型与 standards/10 token 字段；任一项不通过必须给出替代方案或修订方案 | ✅ 完成（2026-12-04，助手真机实测 release 版，三项全过 + 一项部分过：①IME——微软拼音组字串正确显示、**候选窗贴随光标**（组字串正下方，全屏截图核实）、选词上屏无重复丢字；②中文标题/粗体——多级标题、表格内 Bold/Regular 对比、行内粗体均为**真实字形加粗**；③10 万字滚动——103,994 字符 release 实测滚动帧耗峰值 11.4ms（预览）/ 13.1ms（编辑器含语法高亮），均低于 60FPS 帧预算 16.7ms；MEM 载入后 121→滚动 199MB 稳定无泄漏；双向滚动、分栏独立滚动正常、无白屏错位；④分割——嵌套 v_resizable 真拖动实测通过（位移吻合、面板宽度限制生效）、三栏渲染与约束正确，**外层 h_resizable 拖拽手感一项合成鼠标未能触发（自动化局限，非缺陷证据——同一拖拽机制在嵌套 handle 实测可用），留所有者日常首用时顺手确认**。预算修正已落方案 A2/A4；HTTP 选型 ureq 与 token 清单已回填 standards） |
| Q-003 | Markdown 解析层：AST + 原文偏移对照 | `loommd-md` crate + 单元测试 | CommonMark + GFM（表格/任务列表/删除线/脚注）解析用例全过；文字偏移与原文偏移可双向定位 | ✅ 完成（2026-12-04；解析库定 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 渲染同源，见 §4 决策日志）；`Document::parse` 产出自有 AST（块 / 行内 / 样式段，每节点带原文字节范围），`blocks()` / `slice()` / `node_at()` / `block_at()` 覆盖双向定位；解析库 panic 以 `catch_unwind` 转 `ParseError::Panic`。自验：13 项集成 + 4 项单元 + 1 项 doctest 全绿——CommonMark（标题/段落/列表/引用/围栏代码/分隔线/HTML/链接定义 + 粗体/斜体/行内代码/链接/图片）、GFM 四项（表格对齐、任务列表 checked、删除线、脚注定义与引用）+ 字面自动链接；整树每个节点范围切片回原文一致；中文与 emoji 多字节偏移按字节正确；CRLF 源、空文档、panic 输入均有覆盖） |
| Q-004 | 译文块映射层：块切分 + 内容哈希键 + 失效判定 + 译文缓存 | `loommd-translate` 映射层 + 单元测试 | 块切分与哈希键用例全过；原文改动后失效块判定可测；缓存命中可测 | ✅ 完成（2026-12-04；`split_units` 递归切到可翻译叶子块（段落 / 标题 / 表格单元格）并把代码块、数学、HTML、分隔线、链接定义标为原样保留；`content_key` = 原文切片归一化（CRLF/CR→LF、去首尾空白）后的 SHA-256 hex；`TranslationCache` 内存 + JSON 落盘（带格式版本校验、文件缺失视为空缓存）；`plan` 给出 hits / missing 且同内容键只送译一次。自验：13 项集成 + 4 项单元 + 1 项 doctest 全绿——块切分顺序与种类、单元范围切片回原文且互不重叠、换行风格与首尾空白不改键、标记与内容改动改键、改一个块只失效该块、块重排译文仍有效、重复块只送译一次、缓存落盘往返 / 缺失 / 版本不符 / 损坏四种情形。设计决策见 §4 决策日志） |
| Q-005 | 只读预览视图：gpui-kit `TextView` 集成（M1 收口） | `loommd-app` 预览视图 + `xtask samples` 样本文档 | 打开样本文档渲染正确、可滚动；10 万字滚动达 Q-002 实测修正后的预算 | ✅ 完成（2026-12-04；`loommd <文档.md>` 打开文档，gpui-kit `TextView` 渲染 CommonMark + GFM，可滚动、可选中；gpui-kit 从 `[dev-dependencies]` 挪回 `[dependencies]`；`xtask samples` 生成 `tmp/samples/sample.md`（GFM 全覆盖 + 内联 SVG 图片）与 `long.md`（104,006 字符）。真机实测（release 版，助手自动化 + 截图核实）：① 渲染——标题 / 粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表三态、表格（左中右对齐）、围栏代码块（rust 高亮）、引用、内联 SVG 图片、脚注定义与引用全部正确；② 滚动——104,006 字符双向滚动正常，帧耗峰值 4.9~6.2ms、P95 ≤ 10.1ms，均低于 16.7ms 预算，MEM 161~164MB 稳定无泄漏；③ 状态——空态（未打开文档）与错误态（读取失败，给出原因与修复提示）均有下一步指引，窗口标题随之变化。实测发现并修复一处：性能 HUD 默认锚右上会遮挡顶栏开关按钮，已改锚右下并按 16.7ms 预算刻度显示。视觉等级按 standards/10 记 L1（**待所有者目测**，助手不代判） |
| Q-006 | 编辑器集成：gpui-kit `Editor`（等宽/行号/tree-sitter-markdown） | `loommd-app` 编辑器视图 | 撤销重做、等宽、行号、Markdown 语法高亮可用；按键响应达 Q-002 实测修正后的预算 | 未开始 |
| Q-007 | 翻译闭环：provider 抽象 + 翻译界面 + 对照视图 + 导出 | `loommd-app` 翻译界面与对照视图 | 手动译全文/当前段可中断；同段不重复翻译；逐段对照与滚动同步可用；可导出 `<文档>.zh.md`；原文不被改写 | 未开始 |
| Q-008 | 打磨：主题、配置、i18n、性能预算 | 配置/主题/i18n/`xtask bench` | light/dark 可切换；API key 存配置目录且不入库；`cargo xtask bench` 预算判定可跑 | 未开始 |

状态取值：未开始 / 进行中 / ✅ 完成（日期）/ ⏳ 顺延（触发条件）/ 🚫 不做（理由，仅所有者明确否决时使用）。

## 2. Q 任务单与每轮流程（唯一工作单元；T2 起增加 Phase 轨，判定见 standards/00 §4）

- **建单**：每个任务一行（上表）——一句话目标 + 交付形态 + 自验方式；设计有变更先改文档再改码。
- **每轮开工步骤 0 = 债务清点**：过一遍 §3 backlog + CONTEXT 未决 + 上轮移交——逐条裁决"本轮收 /
  移交下轮（注明去向）"；发现过但没人收的债务视为交接事故。
- **每轮收尾**：重写 CONTEXT、沉淀 pitfalls/skills（教训当轮提取）、handoff 仅重大会话、跑 `bash scripts/check-size`。
- **依赖顺序**：Q-002 是其余任务的前置——它验证的是技术栈可行性，结论可能修订方案。
  Q-001 → Q-002 →（Q-003 → Q-004 → Q-005）与（Q-006）可并行 → Q-007 → Q-008。

## 3. Backlog（超范围想法的唯一通道）

> 一切"更好的做法/新功能构想"只记录于此、不实施。
> **暂缓 ≠ 否决**：所有者说"以后再说"记 ⏳（保留 + 触发条件）；只有明确"不做/砍掉"才记 🚫（附理由）。

| 条目 | 状态 | 触发条件 / 理由 |
|---|---|---|
| 数学公式（LaTeX）排版 | 待办 | 外文文档中的公式影响阅读时（排版是独立大工程） |
| Mermaid 图渲染 | 待办 | 文档中 Mermaid 图成为阅读障碍时 |
| 打开即自动翻译（可选开关） | 待办 | 手动翻译体验验证足够后 |
| 术语表与"不翻译"标记 | 待办 | 专有名词误译成为实际痛点时 |
| 查找替换与选区命令（加粗/加链接/翻译选区） | 待办 | 编辑器基本线（Q-006）完成后 |
| 目录/大纲导航 | 待办 | 长文档跳读需求出现时 |
| 代码块内语言高亮 | 待办 | 首轮只做 Markdown 语法高亮；代码块着色按需 |
| 左右分栏对照视图 | 待办 | 逐段对照无法满足比对需求时 |
| macOS / Linux 验证与打包 | 待办 | 所有者拥有对应环境时（代码不写死平台） |
| 许可证与开源方式 | 待办 | 对外发布前（LICENSE 现为"保留所有权利"占位） |
| 应用内更新、系统托盘、原生菜单 | 待办 | MVP 阅读翻译主线验证后，评估 gpui-kit 生态现成能力的接入成本 |
| 仓库换行归一化（`.gitattributes` `* text=auto eol=lf`） | 待办 | 门禁因 CRLF 误报、或换机 clone 后 fmt/clippy 异常时（当前 `core.autocrlf=true` 且无 `.gitattributes`） |
| 文件树侧栏与打开 / 保存 / 导出对话框 | 待办 | 需要多文件浏览或保存时。页面清单把它们标在 Q-005，但看板 Q-005 的交付形态只列预览视图 + `xtask samples`——**归属待所有者确认**（方案 §2 范围内） |

## 4. 决策日志（三行制；不满足 ADR 级别的小决策都记这里）

> 升级 T2 时：标注"难逆转 = 是"的条目迁移为 ADR（见模板 tier2/UPGRADE.md 步骤 5）。

| 日期 | 决策 | 理由 | 难逆转? |
|---|---|---|---|
| 2026-12-04 | Q-004 翻译单元粒度：递归切到"可翻译叶子块"（段落 / 标题 / 表格单元格）；代码块、数学、HTML、分隔线、链接定义不翻译；行内不切分，译文保留 Markdown 标记 | 表格整块翻译会破坏结构，代码与 URL 必须原样保留；行内切分会打碎句子、LLM 难保语序 | 是 |
| 2026-12-04 | Q-004 块内容哈希键 = 单元原文切片归一化（CRLF→LF、去首尾空白）后的 SHA-256 hex；译文缓存 = JSON（`{"version":1,"entries":{"<键>":"<译文>"}}`） | 译文保留 Markdown 标记 → 标记变化可能改变译文，键必须含标记；纯空白 / 换行差异不改语义，归一化避免无谓失效；JSON 是本地小文件、可读可手改 | 是 |
| 2026-12-04 | 所有者授权：每轮自测合格（门禁三连 + check-size + check-secrets）后助手**主动提交**，不必逐次询问；推送 / 开 PR / 发布 / 改仓库设置仍须明确要求 | 减少往返；提交是本地可逆操作，共享状态操作仍需授权。已写入 AGENTS.md 授权边界 | 否 |
| 2026-12-04 | Markdown 解析库定 **`markdown`（wooorm/markdown-rs）1.0.0**，否决 pulldown-cmark | ① 与 gpui-kit 渲染同源——gpui-kit 内部即 `markdown::to_mdast` + `ParseOptions::gfm()`，块结构与 TextView 预览天然对齐（方案 §6 两要求之一）；② 已在依赖树（经 gpui-kit 传递引入，deps 仅 serde + unicode-id），零新增编译单元与版本冲突；③ `ParseOptions::gfm()` 一次覆盖表格 / 任务列表 / 删除线 / 脚注 / 字面自动链接；④ mdast 每节点自带 `position`（line / column / offset），满足偏移对照；⑤ MIT，不触 GPL 红线。pulldown-cmark 出局：事件流需自建树才得 AST，且与 TextView 渲染不同源、对齐需二次映射。风险与对策：1.0.0 在部分输入 panic（wooorm/markdown-rs#275，gpui-kit 亦以 `catch_unwind` 防护）→ `loommd-md` 同样包裹并降级为错误；offset 语义（字节 vs 字符）以测试锁定 | 是 |
| 2026-12-04 | 全部自研，不复制 Winc 代码 | Winc 当前为 GPL-3.0-or-later（0.2.0 前为 Apache-2.0）；保留授权自由；其 AST 抽象围绕自身渲染层设计且缺"译文对照"维度 | 是 |
| 2026-12-04 | 用高层 `cpui` 框架，不用 `cpui-render` 自建 UI 层（**已取代**，见下方框架重选型） | 自建 UI 层是 Winc 的量级（winc-app 单 crate 765 个 Rust 文件）；高层 cpui 提供 40+ 组件、主题、CJK 排版、IME、文件对话框 | 是 |
| 2026-12-04 | 锁 `cpui = "^0.1.3"`（**已取代**，见下方框架重选型） | 官方版本策略：patch 兼容、minor 可能破坏 API；0.1.x 是首个发布系列 | 是 |
| 2026-12-04 | 翻译引擎：可插拔 provider，首发内置 LLM（OpenAI 兼容接口） | 翻译质量是产品命门；该协议可接 DeepSeek / 通义 / Kimi / 本地 Ollama，绕开网络可达性 | 否 |
| 2026-12-04 | 译文呈现：逐段对照为主，可切换仅译文 / 仅原文 | 既能沉浸读中文又能核对质量；左右分栏在窄屏拥挤且滚动同步复杂，后置 | 否 |
| 2026-12-04 | 编辑器：自绘（撤销重做 + 等宽 + 行号 + Markdown 语法高亮）（**已取代**，见下方框架重选型） | cpui 内置输入框无撤销重做、读不到光标与选区、不能设等宽字体，不满足编辑基本可用线 | 是 |
| 2026-12-04 | Markdown 语法范围：CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注） | 覆盖 95% 外文技术文档；公式与 Mermaid 各是独立大工程，进 backlog | 否 |
| 2026-12-04 | 译文落盘：本地缓存（按块内容哈希）+ 可导出译文 MD，绝不覆盖原文 | 同段不重译省 token；原文是唯一真源，译文是派生数据 | 是 |
| 2026-12-04 | 翻译触发：手动一键译全文，可中断，可只译当前段 | LLM 按 token 计费，由用户控制何时花钱；未译段落显示原文不破坏阅读 | 否 |
| 2026-12-04 | 平台：Windows 优先，代码不写死平台 | cpui 两个性能未收敛项均在 Windows 测出；所有者环境为 Windows | 否 |
| 2026-12-04 | 治理级别 T1；代码目录用 cargo workspace（`crates/*` + `xtask`） | 轻量起步；多 crate 分层便于纯逻辑层无窗口单测 | 否 |
| 2026-12-04 | **框架重选型：cpui → gpui-kit `^0.12`**（取代上方"用高层 cpui / 锁 ^0.1.3 / 编辑器自绘"三条） | 三方对比（cpui / gpui-kit / nsh）评估结论：cpui 发布仅一周（0.1.3，321 下载）、无 Markdown 组件与语法高亮、输入框无撤销选区等宽、无网络——原方案最大自研量（自绘编辑器 + 排版层）全在绕其短板；gpui-kit 0.12（3 个月 12 个 minor、68 万下载、Longbridge Pro 商业在用）编辑器/Markdown 渲染/任意嵌套分割/虚拟列表/IME 全部开箱；nsh 能力覆盖但两周 1200 提交狂奔迭代、跨全平台定位对桌面优先项目过剩，且其 GPUI 后端亦基于 gpui-kit（未来引入不堵路） | 是 |
| 2026-12-04 | UI 风格与布局参考 quiet-md（所有者指定） | quiet-md 0.2.0 起采用 shadcn 系设计语言与 gpui-kit 同源、百万字文档实测性能背书、中文 IME 打磨充分（组字崩溃修复、`/` 菜单认拼音）；MIT 许可但构建在裸 GPUI（vendor Zed）上——**学视觉与交互风格，不搬组件代码**；其 `assets/icons/` Nucleo 图标为商业授权禁止提取 | 否 |
| 2026-12-04 | 锁 `gpui-kit = "^0.12"`；上游 GPUI 由 gpui-kit 精确锁定 | 0.x 系列 minor 可能破坏 API，升级跟随 gpui-kit CHANGELOG；应用侧不直接对齐 Zed 上游快照 | 是 |
| 2026-12-04 | HTTP 客户端定 **ureq ^3**（Q-007 引入；否决 reqwest） | 网络固定走后台线程（GPUI 异步模型 + 禁 tokio 运行时红线）→ 同步客户端最贴；SSE 用 `into_reader()` 流式、中断 = drop reader 天然可中断；reqwest 全家已在树中但为 gpui-kit 内部改名包（`gpui-pre-reqwest`，锁 `=0.3.15`，随 assets feature 引入），应用直引会双编译或绑死其发布节奏；详见 standards/02 选型记录 | 否 |

## 5. 风险登记簿

> 2026-12-04 框架重选型（cpui → gpui-kit）后整表重写；原 cpui 六项风险随选型作废。

| 风险 | 等级 | 对策 |
|---|---|---|
| gpui-kit 0.x minor 可能破坏 API（3 个月 12 个 minor） | 高 | 锁 `^0.12`；gpui-kit 接触面尽量收在 `loommd-app`；升级按其 CHANGELOG 逐项核对 |
| ~~Windows IME / 中文粗体实测未知~~ **已消除**（2026-12-04 Q-002 实测：候选窗贴光标、组字/上屏正确、中文粗体真实字形） | — | 已验证；后续回归随 Q-005/Q-006 真实视图自然覆盖 |
| ~~10 万字滚动预算需按 GPU 渲染实测重定~~ **已定案**（Q-002 实测：滚动帧耗峰值 11.4~13.1ms < 16.7ms 预算；预算写入方案 A2/A4） | — | 预算判定进 Q-008 `xtask bench` |
| 对照视图滚动同步复杂度被低估 | 中 | 块映射先行（Q-004 纯逻辑可单测）；同步滚动从「按块比例」近似起步，精修后置 |
| 工具链要求随上游上涨（gpui-kit 近期要求 Rust 1.100+） | 中 | `rust-toolchain.toml` 跟随 gpui-kit MSRV；standards/02 同步修订 |
| quiet-md 图标与品牌素材不可复制（Nucleo 商业授权） | 低 | 图标一律走 gpui-kit 内置 Lucide 资产；只参考视觉参数，不提取素材文件 |
| LLM 翻译成本与限流 | 中 | 块级缓存 + 手动触发 + 可中断；provider 抽象便于换更便宜的引擎 |
| release 全量编译内存峰值高（gpui-component `-j` 全并行时 rustc 进程被杀） | 低 | 编 release 用 `-j 2` 且关 sccache（`RUSTC_WRAPPER= cargo build --release -j 2`）；CI（windows-latest 2 核）天然低并行，不受影响 |

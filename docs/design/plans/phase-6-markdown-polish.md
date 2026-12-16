# Phase 6：Markdown 阅读体验精修（ArcMD 排版 + 能力补齐）

- 状态：全部验收通过（2026-12-16 所有者实机验收通过；阶段报告 [report.md](../specs/phase-6/report.md)）
- 日期：2026-12-16
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [research/12](../research/12-ArcMD与cpui渲染适配评估.md) · [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) · [ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [visual-baseline](../ui/visual-baseline.md) · [typography](../ui/typography.md) · [standards/10](../standards/10-ui-delivery.md) · [architecture/02-app-modules](../../architecture/02-app-modules.md) · [phase-3 合同](phase-3-markdown-upgrade.md)（ArcMD 路径见 `local/paths.md`）
- 何时读：接手 Phase-6 工作、任一工作单元开工前、改阅读区排版 / Markdown 渲染 / 预览交互时

## 1. 目标

把 Markdown 预览从「初步可用」升级到「美观好用」：阅读区排版按 **ArcMD 默认纸面**整体对齐（几何 + 派生色，保留已定稿的语法高亮 / Mermaid 配色 / `==高亮==` 底色），补清 backlog 中全部渲染与交互待办（不含自定义富编辑器），并新增 ArcMD 式阅读字号 / 行距偏好与窄档列宽。

- 给谁用：阅读含代码、公式、图表、表格、HTML 与图片的 Markdown 文档的用户；在意排版观感的所有者。
- 解决什么问题：基础能力已齐但观感仍是「初级可用」——标题 / 粗体字重、引用、表格、代码卡、图片、公式等与 ArcMD 基准有差距；任务勾选不可点、表格不能复制、GIF 不动、锚点与相对链接不能跳转；SVG / Mermaid / LaTeX 子集外只能看回退、脚注多段与公式段落复制等细节缺失；正文字号与行距不能按阅读习惯调整。

## 2. 范围

### 做

| # | 工作单元 | 内容 | 完成判据 |
|---|---|---|---|
| W0 | 地基与规格定稿 | ① 《ArcMD 排版对照设计稿》（`specs/phase-6/00-w0-foundation.md`）：逐项列「当前值 → ArcMD 值 → 目标值」（几何 / 派生色 / 字重 / 行内 / 代码卡 / 表格 / 图片 / 公式 / Callout / kbd / 上下标 / 页尾 / 字号行距缩放规则），列明保留项（语法高亮 token、Mermaid 配色、`==高亮==` 底色、自研表格智能列宽），交所有者定稿；② 排版比例化：`document_theme` 规格表改为可由阅读偏好（字号 / 行距）推导的排版上下文（`ReadingStyle`），各块渲染 / `md_window` 估算 / **译文预览（`translate_view` / `RowWindow` / `estimate_row`）** / 分栏同源消费，默认值零漂移；③ 配置 schema 升版（v7，当前为 v6）：`reading_font_size`（12–28，默认 16，步进 1）、`reading_line_height`（1.2–2.2，默认 1.625，步进 0.1）、`body_width` 增 `Narrow`（680），旧配置迁移 + 中英 `.ftl` 文案；④ 文档漂移修正：`visual-baseline.md` 改以 ArcMD 纸面为新基准并记逆转变更，修正 Wide 1020/1040 注释及 visual-baseline 与代码常量漂移；⑤ 样本文档与离屏 shot 基准补齐（全块排版样本、亮暗、字号/行距极端值） | 设计稿所有者确认；配置读写 / 迁移 / 默认值测试；规格随参数变化的单测；旧测试零回归；门禁绿 |
| W1 | ArcMD 排版精修落地 | ① 基础块与行内：标题字重 400、粗体 600、引用文字 Caption 色与竖线几何、行内码 0.875em + 圆角 4 底色、链接 Accent、`==高亮==` 圆角 2（底色保留）、分隔线 25+gap、页尾留白 140、图片圆角 8/阴影/上 16 下 18/最大宽=正文列宽/图注居中、公式块 19.36 + 上下 18、行内公式 1.1em；② 代码块 ArcMD 静态阅读态：圆角 12、卡头底色 + 1px 分隔线、左缩进 56/右 18/上 48/下 22、阴影、语言 pill 与复制/折行胶囊按钮、hover 边框过渡（无交通灯/折叠）；③ 表格派生色按 ArcMD（表格线/表头色/表头字重 500/无斑马纹），**保留自研内容量权重智能列宽（≤5 列铺满、>5 列最小 9em 横滚）**；④ 字号/行距缩放按 W0 设计稿 §1-C1 确认口径生效，原文与译文预览同源（译文页首页尾/行高/公式与原文一致） | 每类块布局测试 + 亮暗与极端字号 shot（含译文预览 `preview+translation`）+ 长文档帧预算 16.7ms 不破 + 所有者实机目测 |
| W2 | 排版偏好设置 UI | 设置›外观›文档新增「正文字号」滑杆（12–28）、「行距」滑杆（1.2–2.2）、正文宽度四档（窄 680 / 标准 820 / 较宽 1040 / 全宽）；实时生效并持久化；**原文预览与译文预览（仅译文/对照）同步生效**；中英双语文案；离屏测试 | 设置项读写/热更新测试 + 离屏 shot（含译文预览）+ 所有者实机目测 |
| W3 | 阅读交互补齐 | ① 任务列表勾选回写：点击 `☐`/`☑` 等长替换 `[ ]`↔`[x]`（原文偏移不漂移），改内存原文并标脏，保存时写回（不自动写盘），分栏同步；② 表格复制（TSV）：悬停表格出现复制按钮，复制表头+数据纯文本 TSV（不含 Markdown 标记），成功态反馈；③ 文内标题锚点跳转（`#slug` 按 GitHub 标题规则，复用大纲平滑滚动）+ 相对路径 `.md` 链接打开（支持 `path.md#anchor`，目标存在才打开）；④ GIF 动画播放：可见时按帧延迟循环播放、不可见停播、缓存上限、`reduce_motion` 时停在首帧 | 行为测试 + 离屏交互脚本/shot + 所有者实机 |
| W4 | 细节补齐与提示块 | ① 脚注：定义内多段/列表完整块级渲染、同一脚注多次引用逐个 `↩` 回链、`sub`/`sup` 按 ArcMD 0.72em + 基线偏移；② HTML：`align` 跨 Markdown 顶层块传播（明确闭合边界）、`<table>` 解析为表格（复用自研表格渲染）、`kbd` 改 ArcMD 键帽样式；③ 表格单元格内行内公式自绘混排（行高实测）、超大表行虚拟化（按可视区渲染行）；④ 含行内公式段落自绘行内选区 + Ctrl+C 复制（复制段落原文，公式保留原写法）；⑤ GitHub Callout：`> [!NOTE]` / `[!TIP]` / `[!IMPORTANT]` / `[!WARNING]` / `[!CAUTION]` 5 调样式（ArcMD 色板，支持自定义标题与内部子块） | 各项单测/布局测试 + shot + 翻译块切分与缓存键零回归 + 所有者实机目测 |
| W5 | 子集扩展 | ① SVG：`A` 圆弧、内嵌 CSS 类与 `#id` 选择器、`<use>`/`<symbol>`、线性/径向渐变、`<marker>` 箭头；② Mermaid：新增 `classDiagram`、`stateDiagram-v2`、`erDiagram`（解析/布局/绘制自研，缓存与失败回退沿用现有机制）；③ LaTeX：按 plinth 上游（Apache-2.0）完整 math 命令表逐项对照补齐本仓未收的命令/符号/环境，子集外仍回退源码/原文 | 样本覆盖 + 单测/shot + 回退行为保留 + 性能不回归 + 所有者实机目测 |

> 实施顺序：W0 → W1 → W2 → W3 → W4 → W5；全部工作单元均在本轮完成，不预设缩减。
> 每单元完成后过门禁并按其完成判据自验；UI / 视觉项过 standards/10 交付循环（所有者实机目测）。

### 不做（明确排除；纳入须先修订本合同并经所有者确认，架构级影响另按 adr/README 立 ADR）

- 自定义富编辑器（源码视图行号 + 语法高亮）：独立工程量，保留 backlog；本轮源码视图仍用 cpui textarea。
- 表格复制 Markdown 源格式（本轮只做 TSV）；代码块交通灯与折叠/高度控件（ArcMD 编辑态能力，本仓预览无对应交互）。
- Mermaid 其余图类型（gantt / mindmap / journey / timeline / gitGraph 等）仍回退源码，记 backlog 顺延。
- 排版偏好扩展：整页缩放、纸张预设、`style.json` 自定义热加载、字体族切换（serif/kai/mono）、列宽连续滑杆——记 backlog 顺延；本轮只做字号/行距滑杆与窄档 680 列宽。
- 重定语法高亮 token、Mermaid 配色、`==高亮==` 底色（保持已定稿）；回退表格智能列宽为 ArcMD 宽表策略。
- 替换 markdown-rs 解析库；不新增外部依赖（确需新增须先登记附录 A）；不引 tree-sitter/katex-rs/pele-rs/resvg/image 大包。
- 发布准备（Q-098、CI、安装包/更新 UI）与其余既有 backlog。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 排版基准切换为 ArcMD 纸面 | 设计稿逐项对照后把 `document_theme` 规格表对齐 ArcMD（几何 + 阅读区派生色）；`visual-baseline.md` 改写并记逆转变更；已定稿色表保留 | 所有者在 grilling 选定「纸面整体对齐」；ArcMD 与现色板同为飞书同源色系，迁移成本低 |
| 排版规格由固定常量改为按偏好推导 | 排版上下文承载字号/行距，各块渲染与 `md_window` 估算同源消费；默认值与现状一致 | 字号/行距偏好必须全局一致，高度估算与译文/分栏/宫格快照不飘 |
| 表格保留自研智能列宽 | 只换派生色与表头字重，不动内容量权重列宽、≤5 铺满、>5 横滚 | 所有者要求保留；已实机验收通过 |
| 交互与能力补齐按子系统分批（W3/W4/W5） | 每批独立可验收、可回退；子集外保持回退；单文件 600 行内拆模块 | 降低大范围风险；维持环节可替换 |
| 公式段落复制用自绘选区 | 选区命中/高亮/复制在公式行内渲染层内实现，复制段落原文 | 兼顾观感与可用性（所有者 Q11 选定） |
| 设计稿先行 | W0 规格对照设计稿所有者定稿后才动渲染实现 | 视觉类验收口径（standards/10 + P-001） |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Phase-6 合同 | 本文件（W0~W5） | 两轮 grilling 收敛 + 所有者确认 | [roadmap §1](../roadmap/00-roadmap.md) |
| W0 | 对照设计稿 + 排版比例化 + 配置 v7 + 文档修订 + 样本基准 | 单测 + 迁移测试 + shot + 门禁 + 所有者确认设计稿 | [roadmap §1](../roadmap/00-roadmap.md) |
| W1 | ArcMD 排版精修（基础块/行内/代码卡/表格/图片/公式） | 布局测试 + 亮暗 shot + 性能守卫 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W2 | 排版偏好设置 UI（字号/行距/四档列宽） | 设置读写/热更新测试 + shot + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W3 | 交互补齐（任务勾选 / 表格复制 / 锚点与相对链接 / GIF） | 行为测试 + 交互脚本/shot + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W4 | 细节补齐与 Callout（脚注/HTML/表格/公式选区/kbd） | 单测 + 布局测试 + shot + 回归 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W5 | 子集扩展（SVG / Mermaid / LaTeX） | 样本 + 单测/shot + 回退 + 性能 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。
> 阶段报告写 `docs/design/specs/phase-6/report.md`。

- [x] A1（一票否决）门禁（2026-12-16 全绿）：`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` / `cargo check --workspace --all-targets` / `cargo test --workspace --locked` / `bash scripts/check-size` / `bash scripts/check-secrets` 全绿。
- [x] A2 W0 地基：《ArcMD 排版对照设计稿》所有者定稿；配置 v7 迁移/默认值/读写测试通过；排版上下文与 `md_window` 估算随偏好联动且默认零漂移；**译文预览接线（`translate_view` / `RowWindow` / `estimate_row` 消费同一排版上下文，无写死旧数值）**；`visual-baseline.md` 与注释漂移修正完成；样本与 shot 基准可用（含译文预览页）。（2026-12-16 自验完成）
- [x] A3 W1 排版精修：基础块/行内/引用/图片/公式/页尾按设计稿落地；代码块 ArcMD 静态阅读态（卡头/缩进/pill/hover）；表格派生色对齐且自研智能列宽保留；亮暗与字号/行距极端值 shot 通过（原文与译文预览同源一致）；长文档帧预算不破 16.7ms；所有者实机目测通过。（2026-12-16 所有者目测通过；返工：代码卡外框被卡头盖住，已叠层修复 `a06a5ef`）
- [x] A4 W2 偏好设置：外观页字号/行距滑杆与四档正文宽度可用、实时生效并持久化；**原文预览与译文预览（仅译文/对照）同步生效**；中英双语文案齐备；所有者实机目测通过（2026-12-16）。
- [x] A5 W3 交互：任务勾选等长替换、标脏、保存写回且偏移不漂移；表格复制 TSV 含表头且成功态可见；`#锚点` 跳转与相对 `.md` 链接打开（含 `#anchor`）；GIF 可见循环、`reduce_motion` 停首帧；行为测试 + 所有者实机通过（2026-12-16）。
- [x] A6 W4 细节与 Callout：脚注多段/多回链、sub/sup 偏移、HTML align 跨块、HTML table 复用表格渲染、kbd 键帽、单元格公式混排、大表行虚拟化、公式段落自绘选区复制、5 调 Callout 均可用；翻译块切分与缓存键零回归；所有者实机通过（2026-12-16）。
- [x] A7 W5 子集扩展：SVG 圆弧/CSS 类/use/渐变/marker/symbol、Mermaid class/state/er、LaTeX 按 plinth 上游补齐并保留回退；性能不回归；所有者实机通过（2026-12-16）。
- [x] A8（一票否决）回归与文档同步：既有预览/译文/分栏/宫格快照/编辑/翻译链路零回归；无未登记新依赖；合同 A2~A7 全部勾选；阶段报告 `specs/phase-6/report.md` 定稿；`visual-baseline.md`、`pages.md`、`architecture/02-app-modules.md`、CHANGELOG、CONTEXT、roadmap 看板同步（2026-12-16 完成；见 [report.md](../specs/phase-6/report.md)）。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 字号/行距缩放影响所有块、窗口化估算、译文/分栏/宫格快照 | 风险 | 单一排版上下文 + 布局测试 + 亮暗与极端参数 shot + 16.7ms 帧预算守卫 |
| ArcMD 细节与 cpui rich_text 能力差距（字重 400/600、行内码底色圆角、链接色、kbd、自绘选区） | 风险 | W0 spike 验证；缺 API 按 ADR-0001 走本地小补丁并登记 |
| 切换阅读基准改变已定稿的 `visual-baseline` 口径（逆转变更） | 决策 | 决策日志登记；设计稿列明保留项（语法高亮/Mermaid/`==高亮==`/表格智能列宽） |
| 新能力扩大渲染与交互复杂度（大表虚拟化、自绘选区、三种新图类型） | 风险 | 环节隔离、失败回退保留、单文件 600 行拆模块、按 W 独立验收 |
| plinth（Apache-2.0）/ ArcMD（只参考规格）许可纪律 | 风险 | 保留来源与许可声明；不复制 ArcMD Go 代码；Winc 仍只读 |

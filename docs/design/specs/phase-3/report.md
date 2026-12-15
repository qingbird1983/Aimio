# Phase 3 阶段进度报告（写给非技术读者）

- 日期：2026-12-15
- 本阶段目标（一句话）：把预览从「基础 Markdown」升级为能阅读含代码、公式、图表、HTML 片段、在线图片与复杂表格的文档，并且渲染层拆成可单独替换的环节、只新增两个小依赖。

## 完成了什么（3~5 条，无行话）

- **渲染层地基（W0）**：预览按内容类型拆成各自独立的环节（代码、公式、图表、HTML、图片、脚注、表格等），以后改某类块的样式或实现不用动其他块；排版尺寸与颜色集中到一张规格表，并由所有者对照截图定稿；样本文档与性能基准工具就位。
- **代码与公式（W1、W2）**：代码块有了自己实现的语法高亮（常用语言 + 原版 8 种，未知语言退回纯文本）、标题栏、复制按钮、行号与折行/横滚切换；公式支持常用 TeX 写法，块级居中、行内不撑行高，不支持的写法回退显示源码；随包附带开源 Math 字体（OFL 许可）。
- **图表与图片（W3）**：Mermaid 流程图/时序图/饼图、本地 SVG 基础图形、GIF 首帧、远程图片（后台下载、磁盘缓存与清理、沿用代理）都能显示，超出能力范围的内容会显示原因或占位；验收反馈后修好了目录跳转偏位、时序图缺底框、HTML 内嵌图片不下载与徽章渐变等问题。
- **HTML、脚注、引用与高亮（W4）**：文档里的 HTML 按白名单显示（支持对齐与暗色图片源，未知标签保留文字、不执行脚本）；脚注可点编号跳到定义、再点回链跳回；引用式链接/图片正常渲染；`==高亮==` 有亮暗底色。
- **表格与图片查看器（W5）**：表格支持单元格富文本、智能列宽（≤5 列铺满页宽、>5 列保持可读最小列宽并横向滚动）、列竖线与清晰表头边线；点击图片打开全窗查看器，可滚轮/按钮 1~3 倍缩放、拖动平移，Esc/点遮罩/关闭按钮退出。
- **自检与文档**：新增按功能分组的离屏集成测试（代码块、公式、图表图片、W4 内容、W5 表格与查看器）与单元测试（当前 lib 147 例），全部通过；架构、规范、pages、路线图、CHANGELOG、交接卡与本报告同步。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1（一票否决）门禁 | 通过 | `fmt --check` / `clippy --workspace --all-targets -D warnings` / `check --workspace --all-targets` / `test --workspace --locked` 全绿；`check-size` 仅既有 briefs/tmp 软提醒；`check-secrets` 通过。 |
| A2 W0 地基 | 通过 | 分发器 + 环节模块落位，既有渲染测试零回归；解析扩展（公式/高亮/脚注与引用）有单测，块切分/缓存键与原文偏移不漂移；排版规格表 2026-12-15 所有者 shot 目测确认；附录 A 仅新增 `gif`/`roxmltree`，plinth 与 KaTeX 许可声明齐备；样本可生成可离屏渲染。 |
| A3 W1 代码块 | 通过 | 自研词法高亮覆盖常用语言与原版 8 种，未知语言回退；2 行及以上行号不进复制；复制纯代码成功态；默认软折行 + 按块会话内记忆横滚；语言标签；高亮配色经所有者实机目测定稿；长代码性能不回退。 |
| A4 W2 公式 | 通过 | TeX 子集块级/行内渲染正确、子集外回退源码/原文；KaTeX 字体（OFL 1.1）随包加载；单测 + shot + 2026-12-15 所有者实机目测通过；长文档帧预算不回归；未引 katex-rs/quick-xml。 |
| A5 W3 Mermaid + 图片 | 通过 | 自研 Mermaid 子集（flowchart/sequence/pie）渲染与缓存生效、失败显示原因 + 源码；SVG 子集可显示、子集外占位；GIF 首帧可显示；远程图片经 `aimio-update` 真实下载与磁盘缓存/代理链路实机验证，非 http(s)/超限/失败路径有测试；网络红线不变；未引 pele-rs/resvg/image；2026-12-15 所有者实机目测通过（反馈修正后复测通过）。 |
| A6 W4 HTML/脚注/引用/高亮 | 通过 | 白名单标签、align 传播、picture 暗色源、未知标签保文字、不执行 CSS/脚本；脚注上标 + 文末定义 + `↩` 回链 + 点击滚动；引用式链接/图片解析正确；`==高亮==` 样式正确且翻译切分/缓存零回归；单测 + shot + 2026-12-15 所有者实机目测通过。 |
| A7 W5 表格 + lightbox | 通过 | 单元格富文本、内容量权重列宽（≤5 列铺满页宽、>5 列最小 9em 横向滚动不裁切）、GFM 对齐、列竖线与表头边线（`table_border` 定稿）；lightbox 打开/关闭（Esc/遮罩/按钮）、滚轮与按钮 1x~3x 缩放、放大后拖动平移；布局测试 + shot + **2026-12-15 所有者实机目测验收通过**。 |
| A8（一票否决）回归 | 通过 | 既有预览/译文/分屏/宫格快照/编辑/翻译链路测试零回归；长文档 `long.md` 离屏基准 preview steady p50 1.3 / p95 1.4 / max 1.6ms（预算 16.7ms，W0 基线 p50 1.2 / p95 1.9 / max 2.3ms；open 12.8ms vs 基线 16.9ms）；翻译块切分与缓存键不漂移（W0 回归单测）；仓内未新增未登记第三方 crate（仅 `gif`/`roxmltree`）。 |
| A9 文档同步 | 通过 | architecture/02 目录树与接缝、architecture/overview 差异清单、research/11 与 12、ADR-0004（ADR-0003 已标被取代）、standards/02 附录 A、pages.md 预览等级、CHANGELOG、CONTEXT、本报告定稿；`THIRD-PARTY-NOTICES.md`、`licenses/plinth/`、KaTeX `OFL.txt` 落位。 |

## UI 走查（仅启用 standards/10 且本阶段含 UI 交付时必填；其余写"不适用"）

| 页面/视图 | 目标等级 | 达成等级 | 走查清单（10 §6） | 所有者目测 |
|---|---|---|---|---|
| 主窗口:预览视图（代码块/公式/图表图片/HTML/脚注/高亮/表格/lightbox，W0~W5） | L2 | L2 | 自动化布局测试、离屏 shot 与门禁全过；各项反馈修正后复测正常 | 2026-12-15 通过（W0 排版/W1 配色/W2 公式/W3 图表图片/W4 内容/W5 表格与 lightbox） |

> 宣称 L3 的页面：目标等级未达成或走查未全过 = 一票否决，不得打 `phase-N.end`。

## 架构接缝核对

- 渲染层已按 `architecture/02` 目标态拆为分发器 + 环节模块（`code/math/mermaid/html/md_image/footnote/table/lightbox`），`md_view` 只做块分发，排版常量集中在 `document_theme`（`TableSpec`/`DocumentColors`/`TYPOGRAPHY` 等），与接缝表一致。
- `aimio-update` 新增 `remote_image` 下载模块，网络仍只在 `aimio-translate`/`aimio-update`；`aimio-app` 只消费其结果；未改配置 schema、未新增 crate。
- `lightbox` 以 `App.lightbox` 根层遮罩 + 模态快捷键门控接入，`CodeCtx` 传递引用，未把状态塞进图片环节；`table.rs` 取代旧 `md_extra::render_table`。
- 发现偏差已修订文档：`architecture/02` 补 W5 模块与接缝、`architecture/overview` 补 Phase-3 渲染能力增强差异清单。

## 体量核对（standards/04 §7）

- 活文档：本阶段新增 8 篇（phase-3 合同、设计稿 00~05、本报告）/ 总数 38 篇（软上限 150）；超限篇目：无。
- 账本：ADR 新增 2 篇（ADR-0003、ADR-0004；INDEX 已更新：是）；research 新增 2 篇（11、12）。
- .agents/：工作文件数 2（上限 10）；CONTEXT 行数：≤150。
- 代码：新增 >600 行文件：无（check-size 通过）。
- 依赖：新增 2 个（`gif` 0.14.2、`roxmltree` 0.20.0；准入表附录 A 已更新：是）。
- tmp/：文件数 93（>20 既有提醒，不入库）。
- 豁免登记：`govern verify` 的 `.zcode` 目录既有豁免；不做项（FPS HUD、Q-076 旧缓存迁移）无豁免。

## 规范复查（standards/09 四问，逐篇结论）

- 有漏洞吗：本阶段暴露三处机制缺口并当轮补齐——① `scripts/check-secrets` 未排除 `target/` 构建产物，会扫描 cargo 产出的 800+ JSON 并卡住 → 已把 `target/` 加入排除；② 路线图混入实现过程流水账、无规则拦截 → 在 roadmap 顶部立「看板规则（防流水账）」并同步 standards/06 §4、standards/08 §6 与 AGENTS.md；③ `scripts/check-size` 账本检查写的是旧路径 `docs/adr`、`docs/research`（实际在 `docs/design/` 下），账本统计恒 0 且超长不拦截 → 已改为实际路径，ADR/research 单篇行数上限开始生效（当前全部合规）。其余篇目无发现。
- 过严吗：无新发现（无新增豁免登记；单文件 600 行、活文档 300 行、CONTEXT 150 行上限靠拆分与精简守住）。
- 过松吗：W3 与 W5 都在所有者实机目测阶段发现自动化测试未覆盖的问题（目录跳转偏位/HTML 图片/徽章，表格列宽与表头边线），说明 standards/10「所有者目测为必需环节」的定位有效，不改规范；已沉淀 P-018~P-021 四条坑与回归断言。
- 冗余或矛盾吗：看板防流水账规则在 roadmap 顶部是操作细则、在 06/08/AGENTS 是入口指针，口径一致无两份真源；`pages.md` 与设计稿验收状态已同步。无发现。

## 已知问题与风险

- **已知限制（转入 backlog 未实现）**：SVG 圆弧/`use`/CSS 类、Mermaid 子集外图类型、LaTeX 子集外命令、HTML align 跨 Markdown 顶层块、脚注定义多段/列表与多次引用回链、`sub/sup` 基线偏移、表格单元格行内公式/HTML `<table>`/大表行虚拟化、含行内公式段落选区复制。
- **发布外部条件（顺延）**：Q-098（CI 可构建性与更新源指向原项目）依赖远端仓库与发布地址确认；Phase-1 §10 卸载式清理因应用未安装过 blocked。
- **框架约束**：cpui `ui.image` 转场首帧不渲染；目录面板停靠需窗口宽 ≥1660。
- **性能余量**：长文档预览稳态 p95 1.4ms，距 16.7ms 预算充足；首次打开 ~12.8ms。
- **维护风险**：`docs/architecture/02-app-modules.md` 已 299 行（上限 300），下阶段新增模块说明需先精简/拆分；`briefs/` 与 `tmp/` 超软上限为本地目录既有提醒。

## 对下阶段的影响

- Phase-3 A1~A9 全部通过，阶段可结项；渲染升级（W0~W5）全部落地，路线图当前无进行中任务。
- 后续按所有者从 backlog 指派任务：功能面（仓库管理第二场景、设置独立窗口、表格复制等）与发布准备（Q-098、安装包/文件关联、更新 UI）互不阻塞；渲染扩展（SVG/Mermaid/LaTeX 子集、HTML table 等）可按环节独立进行，样式调整只改 `document_theme`。

## 文档更新清单

- `docs/design/adr/ADR-0003-markdown-rendering-upgrade.md`、`ADR-0004-self-built-markdown-upgrade.md`、`adr/README.md`：渲染升级路线与被取代状态。
- `docs/design/research/11-markdown-rendering-baseline.md`、`12-ArcMD与cpui渲染适配评估.md`：调研基线。
- `docs/design/plans/phase-3-markdown-upgrade.md`：Phase-3 合同与 A1~A9 验收勾选。
- `docs/design/specs/phase-3/00~05-*.md`：W0~W5 设计稿与各单元验收记录；`report.md`：本报告。
- `docs/architecture/02-app-modules.md`：preview 目录树、环节与接缝表、W0~W5 落位；`docs/architecture/overview.md`：Phase-3 渲染能力增强差异清单。
- `docs/design/standards/02-coding.md`（附录 A 依赖登记）、`06-documentation.md`、`08-ai-collaboration.md`（看板防流水账规则）。
- `AGENTS.md`：文档索引与看板防流水账入口；`docs/design/README.md`：过程区索引同步。
- `docs/design/ui/pages.md`：预览视图 W0~W5 验收状态与已知缺口。
- `docs/design/roadmap/00-roadmap.md`：看板规则、Phase-3 完成状态、backlog 四类分类、W5 决策。
- `crates/aimio-md/README.md`、`crates/aimio-update/README.md`：解析扩展与远程图片下载模块说明。
- `CHANGELOG.md`：W0~W5 条目、check-secrets 修正、路线图规则、本阶段收尾。
- `.agents/CONTEXT.md`：交接卡重写；`.agents/pitfalls/P-015~P-021`：本阶段沉淀。
- `THIRD-PARTY-NOTICES.md`、`licenses/plinth/`、`crates/aimio-app/assets/fonts/katex/OFL.txt`：第三方声明。
- `scripts/check-secrets`：排除 `target/`；`xtask/src/main.rs`：样本生成与断言。

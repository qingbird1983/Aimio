# AGENTS.md —— AI 协作入口(薄索引)

> 本文件只做**导航与一轮工作流程**,禁止记录状态、进度、阶段指针或任何流水账。
> AI 的"当前状态"唯一来源:`.agents/CONTEXT.md`(第一站,先读它)。
> 进度看板唯一在 `docs/design/roadmap/00-roadmap.md`;进展流水唯一在 `CHANGELOG.md`。
> 看板只记「要实现什么 + 完成情况/去向」,禁止流水账(规则见 roadmap 顶部与 standards/06 §4)。
> 硬约束不在本文件堆禁令:规则细节按需加载(下表索引),执行靠机制在流程必经处自动触发
> (门禁 / 脚本 / 看板结构 / 疏导通道)——跟着流程走自然不偏。
> **治理级别:T2(标准)· 模板版本:v2.1** —— 规范总览见 [standards/00](docs/design/standards/00-governance-index.md);
> 下一级升级(T3 发布):由用户级治理套件(技能 `govern`)的 `upgrade` 命令驱动——铺 tier3 增量包后机械执行其 UPGRADE.md。
> 项目定位一句话:Aimio——在 **cpui 0.5(CPU 渲染、immediate-mode)** 上的 Markdown 翻译阅读编辑器;
> 功能基线 = 早期 Aimio v0.1.4 已实现功能,逻辑层自原工程迁入,UI 层为 cpui 重写。2026-12-27 起正名为 Aimio。

## 文档索引(按需进入)

| 你要做什么 | 去哪里 |
|---|---|
| 了解项目 / 对外介绍 | [README.md](README.md)(访客入口) |
| 接手工作 / 看当前状态 | [.agents/CONTEXT.md](.agents/CONTEXT.md) → 交接规则见 [.agents/README.md](.agents/README.md) |
| 看进度 / 阶段规划 | [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)(唯一看板:Phase/Q 任务 / backlog / 决策日志 / 风险簿)+ 当前 phase 文档 |
| 治理规则(总览与规范索引) | [standards/00](docs/design/standards/00-governance-index.md)——治理总览与 00~12 规范索引 |
| 写界面动作/加载性能(用户动作优先、骨架先行、后台回填、长文档懒加载) | [standards/12](docs/design/standards/12-interaction-first.md)——点击/进入/打开/转场/图片与网络图加载前必读 |
| 新增功能/能力 / 改架构前(后端归属判定) | [standards/11](docs/design/standards/11-backend-first.md)(后端优先硬约束)+ [ADR-0016](docs/design/adr/ADR-0016-ui-only-app-backend-core.md)(UI 零纯逻辑)+ [app 可独立后端清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) |
| 查"为什么这么设计" | [docs/design/adr/](docs/design/adr/README.md)——先读其 INDEX(编号/状态/一行结论);**立项门槛**见 `adr/README.md` |
| 查系统设计与约束 | [docs/architecture/](docs/architecture/)(对外直属;先读 overview) |
| 查做事规则 / 规范复查 | [docs/README.md](docs/README.md)(文档地图)→ [docs/design/standards/](docs/design/standards/00-governance-index.md)(复查与进化见 [standards/09](docs/design/standards/09-standards-review.md)) |
| 开发过程区(design/ 里有什么) | [docs/design/README.md](docs/design/README.md)——roadmap / standards / plans / specs / ui / adr / research |
| 文档受众与分区 | [docs/AGENTS.md](docs/AGENTS.md)(受众宪法:谁读什么、放哪里、怎么登记) |
| 做 UI / 改界面 | [standards/10](docs/design/standards/10-ui-delivery.md)(完成度分级与交付循环)+ [docs/design/ui/visual-baseline.md](docs/design/ui/visual-baseline.md)(视觉基准,开工先读)+ [icon-system](docs/design/ui/icon-system.md)(图标尺寸/颜色/按钮盒)+ [typography](docs/design/ui/typography.md)(界面字号/字重/颜色)+ [layout-standards](docs/design/ui/layout-standards.md)(滚动条安全距离与页边距标准) |
| 查官方文档 / 依赖用法(UI 相关必先读技能) | **开始 UI 相关工作必须先读技能 [cpui-docs](.agents/skills/cpui-docs/SKILL.md)**(cpui 官方文档随技能打包,任务→文档路由、取证纪律;官方在线版 [cpui.io 中文指南](https://cpui.io/zh-cn/guides/guide/) 为备用入口)+ 快照源码 `third_party/cpui/`;其他依赖查其官方文档/源码;同类实现见 `local/paths.md` |
| 写码纪律(写代码时的默认工作方式) | [.agents/skills/ponytail/](.agents/skills/ponytail/SKILL.md)——最小完整改动(MIT,vendored,语言无关) |
| 查术语 | [docs/glossary.md](docs/glossary.md) |
| 读所有者的参考/建议材料 | [briefs/](briefs/README.md)——本地输入区(不入库);对齐后结论必须沉淀进 `docs/` 对应区域 |
| 查参考实现 / 同类技术先例（Winc · plinth） | `local/paths.md`（本机路径表，不入库）——**每轮设计前主动查** Winc / plinth 对应功能怎么做（文件对话框、设置大面板、菜单、滚动、弹层等），它们是技术实现思路的先例与样板，不要闭门造车、不要等所有者提醒；Winc（GPL-3.0）与 plinth（2026-12 起 GPL-3.0）只读思路禁抄代码 |

## 仓库地图(区域路由)

<!-- 每个可改动区域一行,入口指向该区域的 AGENTS.md(存在时)或最合适的文档锚点。
     本表是 Agent 找区域规则的唯一索引——新区域必须在这里登记,删区域必须同步移除。 -->

| 区域 | 入口 |
|---|---|
| `aimio-md/`:Windows 可执行入口(薄壳)、图标/版本资源 | [docs/architecture/overview.md](docs/architecture/overview.md) |
| `crates/aimio-app/`:UI 层(cpui 窗口/侧栏/宫格/预览/所见即所得编辑页/译文/设置/菜单/快捷键) | [crates/aimio-app/AGENTS.md](crates/aimio-app/AGENTS.md) |
| `crates/aimio-markdown/`:Markdown 总后端(`parse` 解析/`document` 富文档与编辑事务/`semantic` L1 语义归一·HTML 唯一解析缓存·L1 源投影/`render` L2 排版规格·调色板·高亮/`typeset` L3 唯一行内·块流排版与缓存(编辑态仅公式·Mermaid 保留源码+渲染同显)/`media` 公式·Mermaid·图片引擎与缓存(TeX/Mermaid/SVG/GIF/远程状态机；零 UI)/`scene` L4 场景生成(DrawOp/HitRegion/A11yNode/类型化 SceneAsset·VectorAsset)/`query` 命中·选区·锚点·编辑光标导航(`caret`)/`ports` 最小端口 TextEngine·RasterCodec·Localizer·PaintBackend) | [crates/aimio-markdown/README.md](crates/aimio-markdown/README.md) |
| `crates/aimio-cli/`:核心无头 CLI `aimio-core`(解析/文档/查询/排版/场景/校验;JSON envelope;零 UI 依赖) | [crates/aimio-cli/README.md](crates/aimio-cli/README.md) |
| `crates/aimio-translate/`:块切分、哈希缓存、LLM/免费翻译源、无头翻译会话/窗口/导出/探测/models.dev 目录/文档解析成单元 | [crates/aimio-translate/README.md](crates/aimio-translate/README.md) |
| `crates/aimio-workspace/`:工作区/文件/文档域后端(扫描、路径、侧栏行模型、面包屑、过滤、文档会话、文件动作、保存、链接/大纲;零 UI) | [crates/aimio-workspace/README.md](crates/aimio-workspace/README.md) |
| `crates/aimio-editor/`:编辑器后端(源码文本模型/行布局/高亮/查找、选区包裹与链接命令计划、富文本源码框纯计算、富文本查找状态;零 UI) | [crates/aimio-editor/README.md](crates/aimio-editor/README.md) |
| `crates/aimio-gallery/`:文档库宫格后端(卡片模型/目录装配/文件夹前纸、缩略预算与任务规划、缩放规格;零 UI) | [crates/aimio-gallery/README.md](crates/aimio-gallery/README.md) |
| `crates/aimio-platform/`:平台无头能力(单实例互斥/命名管道 IPC/路径转发,唤醒端口注入;零 UI) | [crates/aimio-platform/README.md](crates/aimio-platform/README.md) |
| `crates/aimio-config/`:配置结构、路径与缓存目录(`%APPDATA%\Aimio`) | [crates/aimio-config/README.md](crates/aimio-config/README.md) |
| `crates/aimio-actions/`:用户动作注册表(动作 id/标签/分组/默认键位/CLI 分类/门控;零依赖零 UI,app 与 CLI 共用) | [crates/aimio-actions/README.md](crates/aimio-actions/README.md) |
| `crates/aimio-i18n/`:界面文案(Fluent catalog + `t!`，含语言选择) | [crates/aimio-i18n/README.md](crates/aimio-i18n/README.md) |
| `crates/aimio-update/`:本机代理自动检测/连通测试 + 应用内更新(GitHub Releases) | [crates/aimio-update/README.md](crates/aimio-update/README.md) |
| `xtask/`:样本文档生成与性能基准 | [xtask/README.md](xtask/README.md) |
| `docs/`:对外与开发过程双层文档体系 | [docs/AGENTS.md](docs/AGENTS.md) |

- 改动某目录前,先读该目录的 `AGENTS.md`(或入口 README)及其**祖先链**(根 → … → 目录);任务需要时再加载其他文档。

## 项目红线(全区域生效;细节见架构总览)

1. **分层**:cpui 只允许出现在 `crates/aimio-app`;逻辑层 crate(`aimio-markdown` 总后端、
   `aimio-workspace` / `aimio-editor` / `aimio-gallery` / `aimio-platform` / `aimio-translate` / `aimio-config` / `aimio-i18n` / `aimio-update`)零 UI 依赖;网络只出现在 translate 与 update;HTTP 全仓唯一 ureq;
   `aimio-markdown` 零 cpui/零 app、`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST(核心 `tests/dependency_guard.rs` 与 app `tests/structure_guard.rs`,ADR-0015/0016)。
2. **异步**:禁 tokio 运行时。后台工作 = `std::thread` + `mpsc` + `ui.waker()`(cpui 官方后台模式)。
3. **身份**:应用名 / 配置目录 / exe 产物 = **Aimio**(`%APPDATA%\Aimio`;XDG `aimio`);
   env 前缀 `AIMIO_*`;crate 名沿用原工程命名(`aimio-*`),bin 产物 `aimio.exe`。
4. **参考边界**:原 Aimio 逻辑层可迁入;`cpui`(Apache-2.0)path 依赖;`Winc`(**GPL-3.0**)与
   `plinth`(2026-12 起 **GPL-3.0**,历史快照的既有复制仍按 Apache-2.0 保留)只读禁止复制任何代码;
   `quiet-md`(MIT)学风格不搬代码、Nucleo 图标禁提取;MingCute Icons(Apache-2.0)图标资产可用须保留声明。
   路径见 `local/paths.md`;细节见 `THIRD-PARTY-NOTICES.md`。
5. **原文边界**:原文仅由「保存」动作写回;翻译/导出只产出派生文件(译文缓存 / `.zh.md`)。
6. **后端优先**:新功能/能力先判能否独立成后端核心逻辑块并暴露公开入口;除必须 UI 接管的呈现/交互/
   平台界面适配外,纯逻辑一律归后端分组,`aimio-app` 零业务/算法/IO/文档几何逻辑,混合文件先拆接缝;
   细节见 [standards/11](docs/design/standards/11-backend-first.md) 与 [ADR-0016](docs/design/adr/ADR-0016-ui-only-app-backend-core.md)。
7. **单一活文档 + 预览唯一基准（ADR-0023）**:预览/编辑/译文/分栏/缩略图共用同一活文档 `RichDoc` 与
   同一基座 `LayoutCache`/`LaidDoc`;**预览页是全部页面的几何对齐基准**;编辑页=预览几何+编辑覆盖层,
   译文页=预览几何+同结构文字层,分栏页=预览+锚点滚动跟随层;任何页面解析/渲染/排版缺陷先在基座修
   根因,禁止页面私有第二套排版/估算/间距/滚动补丁;详见 [Phase-23 设计稿](docs/design/specs/phase-23/00-unified-preview-baseline.md)。

## 一轮工作(按流程走;细则见 [standards/08](docs/design/standards/08-ai-collaboration.md) 与各规范)

- **开工**:先清点债务(backlog + CONTEXT 未决 + 上轮移交),能收的收、不能收的移交并注明去向
  ([standards/08 §2](docs/design/standards/08-ai-collaboration.md));
  然后任务先行——按双轨判定(roadmap §2)在看板建 Q 行或认领 Phase 工作单元(目标 / 交付形态 / 自验方式,缺一不成行)。
- **干活**:**先精读官方文档再动手**——每轮实现/修复功能前,先读相关官方文档并研究透彻
  (cpui 按技能 [cpui-docs](.agents/skills/cpui-docs/SKILL.md) 走:官方文档随技能打包,按其任务路由表读
  布局 / 主题 / 自定义组件 / 无障碍 / 输入法 等;查官方全部入口、推荐写法与同类实现 `local/paths.md`),
  不只看一个 API 就断定"框架限制"(P-043);
  **设计前还要主动查 Winc / plinth 的同类实现**(`local/paths.md`;它们是技术实现思路的先例与样板,不要闭门造车、
  不要等所有者提醒;Winc GPL 与 plinth 2026-12 起 GPL 只读思路禁抄代码);
  官方优先顺序:官方现成组件 → 官方另一种机制 → 应用层按自定义组件指南组合/自绘 → 最后才最小快照补丁并登记上游候选。
  新功能/能力先按 [standards/11](docs/design/standards/11-backend-first.md) 做后端归属判定(能否独立成后端
  核心逻辑块;除必须 UI 接管外一律归后端分组并暴露公开入口,App 零纯逻辑),判定写入任务单/设计稿后再实现;
  设计有变更先改文档再改代码([standards/06](docs/design/standards/06-documentation.md));
  新功能遵循「产品流程先行」([standards/08 §3](docs/design/standards/08-ai-collaboration.md));
  满足 ADR 立项门槛的决策先写 ADR(门槛见 [adr/README.md](docs/design/adr/README.md));
  修 bug 先写复现测试([standards/07](docs/design/standards/07-testing.md));行为/UI 改动按
  standards/07 §6 自测义务补 Harness 测试(配方见 §7,工具箱 `tests/common`),视觉变化先跑 `shot` 自查;
  超出任务单的事记 backlog(疏导通道),不顺手做。
  **视觉 / 交互类**(字体、配色、间距、圆角、图片、图表):先读
  [visual-baseline](docs/design/ui/visual-baseline.md),按参考实物与基准图逐项对照——
  不照参考实现的 CSS 字面值,也不以"能渲染"为完成。
- **验收**:按声明交付形态验证——检查绿 ≠ 完成;行为类交付按真实使用方式跑一遍;
  UI 类交付按 [standards/10](docs/design/standards/10-ui-delivery.md) 交付循环(所有者目测)。
- **收尾**:重写 CONTEXT、沉淀 pitfalls/skills(教训当轮提取)、跑 `bash scripts/check-size` 与
  `bash scripts/check-secrets`;交接报告按证据分级:`passed / failed / skipped / blocked / not run`,
  不混用(构建通过、mock 通过、真实环境通过是不同等级的证据)。
- **安全一行**:密钥与个人路径不入仓库,唯一例外 `local/`——校验器在收尾自动拦(`scripts/check-secrets`);
  外部代码按许可证纪律使用([standards/03](docs/design/standards/03-security.md))。
- **授权边界**:**提交**在自测合格(门禁全连 + check-size + check-secrets)后主动执行,不必逐次询问
  (所有者授权,沿用原工程惯例);建分支、推送、开 PR、发布、改仓库设置仍须所有者明确要求该操作;
  工具权限 ≠ 授权。**安装版**：功能、优化或修复经所有者验收合格后**主动构建安装版**（`cargo build --release
  -p aimio --locked` → `ISCC.exe installer\aimio.iss` → `dist\aimio-{版本}-setup.exe`），不必询问；
  无特别要求**默认不升级版本号**（沿用当前 Cargo / exe 版本），升级版本号须所有者明确通知。
  **发布**：push tag `v*` 触发 `.github/workflows/release.yml`，先调用 `ci.yml` 跑完整 CI 门禁，
  通过后自动构建 `aimio-{版本}-setup.exe` 并发布 GitHub Release（测试版标 prerelease）；
  日常 push/PR 不自动跑 CI（需要时手动 `workflow_dispatch`，2027-01-02 所有者要求）。

> 每条规则都挂执行器(机制 / 流程位置 / 疏导通道 / 显式纪律类);"为什么"在对应规范篇。
> README 不逐轮改:仅重大变更(定位/架构/重要能力增删)或明显失真时修订——日常迭代只进 CHANGELOG 与 roadmap
> ([standards/01 §4](docs/design/standards/01-repo-structure.md))。
> 语言约定:文档与对用户的沟通用中文;代码、标识符、commit message 用英文。注释语言不作约定。

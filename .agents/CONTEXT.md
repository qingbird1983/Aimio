# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 收官：W5 验收通过、A1~A9 全过、阶段报告定稿**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收。
- **Phase-3 ✅ 完成并验收（2026-12-15）**：A1~A9 全部通过，阶段报告
  `docs/design/specs/phase-3/report.md` 已定稿；路线图「进行中 / 待验收」当前为空，下一步待
  所有者从 backlog（未实现 / 部分实现 / 顺延·阻塞）指派。
- 合同 `docs/design/plans/phase-3-markdown-upgrade.md` W0~W5 已落位：
  - W0：`preview/` 分发器 + 环节模块（code/math/mermaid/html/md_image/footnote/table/lightbox）；
    `aimio-md` math/高亮/脚注与引用解析；`document_theme` 排版规格表（所有者 shot 目测定稿）；
    仅新增 `gif` 0.14.2 + `roxmltree` 0.20.0（附录 A 已登记）；plinth Apache-2.0 / KaTeX OFL 声明。
  - W1：自研词法高亮（`preview/highlight/`）+ 代码块标题栏/行号/复制/折行↔横滚按块会话记忆；
    配色所有者实机定稿。
  - W2：自研 TeX 子集（`preview/math/`）+ 随包 KaTeX 20 字体；块级/行内混排，子集外回退。
  - W3：Mermaid 子集 flowchart/sequence/pie、SVG 基础子集、GIF 首帧、远程图片经
    `aimio-update::remote_image`（缓存/清理/代理）；W3 反馈修正已合入。
  - W4：HTML 白名单（align/h1-h6/details/width/picture 暗色源）、脚注编号+`↩` 回链+滚动、
    引用式链接/图片、`==高亮==`（亮 `#fff3a3`/暗 `#5c4a1a` 定稿）。
  - W5：表格 `preview/table.rs`（参考 Trove：内容量权重列宽 `1+5*len/最长`、≤5 列铺满页宽、
    >5 列每列最小 144 横向滚动、行间/表头横线与列竖线、专用边线 `table_border` 亮 `#c7ccd4`/
    暗 `#4b5563` 定稿、外框用绝对定位覆盖层画在表头底色上、富文本单元格、GFM 对齐）；图片
    lightbox `preview/lightbox.rs` + `App.lightbox`（遮罩/Esc/点遮罩/关闭按钮、1x~3x 滚轮+按钮、
    拖动平移、模态快捷键门控、切文档关闭）。所有者实机目测验收通过（2026-12-15）。

## 上一轮完成了什么(3~5 条)

- W5 验收通过记录：`05-w5-table-lightbox.md` 状态/验收/`table_border` 定稿、`pages.md`、roadmap
  移入已完成（W0~W5 一行）、CHANGELOG、决策日志（W5 表格 Trove 方向）。
- Phase-3 阶段报告 `docs/design/specs/phase-3/report.md`：A1~A9 全部 passed、UI 走查、架构
  接缝、体量核对、standards/09 规范复查、已知问题/风险、对下阶段影响、文档更新清单。
- 合同 `phase-3-markdown-upgrade.md` §5 勾选 A1~A9 并记验收结论；`architecture/overview.md`
  补「Phase-3 渲染能力增强差异清单」。
- 沉淀 P-021（父容器圆角边框会被子视图背景覆盖，外框需最后声明的覆盖层）。
- 修正 `scripts/check-secrets` 排除 `target/` 构建产物（此前扫 800+ fingerprint JSON 卡住）。

## 下一步(下会话从这里开工)

1. **等所有者指派下一任务**（从 roadmap §3 backlog 取项）；开工先过 §2.2 债务清点，按双轨判定
   建 Phase 或 Q 行。
2. 发布准备相关（Q-098 外部条件、安装包/`.md` 关联、应用内更新 UI）与功能 backlog 均可选；
   仓库管理第二场景涉架构须先立 ADR。
3. 收尾常规：重写 CONTEXT、沉淀 pitfalls、门禁 + `check-size`/`check-secrets`
   （Windows 用 `C:\Program Files\Git\bin\bash.exe`；`bash` 默认是 WSL 桩）。

## 未决问题

- 已知限制（已在 roadmap §3.1 backlog）：SVG 圆弧/`use`/CSS 类、Mermaid 子集外图类型、LaTeX
  子集外命令、HTML align 跨 Markdown 顶层块、脚注定义多段/列表与多次引用回链、`sub/sup` 基线
  偏移、表格单元格行内公式/HTML `<table>`/大表行虚拟化、含行内公式段落选区复制。
- 发布外部条件：Q-098（CI 改 windows + cpui 路径、更新源指向原项目）顺延；Phase-1 §10
  卸载式清理 blocked（应用未安装过）；`.github/workflows/ci.yml` 触发策略顺延。
- 框架/环境：cpui `ui.image` 转场首帧不渲染；目录面板停靠需窗口宽 ≥1660；`models.dev` 首次
  缓存为空；设置页返回入口固定 256；分屏滚动同步/译文目录滚动高亮未接；Switch 场景树行 press
  不可达；每包 README 缺 app 与顶层入口。
- 本地目录既有提醒：`briefs/` 100 超软上限（所有者自管，不提醒清理）、`tmp/` 93 文件（可清）。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 红线（后续仍生效）**:只新增 `gif`/`roxmltree`;禁 tree-sitter/katex-rs/quick-xml/
  pele-rs/resvg/image;不新增 crate;不改配置 schema;网络只在 `aimio-translate`/`aimio-update`
  （ureq+代理）;cpui 只在 `aimio-app`。
- **看板防流水账规则**：路线图只记「要实现什么 + 完成情况/去向」，过程细节归 CHANGELOG /
  设计稿 / CONTEXT / git（规则见 roadmap 顶部、standards/06 §4、08 §6、AGENTS.md）。
- **体量**：`docs/architecture/02-app-modules.md` 已 299 行（上限 300），下阶段加内容前先精简。
- **渲染环节**：`md_view` 只做块分发；样式/尺寸常量集中在 `document_theme`（`TableSpec`/
  `DocumentColors`/`TYPOGRAPHY`/`DiagramColors`/`SyntaxColors`）；新增块按环节模块接口扩展。
- **表格（W5）**：`TableSpec` 是列宽/圆角/边框唯一真源；>5 列依赖 `ui.scroll().flex_row().w_fill()`
  包固定宽内容；外框用绝对定位覆盖层、不设 `overflow_hidden`（避主轴 clip 塌缩）；表头底色会
  盖住父边框（P-021）。
- **lightbox（P-020）**：遮罩根必须在 `title_bar::root` 之后声明且 `children_with_response` 注册
  命中才挡下层；Esc 用 `ui.take_key`；打开时跳过 `shortcuts::handle_actions`。
- **W4 坑**：cpui `rich_text` 默认按内容收缩宽，`.text_align` 需配 `.w_fill()`（P-019）；
  `LinkClick` 枚举（`Translate`/`FootnoteDef`/`FootnoteRef`），`Definition` 块隐藏且估高 1。
- **W3 坑**：`remote_image` 只在可见块触发、会话去重失败不重试；SVG 渐变取首个 stop、`<image>`
  跳过；`BlockWindow` 响应矩形滞后一帧（P-018），窗口化测量只在同窗口帧回填；目录跳转走
  「估计偏移提前写 + 等窗口稳 + 按实际渲染对齐」循环。
- **W2/W1 坑**：cpui 画布文字坐标是左上角且不裁剪（P-015）；自定义字体栈上限 8、不自动选斜体
  面（P-016）；ureq 默认把非 2xx 当 Err 拿不到状态码（P-017）；公式/高亮缓存按源码+样式/宽度
  做 LRU。
- **许可**：plinth 适配保留 Apache-2.0 声明；Winc GPL 只读；KaTeX OFL；`THIRD-PARTY-NOTICES.md`
  入口；`standards/02` 附录 A 锁定 gif/roxmltree。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交授权：自测
  合格后主动 commit，推送/分支/PR/发布须所有者明确要求。

# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**W5 实现+自验完成，待所有者实机目测；Phase-3 收尾待做**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收。
- **Phase-3 合同**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5;只新增 `gif`+`roxmltree`
  (已入 `aimio-app [dependencies]`),其余禁引。W0/W1/W2/W3/W4 完成并验收。
- **W5 实现 + 自验完成（待所有者实机目测）**，设计稿
  `docs/design/specs/phase-3/05-w5-table-lightbox.md`：
  - 表格（`preview/table.rs`，新环节；参考 Trove 方向 + 验收前反馈调整）：取代 cpui table；
    每列按最长单元格字符数取权重 `1+5*len/最长`（最长约 6 份、短约 1 份）；**≤5 列**
    （`TableSpec.max_auto_columns=5`）按文档页宽铺满，**>5 列**每列最小可读宽 144（9em × 正文
    16，`min_col_width`）并进 `ui.scroll().flex_row().w_fill()` 横向滚动（不压缩/不裁切）；
    每行单元格间 1px 列竖线 + 行间/表头下 1px 横线，统一用新 token `colors.table_border`
    （亮 `#c7ccd4` / 暗 `#4b5563`，待所有者目测定稿）；外框 `rounded(8)` 边线用绝对定位覆盖层
    画在表头底色上（否则被表头背景盖住）；表头 `colors.code_bg` + 顶部圆角；单元格
    `md_inline::render_cell_runs`（粗/斜/删/内联码/链接/高亮/脚注，表头整格加粗），GFM 对齐
    （text_align），链接点击复用 `click_link`；`TableSpec` 新增
    `radius/border/min_col_width/max_auto_columns`（`md_extra.rs` 移除旧表格）。
  - 图片 lightbox（`preview/lightbox.rs` + `App.lightbox`）：`md_image::draw_content` 位图/SVG
    `response.clicked()` → `lightbox.open(content.clone(), alt)`（本地/data/SVG/GIF/远程 Ready
    同路由；HTML `<img>` 也可点；占位不可点）；`CodeCtx` 加 `lightbox: &mut Lightbox`（panes/
    translate_view take/restore）；根层遮罩 `#000000` α0.78 全窗（`title_bar::root` 之后
    `lightbox::render(self, ui)`）；1x 等比适配（只缩小不放大，四周 48px 留白）居中；右上 36×36
    圆形关闭按钮 / 点遮罩 / Esc（`take_key`）关闭；底部控制条 `−`/百分比/`+`/`1x`（步进 0.25，
    滚轮 `zoom *= exp(-scroll*0.002)`，clamp 1~3，1x 时 pan 归零）；放大后拖动平移并按溢出
    收界；lightbox 打开时 `shortcuts::handle_actions` 跳过（模态）；`switch_to`/`clear_document`
    关闭 lightbox；i18n 新增 `LightboxClose/ZoomIn/ZoomOut/ZoomReset`。
  - 自验证据：lib 147 例（新增 table 权重/≤5 列铺满/>5 列横滚 5、lightbox 3、TableSpec/
    table_border 断言）；集成 `tests/w5_table_lightbox.rs` 2 例（富文本/链接/GFM 对齐墨迹/
    表头底色与 table_border 边线像素/宽表横向滚动；lightbox 打开/遮罩/1x 居中/按钮 ±25%/
    滚轮到 300%/拖动 (+48,+36)/Esc/遮罩/关闭按钮）；shot `tmp/shots/w5-table-{light,dark}.png`、
    `tmp/shots/w5-lightbox.png`（样本 `tmp/samples/w5.md`）；perf preview open 12.8ms、steady
    p50 1.3 / p95 1.4 / max 1.6ms PASS；门禁 fmt/clippy/check/test/check-size/check-secrets
    全绿（check-size 仅既有 briefs/tmp 提醒）。
  - 验收前反馈调整（2026-12-15 所有者）：① 参考 Trove：行间/列竖线、内容量权重列宽、≤5 列
    铺满、>5 列横向滚动；② 表头边线几乎看不到 → 新增 `table_border` token + 外框覆盖层。
  - 已知限制：单元格内行内公式走文本回退（不自绘混排）；HTML `<table>` 仍按块内文本/图片流
    渲染；超大表格无行虚拟化（整表声明）。
- **Phase-3 收尾待做（W5 验收通过后）**：写 `docs/design/specs/phase-3/report.md`（阶段验收
  A1~A9 逐条 passed/failed/skipped/blocked/not run、体量核对、standards/09 规范复查、已知
  限制/backlog 结转）；roadmap Phase-3 收尾状态与 §1.2 是否折叠（项目未发布，里程碑摘要按惯例
  不折叠）；A9 文档同步核对（research/11/12、ADR-0004、附录 A、THIRD-PARTY-NOTICES、pages.md、
  CHANGELOG）。W4/W5 新增已记：W4 高亮底色已定稿、W5 表格/lightbox 待目测。

## 上一轮完成了什么(3~5 条)

- W5 实现：自研表格（`preview/table.rs`）富文本单元格/内容量权重列宽（≤5 列铺满、>5 列最小
  144 横滚）/GFM 对齐/行间列竖线/`table_border` 边线（外框覆盖层画在表头底色上，表头边线
  清晰）/表头底色圆角；图片 lightbox（全窗遮罩、Esc/点遮罩/按钮关闭、1x~3x 滚轮+按钮缩放、
  拖动平移、模态快捷键门控、切文档关闭）。
- 测试：lib 147 例 + 集成 `tests/w5_table_lightbox.rs` 2 例；workspace 全绿；xtask 样本表格
  加富文本单元格与加长宽表（断言更新）。
- 视觉/性能：shot `tmp/shots/w5-table-{light,dark}.png`/`w5-lightbox.png`；perf long.md
  preview steady p50 1.3 / p95 1.4 / max 1.6ms PASS（W4 基线 p50 1.2/p95 1.7/max 1.8）；
  含验收前反馈调整（列竖线/权重列宽/5 列阈值/table_border）。
- 文档：`specs/phase-3/05-w5-table-lightbox.md`、architecture/02-app-modules（`table.rs`/
  `lightbox.rs` 登记 + 接缝表更新，守 300 行）、roadmap、pages.md、CHANGELOG、P-020、CONTEXT。
- 路线图整理（2026-12-15）：已完成项压成一行结论；新增「看板规则（防流水账）」并同步
  standards/06 §4、standards/08 §6、AGENTS.md；backlog 按未实现/部分实现/顺延·阻塞/不做分类澄清
  （含 W3~W5 已知限制、Q-098/§10 阻塞、部分实现项的缺口）。
- 门禁：fmt / clippy（`--workspace --all-targets --locked -D warnings`）/ check / test
  workspace / check-size / check-secrets 全绿；所有者实机目测 **not run（待进行）**。

## 下一步(下会话从这里开工)

1. **等所有者 W5 实机目测**：重点看表格（富文本单元格/表头底色与圆角/列宽比例/GFM 对齐/
   宽表横向滚动不压缩）与 lightbox（点击图片打开、1x 居中、按钮与滚轮缩放 1x~3x、放大后
   拖动平移、Esc/点遮罩/关闭按钮退出、遮罩下正文不滚动/快捷键不穿透）。有反馈按 W3/W4 惯例
   修并记录；通过后把设计稿状态/验收记录、roadmap、CHANGELOG、pages.md 的「待所有者实机
   目测」改为通过。
2. **Phase-3 收尾**：写 `specs/phase-3/report.md` + 规范复查（standards/09）+ A1~A9 逐条
   证据汇总 + 体量核对；核对 A9 各类文档同步；更新 roadmap Phase-3 状态。
3. Phase-1 §10 blocked / Q-098 仍待外部条件；tmp 文件数与 briefs 超软上限既有提醒待所有者决定。

## 未决问题

- 表格：单元格内行内公式不做自绘混排（走文本回退）；HTML `<table>` 不解析为 GFM 表格；超大表
  未做行虚拟化（常规规模无碍，如需再开 Q）。
- lightbox：只显示已解码内容（加载中/失败占位不可点）；远程图片真实网络路径沿用 W3 已验证链路。
- W4 已知限制延续：HTML align 跨 Markdown 顶层块不传播；脚注定义多段/列表合并为行内；
  `↩` 只跳首次引用；`sub/sup` 无基线偏移。
- ArcMD 本地大 SVG 圆弧/CSS/`use` 支持见 backlog（W3 子集外占位，合同允许）。
- `md_window::estimate` 对 HTML/表格/图片为粗估（实测回填）；编辑中窗口化跳动可后续做锚定
  滚动优化（非阻塞）。
- Phase-1 卸载式清理 blocked;Q-098 更新源仍指原项目;cpui `ui.image` 转场帧不渲染;Switch
  场景树行 press 不可达;分屏滚动同步/译文滚动目录高亮待做;目录面板 docked 需 ≥1660;models.dev
  首次为空;设置页返回入口宽度 256;briefs 100 超上限、tmp 文件数待清。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 红线**:只新增 `gif`/`roxmltree`;禁 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/
  image;不新增 crate;不改配置 schema;网络只在 `aimio-update`(ureq+代理)。
- **W5 表格**：`TableSpec` 是列宽/圆角/边框唯一真源；宽表依赖 `ui.scroll().flex_row().w_fill()`
  包固定宽内容；外框不设 `overflow_hidden`（避 W1 主轴 clip 塌缩）；表格行高 `.min_h(42)` +
  cell `.justify_center()`；单元格富文本入口 `md_inline::render_cell_runs`。
- **W5 lightbox（P-020）**：遮罩根必须在 `title_bar::root` 之后声明、且用
  `children_with_response` 注册命中才挡下层点击/滚动；Esc 用 `ui.take_key` 消费；打开时
  `App::ui` 跳过 `shortcuts::handle_actions`；`pan`/`zoom` 纯函数收界单测在 `lightbox.rs`。
- **W4 坑（P-019）**:cpui `rich_text` 默认按内容收缩宽，`.text_align(...)` 必须配合
  `.w_fill()` 才对居中/右对齐生效；布局测试用暗色墨迹范围断言对齐。
- **W4 接口**：`click_link` 槽类型是 `Option<LinkClick>`（`Translate` / `FootnoteDef(u32)` /
  `FootnoteRef(u32)`）；脚注点击在 `render_document` 末尾解析成顶层块索引写入
  `OutlineMap.link_jump`，`panes.rs` 复用 `jump_row/jump_frames/jump_last` 对齐循环；
  `CodeCtx.footnotes` 每帧由 `render_document`/`render_markdown` 按文档重建；译文视图只消费
  `LinkClick::Translate`。
- **W4 Definition 块**：`render_document` 跳过不渲染且保持 `previous_after` 不断相邻间距；
  `md_window::estimate` = 1px；`render_markdown` 译文行内仍为空臂（行间 pb 保留）。
- **cpui 响应矩形滞后一帧(P-018)**:窗口化/滚动测量只在连续同窗口帧回填;跳转要「请求偏移
  提前写入 preview_scroll + 移动后等一帧 + 按实际渲染对齐」；`scroll.rect()` 在滚动区返回 0，
  对齐用 `page.top`。`window.measure(index, rect.h)` 在窗口变化帧会写错块高。
- **HTML 环节**:`NodeKind::Html` 既是块级也是内联节点;段落含图片走 `html::render_paragraph`;
  `ui.flow()` 流式需要 `ImageOptions.compact=true` 让 `md_image` 不 `w_fill`;HTML 图片不显示
  alt 题注;`align` 在 `html/build.rs` 用 `Option<Align>` 继承（图片无显式对齐默认 Center）。
- **SVG**:渐变用首个 stop 近似;`<image>` 跳过;`fill/stroke="url(#id)"` 未定义=透明;不要
  再把 `url()` 当错误;`<rect rx>`/CSS class/`<use>`/`A` 圆弧未支持。
- **许可**:plinth Apache-2.0 适配保留声明;Winc GPL 只读;KaTeX 字体 OFL;THIRD-PARTY-NOTICES
  入口。`standards/02 附录 A` 已记 gif/roxmltree 锁定版本。
- **cpui 画布/主题/动效/缓存/网络等**:沿用先前 P-001~P-020 与各 standards;文档与单文件
  行数硬卡 `scripts/check-size`(活文档 ≤300 行、源文件 ≤600 行、CONTEXT ≤150 行)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Windows 用
  `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩);tmp/ 调试产物可清。

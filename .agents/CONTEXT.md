# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**W4 实现+自验完成，待所有者实机目测；下一步 W5**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收。
- **Phase-3 合同**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5;只新增 `gif`+`roxmltree`
  (已入 `aimio-app [dependencies]`),其余禁引。W0/W1/W2/W3 完成并验收。
- **W4 实现 + 自验完成（待所有者实机目测）**，设计稿
  `docs/design/specs/phase-3/04-w4-html-footnotes-highlight.md`：
  - HTML 余项（`preview/html/{build,mod}.rs`）：`Block::Rich/Heading` 带 `Align`，`align` 属性 /
    `style="text-align:…"` / `<center>` 在 HTML 节点内继承与覆盖；`rich_text.w_fill().text_align`；
    `h1-h6` 用 `TYPOGRAPHY.heading` 字号/行高；`details/summary` 展开；图片显式对齐才改（默认
    居中保留 W3）；`width` 仅有限正数（0/负/NaN/∞ 忽略，px≤4096，%≤100%），`height` 忽略。
  - 脚注（`preview/footnote.rs`）：`FootnoteIndex` 按首次引用编号（未引用定义续号；无 `[^`
    零扫描）；正文上标数字 link（`aimio://footnote/def/<n>`）、定义行编号 + 正文 + `↩` 回链
    （`aimio://footnote/ref/<n>`）；`LinkClick` 枚举替代字符串链接槽；`md_view::OutlineMap.link_jump`
    → `panes.rs::reading_body` 复用目录跳转对齐循环（估计跳→实测对齐）。
  - 引用式链接/图片：`md_inline` 按 `Document::link_definition` 渲染 `LinkReference` /
    `ImageReference`（独立段落或链接包图按块级图片 + alt 题注，未定义保持原文）；`Definition`
    块隐藏且不占高（`md_window::estimate` = 1，`render_document` 跳过且不打断间距）。
  - `==高亮==`：`DocumentColors.highlight_bg` 亮 `#fff3a3` / 暗 `#5c4a1a`（**待所有者目测定稿**，
    只改 `document_theme` 两行）；`md_inline` run 底色（inline code 保留自身底）；`math/inline.rs`
    自绘段落同步支持高亮底色 + 引用式链接/图片/脚注。
  - 拆分：`md_view.rs` 拆 `md_extra.rs`（frontmatter/表格/open_in_browser）；`math/inline.rs`
    测试拆 `math/inline_tests.rs`（守 600 行）。
  - 自验证据：lib 139 例 + 集成 `tests/w4_content.rs` 3 例（高亮像素 + 脚注双向跳转、引用链接/
    图片与 Definition 隐藏、HTML align/heading/details/width 边界）+ `aimio-translate` 回归 1 例；
    shot `tmp/shots/w4-{light,dark}.png`（样本 `tmp/samples/w4.md`）；perf preview open 18.6ms、
    steady p50 1.2 / p95 1.7 / max 1.8ms PASS；门禁 fmt/clippy/check/test/check-size/check-secrets
    全绿（check-size 仅既有 briefs/tmp 提醒）。
  - 已知限制：HTML align 跨 Markdown 顶层块不传播；脚注定义多段/列表合并为行内；`sub/sup` 无
    基线偏移；`↩` 回链跳首次引用块；W4 HTML align 跨块修复/`↩` 多引用回链可按需记 backlog。
- **W5 待开工**：表格单元格富文本（粗/斜/删/码/链接）/列宽按内容比例+GFM 对齐/宽表容器横向
  滚动不压缩裁切/表头底色与圆角按 W0 规格；图片遮罩 lightbox（点击块级图片打开全窗遮罩居中，
  Esc/点遮罩/关闭按钮退出，滚轮+按钮 1x~3x 缩放，放大后拖动平移）。先写
  `docs/design/specs/phase-3/05-w5-table-lightbox.md`。

## 上一轮完成了什么(3~5 条)

- W4 实现（HTML white-list 余项 / 脚注编号+回链+双向跳转 / 引用式链接与图片 / `==高亮==` 亮暗
  底色 / 自绘行内段落同步 / Definition 隐藏不占高）；`md_view` 拆 `md_extra.rs`、`math/inline`
  测试拆出，单文件行数守卫通过。
- 测试：lib 139 例（footnote 2、html build 4、md_window 1、theme 高亮 token 断言）、
  `tests/w4_content.rs` 3 例、`aimio-translate/tests/highlight.rs` 回归 1 例；workspace 全绿。
- 视觉/性能：shot `tmp/shots/w4-{light,dark}.png`；perf long.md preview steady p50 1.2 /
  p95 1.7 / max 1.8ms PASS（W3 基线 p50 1.2 / p95 1.3 / max 1.4，open 18.6 vs 16.9ms）。
- 文档：`specs/phase-3/04-w4-html-footnotes-highlight.md`（设计稿+实现/验收记录）、
  `architecture/02-app-modules.md`、roadmap、pages.md、CHANGELOG、CONTEXT、P-019。
- 门禁证据：fmt / clippy（`--workspace --all-targets --locked -D warnings`）/ check / test
  workspace / check-size / check-secrets 全绿；所有者实机目测 **not run（待进行）**。

## 下一步(下会话从这里开工)

1. **等所有者 W4 实机目测**（样本/说明见 shot 与设计稿；重点看：`==高亮==` 亮暗底色是否
   定稿、HTML 居中/右对齐、`h1-h6` 字号、脚注上标/`↩` 双向跳转、引用式链接与图片、Definition
   隐藏后行距）。若有反馈按 W3 惯例修并记录；目测通过后把设计稿状态/验收记录、roadmap、
   CHANGELOG 的「待所有者实机目测」改为通过。
2. **W5 开工（先设计稿后代码）**：表格富文本/列宽/宽表横滚（`md_view.rs` 当前用 cpui
   table；W5 可能自研表格布局，注意 `TableSpec` W0 已有 pad/line_height 预留）+ 图片 lightbox
   （`md_image` 点击热区 + 全窗遮罩层，Esc/遮罩/按钮关闭、1x~3x 缩放、拖动平移）。
3. Phase-1 §10 blocked / Q-098 仍待外部条件；tmp 文件数与 briefs 超软上限既有提醒待所有者决定。

## 未决问题

- `==高亮==` 亮/暗底色初值（亮 `#fff3a3` / 暗 `#5c4a1a`）待所有者目测定稿。
- 脚注 `↩` 目前只跳首次引用块（重复引用不逐个回链）；脚注定义内多段/列表合并为行内（如需
  完整块级脚注定义可后续扩展）。
- HTML align 只在同一 HTML 节点内传播；`<div align=center>` 独立一行包后续 Markdown 顶层块
  的跨块传播未做（backlog）。
- ArcMD 本地大 SVG 圆弧/CSS/`use` 支持见 backlog（W3 子集外占位，合同允许）。
- `md_window::estimate` 对 HTML 块/图片为粗估（实测回填）；编辑中窗口化跳动可后续做锚定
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
- **cpui 画布/主题/动效/缓存/网络等**:沿用先前 P-001~P-018 与各 standards;文档与单文件
  行数硬卡 `scripts/check-size`(活文档 ≤300 行、源文件 ≤600 行、CONTEXT ≤150 行)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Windows 用
  `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩);tmp/ 调试产物可清。

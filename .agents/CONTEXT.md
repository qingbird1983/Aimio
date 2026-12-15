# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**W3 验收通过，收尾记录；下一步 W4 开工**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收。
- **Phase-3 合同**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5;只新增 `gif`+`roxmltree`
  (已入 `aimio-app [dependencies]`),其余禁引。W0/W1/W2 完成并验收。
- **W3 Mermaid + SVG/GIF + 远程图片:验收通过**。
  - 实现提交 `0dc8f8f`;验收反馈修正提交 `ed4595a`;验收记录提交 `docs(phase-3): record w3 owner acceptance`。
  - 最终范围:自研 Mermaid flowchart/sequenceDiagram/pie（含时序图底部参与者框、按源码·亮暗·
    宽度·底色 LRU 64 缓存、失败原因+源码回退）；本地 SVG 基础子集（`roxmltree`，渐变取首个
    stop 近似、`<image>` 跳过、`<use>`/`<foreignObject>`/`A` 圆弧/坏 XML/超限回退占位）；
    GIF 首帧（`gif`）；远程图片（`aimio-update::remote_image` 下载/磁盘缓存/清理/残片，
    `RemoteImages` 后台线程+`mpsc`+`ui.waker()`、失败去重不重试）；W4 HTML 图片部分先行
    （`preview/html/{mod,build,parse}.rs` 白名单扫描/渲染、`img`/`picture` 暗色源、块级+
    段落混排内联图片、连续图片 `ui.flow()` 流式、`width` px/%/style、Markdown `[![…](…)](…)`）。
  - 关键修复（P-018）:窗口化 `BlockWindow` 仅在连续同窗口帧回填测量；`panes.rs` 目录跳转
    「估计跳 → 提前写下一帧 preview_scroll → 等一帧 → 按实际渲染对齐」24 帧内收敛；
    `md_window::estimate` Mermaid 按源码行数、HTML 图片 180/其余 24。
  - 已知限制（已记文档/backlog）:ArcMD 本地大 SVG（`flow-zh-CN.svg` 等）含 `A` 圆弧/CSS
    类/`<use>` → 占位「path arc」；HTML `align` 不传播跨块；W4 脚注/引用式链接/`==高亮==`
    未做；`xtask` 样本远程图 URL `example.com/remote.png` 仅作失败样例。
- **W4 待开工**（先写 `docs/design/specs/phase-3/04-w4-html-footnotes-highlight.md`）:
  - HTML 余项:align 传播（`div/p align=center` 等）、W4 合同剩余标签/细节、图片 `alt`/尺寸边界；
  - 脚注:上标编号链接 + 文末编号定义 + `↩` 回链 + 点击滚动定位；
  - `LinkReference` / `ImageReference` 解析 `Definition` 渲染，`Definition` 块不直接显示；
  - `==高亮==` 行内高亮（亮/暗底色 token），保留原文偏移；翻译切分/缓存键零回归；
  - 单测 + shot + 所有者目测。
- **W5 待开工**:表格单元格富文本/列宽/宽表横滚 + 图片 lightbox（1x~3x、遮罩、拖动平移）。

## 上一轮完成了什么(3~5 条)

- W3 基础实现（`0dc8f8f`）与验收反馈修正（`ed4595a`）：目录跳转/窗口化测量修复（P-018）、
  时序图底部参与者框、HTML 白名单图片先行、SVG 渐变/`<image>` 兼容、远程徽章实测显示。
- 新增/更新测试:lib 134 例（Mermaid 5、SVG 7、图片解码 4、HTML 5 等）、集成
  `tests/diagrams_images.rs` 5 例、`aimio-update` 26 例；全 workspace 测试通过。
- 门禁:fmt / clippy / check / test workspace / check-size / check-secrets 全绿；perf
  `long.md` preview open 16.9ms、steady p50 1.2 / p95 1.3 / max 1.4ms PASS。
- 文档:#03-w3 设计稿（§5 修正/§6 验收记录）、`02-app-modules.md`、roadmap、pages.md、
  CHANGELOG、P-018、本 CONTEXT；shot:`tmp/shots/w3-fix-{light,dark}.png`、
  `w3-html-remote.png`。
- 所有者 2026-12-15 实机目测 W3 验收通过（含 Mermaid 目录跳转、ArcMD README 图片/远程徽章）。

## 下一步(下会话从这里开工)

1. **W4 开工（先设计稿后代码）**:写 `specs/phase-3/04-w4-html-footnotes-highlight.md`（边界/
   文件结构/测试/验收）→ 实现 HTML align 与余项 + 脚注体系（`aimio-md` 已有
   FootnoteDefinition/FootnoteReference 节点与 `Document::footnote_definition`）+ 引用式
   链接/图片 + `==高亮==` token（沿用 `NodeKind::Highlight`）→ 单测/布局测试/shot/门禁 →
   所有者实机目测。
2. 完成后 W5：表格富文本/宽表横滚、图片 lightbox。
3. Phase-1 §10 blocked / Q-098 仍待外部条件。

## 未决问题

- W4 HTML 脚注/引用式链接/高亮需先核对 Phase-3 合同与现有 `aimio-md` 解析（节点/偏移/翻译
  切分缓存键）→∞ 先写设计稿，避免回归翻译切分。
- ArcMD 本地大 SVG 圆弧/CSS/`use` 支持见 backlog（W3 子集外占位，合同允许）。
- `md_window::estimate` 对 HTML 块/图片为粗估（实测回填）；编辑中窗口化跳动可后续做锚定
  滚动优化（非阻塞）。
- Phase-1 卸载式清理 blocked;Q-098 更新源仍指原项目;cpui `ui.image` 转场帧不渲染;Switch
  场景树行 press 不可达;分屏滚动同步/译文滚动目录高亮待做;目录面板 docked 需 ≥1660;models.dev
  首次为空;设置页返回入口宽度 256;briefs 95 超上限、tmp 文件数待清。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 红线**:只新增 `gif`/`roxmltree`;禁 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/
  image;不新增 crate;不改配置 schema;网络只在 `aimio-update`(ureq+代理)。
- **cpui 响应矩形滞后一帧(P-018)**:窗口化/滚动测量只在连续同窗口帧回填;跳转要「请求偏移
  提前写入 preview_scroll + 移动后等一帧 + 按实际渲染对齐」；`scroll.rect()` 在滚动区返回 0，
  对齐用 `page.top`。`window.measure(index, rect.h)` 在窗口变化帧会写错块高。
- **HTML 环节**:`NodeKind::Html` 既是块级也是内联节点;段落含图片走 `html::render_paragraph`;
  `ui.flow()` 流式需要 `ImageOptions.compact=true` 让 `md_image` 不 `w_fill`;HTML 图片不显示
  alt 题注;占位 compact 只显示图标+原因。模块拆 `html/{mod,build,parse}.rs`（单文件 ≤600）。
- **SVG**:渐变用首个 stop 近似;`<image>` 跳过;`fill/stroke="url(#id)"` 未定义=透明;不要
  再把 `url()` 当错误;`<rect rx>`/CSS class/`<use>`/`A` 圆弧未支持。
- **许可**:plinth Apache-2.0 适配保留声明;Winc GPL 只读;KaTeX 字体 OFL;THIRD-PARTY-NOTICES
  入口。`standards/02 附录 A` 已记 gif/roxmltree 锁定版本。
- **cpui 画布/主题/动效/缓存/网络等**:沿用先前 P-001~P-017 与各 standards;文档与单文件
  行数硬卡 `scripts/check-size`(活文档 ≤300 行、源文件 ≤600 行、CONTEXT ≤150 行)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Windows 用
  `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩);tmp/ 调试产物可清。

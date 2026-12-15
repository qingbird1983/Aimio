# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**W3 验收反馈修正：Mermaid 跳转/时序图底部框 + HTML 图片/远程图片**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收。
- **Phase-3 合同**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5;只新增 `gif`+`roxmltree`
  (已入 `aimio-app [dependencies]`),其余禁引。W0/W1/W2 完成并验收。
- **W3(2026-12-15)**:实现提交 `0dc8f8f`;所有者实机验收发现两问题(见截图):
  1. Mermaid 图显示不完整(实际是**大纲跳转到「序列图」落到流程图区域**,加上时序图缺底部参与者框);
  2. ArcMD README 远程图片不下载(文档图片是 HTML `<img>`/`<picture>` 与 `[![…](…)](…)`,W3 只接
     了独立 Markdown 图片)。
  本轮已完成修正(未提交,待门禁通过后本地提交):
  - **窗口化/目录跳转**(P-018):cpui `Response::rect()` 滞后一帧 → `BlockWindow` 增 `range`，
    只有连续同窗口帧才 `measure` 回填(重解析 `retain` 清空);`render_document` 只在本帧窗口稳定
    且目标渲染时返回 `jump` 窗口 y 与 `jump_rendered`，否则返回估计内容 y;`panes.rs` 跳转:
    未渲染先按估计跳并提前写下一帧 `preview_scroll`,移动后等一帧(只递减)/稳定后按 `target -
    page.top` 校正，最多 24 帧，对齐即停。`md_window::estimate`:Mermaid 按源码行数估高
    (120+lines*28,200~640)、HTML 图片 180/其余 HTML 24、空壳/图片块。
  - **Mermaid**:时序图事件底后补底部参与者框(同列宽,生命线止于框顶)。
  - **HTML 环节先行**(W4 HTML 部分):`preview/html/{mod,build,parse}.rs` 取代 html.rs 占位。手写
    扫描器(标签/属性/注释/script/style 跳过/实体解码/容错);白名单块级+行内(div/p/details/
    summary/h1-h6/span/a/br/hr/kbd/code/sub/sup/strong/em 等;未知标签保文字);`img`/`picture`
    暗色 `source` 选源;`width` 支持 px/%/内联 style;连续图片 `ui.flow().w_fill().justify_center()`
    流式换行;HTML 图片不显示 alt 题注(占位仍显示,compact 模式);`md_image::ImageOptions
    {max_width,caption,compact}`，新增 `render_html_image`;`html::render_paragraph` 处理段落内
    联 `<img>` 与 `Link→Image`;`md_view` Paragraph:单 `Image`、单 `Link(Image)` 按块级图,
    `html::node_has_image` 走混排;`md_inline` 的 `NodeKind::Html` 走 `html::inline_runs`。
  - **SVG 兼容**:`linearGradient`/`radialGradient` 收集首个 stop 颜色(含 opacity)→
    `fill/stroke="url(#id)"` 近似纯色(未定义=透明,不再整图失败);`<image>` 跳过不加载(不再
    回退);`<use>`/`<foreignObject>`/`A` 圆弧/坏 XML/超限仍占位;测试改用 `<use>` 作为子集外。
  - **样本/截图**:`xtask sample.md` 增 HTML 图片/远程图/kbd 样例;shot 生成 `tmp/shots/
    w3-fix-light.png`、`w3-fix-dark.png`(自建 `tmp/samples/w3-fix.md`)、`w3-html-remote.png`
    (ArcMD README 首屏,badges 流式一行,远程 8 徽章已缓存并显示)。
  - **测试**:新增 HTML parse 3 + html 2、SVG 渐变/`<image>` 2、Mermaid 时序底部框断言、
    集成 `tests/diagrams_images.rs` 5 例(新增 html 块/内联/链接包图、大纲跳转对齐+图完整在
    视口)。
  - **文档**:`03-w3-mermaid-svg-images.md`(§4/§5/§6 缩写重写)、`02-app-modules.md`、
    roadmap W3、pages.md 预览行、CHANGELOG、P-017(既有)、`P-018`(本轮)、CONTEXT 本卡。
  - 已知限制:`flow-zh-CN.svg` 等 ArcMD 本地大 SVG 含 `A` 圆弧/CSS class/`use` → 仍占位
    「path arc」;远程 SVG 中 `<style>`/CSS 类不解析;HTML `<kbd>` 只转 code run;align 不传播
    到兄弟块;W4 脚注/引用式链接/`==高亮==` 未做。
- **W3 待所有者复测**:Mermaid 三图与目录跳转(点击大纲「序列图」对齐)、底部参与者框、
  本地 SVG/GIF、ArcMD README 的 HTML 图片与远程徽章、真实代理链路、亮暗配色。
- **W4 剩余**:HTML align 传播/剩余标签完善 + 脚注(上标/文末定义/↩ 回链/点击定位) +
  `LinkReference`/`ImageReference` + `==高亮==`(需先写 `specs/phase-3/04-*.md`)。
- **W5**:表格富文本/宽表横滚 + 图片 lightbox。

## 上一轮完成了什么(3~5 条)

- W3 基础实现提交 `0dc8f8f`(Mermaid/SVG/GIF/远程图片/主题/i18n、文档、shot)。
- 修复目录跳转与窗口化高度表(稳定窗口才测量 + 跳转对齐 + 提前 preview_scroll)、Mermaid 估算、
  时序图底部参与者框。
- 落地 HTML 图片先行的白名单解析/渲染、`picture` 暗色源、流式连续图片、`width`、混排段落、
  Markdown 链接包图;SVG 渐变近似与 `<image>` 忽略。
- 远程图片链路实测:本地 mock server 成功下载 PNG;ArcMD README 的 shields/trendshift/
  hellogithub/awesomemygo 远程徽章下载落盘并渲染(缓存位于 `%APPDATA%\Aimio-MD\cache\
  remote-images`)。
- 新增/更新测试、shot、文档、P-018;全门禁/全测试/perf 通过;本轮修正已本地提交(见 git log)。

## 下一步(下会话从这里开工)

1. **等所有者复测 W3 修正**(重点:大纲跳转、Mermaid 三图/Timing 底部框、ArcMD README 图片与
   代理链路)。有问题优先看 `preview/html/`、`svg/parse.rs`、`panes.rs` jump。
2. **W4 开工**:先写 `docs/design/specs/phase-3/04-w4-html-footnotes-highlight.md`,再做剩余
   W4(脚注上标+文末定义+↩ 回链+定位;LinkReference/ImageReference;`==高亮==` 亮暗 token、
   原文偏移/翻译键零回归;HTML align 传播与 W4 合同剩余标签)。
3. W5 表格/lightbox。
4. Phase-1 §10 blocked / Q-098 仍待外部条件。

## 未决问题

- W3 修正待所有者实机复测;代理链路 not run(本机直连可下载,代理自动检测走 `effective_proxy`)。
- ArcMD 本地大 SVG(`flow-zh-CN.svg` 等)因圆弧/CSS/`use` 占位;如需完整显示需扩展 SVG 子集
  (`A` 圆弧解析、`<style>` class、`<use>` 引用、clip/mask),记 backlog。
- `xtask sample.md` 远程样本用 `https://example.com/remote.png`(返回 HTML→占位),仅作失败
  样例;真实图片验证用真实 URL。
- `md_window::estimate` 对 HTML 块/图片为粗估(实测回填);编辑中窗口化跳动可后续用锚定滚动
  优化。
- Phase-1 卸载式清理 blocked;Q-098 更新源仍指原项目;cpui `ui.image` 转场帧不渲染;Switch
  场景树行 press 不可达;分屏滚动同步/译文滚动目录高亮待做;目录面板 docked 需 ≥1660;models.dev
  首次为空;设置页返回入口宽度 256;briefs 95 超上限、tmp 文件数待清(收尾可清调试产物)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 红线**:只新增 `gif`/`roxmltree`;禁 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/
  image;不新增 crate;不改配置 schema;网络只在 `aimio-update`(ureq+代理)。
- **cpui 响应矩形滞后一帧(P-018)**:窗口化/滚动测量只在连续同窗口帧回填;跳转要「请求偏移
  提前写入 preview_scroll + 移动后等一帧 + 按实际渲染对齐」。`scroll.rect()` 在滚动区返回 0，
  对齐用 `page.top`。`window.measure(index, rect.h)` 在窗口变化帧会写错块高。
- **HTML 环节**:`NodeKind::Html` 既是块级也是内联节点;段落含图片走 `html::render_paragraph`
  (顺序保留 Markdown 行内区间 + HTML 图片组);`ui.flow()` 流式需要子项自然宽度 →
  `ImageOptions.compact=true` 让 `md_image` 不 `w_fill`;HTML 图片不显示 alt 题注;占位时
  compact 只显示图标+原因。
- **SVG**:渐变用首个 stop 近似;`<image>` 跳过;`fill/stroke="url(#id)"` 未定义=透明;不要
  再把 `url()` 当错误;`<rect rx>`/自动换行/CSS class 未支持。
- **许可**:plinth Apache-2.0 适配保留声明;Winc GPL 只读;KaTeX 字体 OFL;THIRD-PARTY-NOTICES
  入口。`standards/02 附录 A` 已记 gif/roxmltree 锁定版本。
- **cpui 画布/主题/动效/缓存/网络等**:沿用先前 P-001~P-017 与各 standards;文档与单文件
  行数硬卡 `scripts/check-size`(活文档 ≤300 行、源文件 ≤600 行、CONTEXT ≤150 行)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Windows 用
  `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩);tmp/ 调试产物可清。

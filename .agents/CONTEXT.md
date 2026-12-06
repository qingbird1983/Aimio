# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-06（会话主题：**Q-040~Q-043 Markdown 渲染覆盖与飞书文档主题**）

## 当前状态（对照 roadmap 看板）

- **Q-040~Q-043 ✅ 2026-12-07（所有者验收通过）**：阅读区飞书文档主题（亮 / 暗）、
  frontmatter 元数据表（默认折叠）、代码高亮、数学公式（行内基线对齐）、Mermaid、图片
  （相对路径 + HTML img、居中 + 题注）。
- **Q-039 ✅**：内置免费源 / 模型分段配置；**待所有者手验**。
- **Q-038 🔄**：剩目录联动收尾（模型别名、按模型连通性、「从其他工具导入」按需）。
- Q-037 / Q-036 / Q-034 / Q-033 / Q-032 / Q-030 ✅；Q-031 待手验；Q-027 待目测。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-040~Q-043）

- **文档主题**：`crates/loommd-app/src/document_theme.rs`
  - 飞书 token（正文 16/26、标题 26/22/20/18/16 **字重 500**、链接 #336df4、引用 2px、
    列表蓝、表格 14/22 **圆角 8**），亮 / 暗两套；`KitTheme::update` 覆写 `link`，
    启动与切主题后各重放一次。**视觉基准见 `docs/design/ui/visual-baseline.md`。**
  - 改用 gpui-base 底层 `TextView` + `TextViewStyle`（组件 facade 不暴露 heading 字重、
    link、正文色），预览与译文块共享同一套样式。
- **frontmatter**：`loommd-md` 打开 `constructs.frontmatter`，新增 `NodeKind::Yaml`
  （翻译层归 Verbatim）；`loommd-app/src/frontmatter.rs` 解析简单 YAML 并渲染元数据表
  （112 稿：key 列 8rem 灰底、行分隔线、圆角 8、14px）。**默认折叠为一行**（title +
  「展开」），点击展开 / 收起；状态用 `window.use_keyed_state` 按文档位置存，
  注意 header 元素 id 必须与 keyed-state id 不同（同 id 会让点击失效）。
- **图片**：`html_img.rs`（HTML `<img src alt width>` 解析 + 插件，块级 / 行内）；
  `image_source` 相对路径按文档目录解析；块级图片**水平居中**，`alt` 作 12px 灰色题注。
- **代码高亮**：根 `Cargo.toml` 的 gpui-kit 加 tree-sitter-javascript / typescript / python /
  rust / bash / sql；`document_theme` 按亮暗设置 `HighlightTheme`。
- **数学**：`math/`（`mod.rs` / `dom.rs` / `engine.rs` / `engine_paint.rs`，移植 quiet-md
  math.rs，MIT）+ `math_plugin.rs`（`$…$` 行内、`$$…$$` 块级）；KaTeX 字体 20 个 ttf 在
  `assets/fonts/katex/`，启动时 `math::load_fonts`，SVG 片段由 `AppAssets` 提供。
  行内公式高度固定为正文行高、基线对齐正文字基线（`math::inline_view`），不撑行。
- **Mermaid**：`mermaid.rs`（移植 quiet-md mermaid.rs，MIT）+ vendored `vendor/pele-rs`
  （MIT/Apache-2.0/BSD-3-Clause/0BSD，含 NOTICE）；同步绘制 + 按源码/宽度/主题缓存；
  飞书配色（节点浅蓝底/边、箭头蓝，`themeVariables` 传系列色），失败显示原因与源码。
  根 `Cargo.toml` 的 `exclude` 已把 vendor 排除出 workspace（不参与 lint / 测试），
  `scripts/check-size` 也排除 `*/vendor/*`。
- **设计文档**：`docs/design/plans/phase-7-markdown-rendering.md`（§12 验收证据）。

- **界面字体与文档一致**（所有者 2026-12-07 验收通过）：`boot.rs` 显式把 Kit 主题字体设为
  `.SystemUIFont`；侧栏 / 分组 / 页面标题字重统一 500（`typography::HEADING_WEIGHT` 与
  `ROW_WEIGHT` 都是 MEDIUM），不再用 600/700。视觉基准 §1 已写明。

## 验收证据（分级，不混用）

- **passed（真机，`排版语法演示.md`）**：亮色主题全项；暗色主题（临时 APPDATA）；
  frontmatter 五种字段；8 种语言高亮；行内 3 + 块级 3 公式；flowchart + sequence；
  `<img src="Icon.png" width="240">` 按 240 宽显示。
- **passed（单测 / 门禁）**：`cargo test --workspace --locked` 全绿（loommd-md 15 条解析、
  loommd-app 54 条）；clippy `-D warnings`；fmt；check-size（3 项软提醒）；check-secrets。
- **not run**：行内公式与中文混排的逐像素调距；脚注上标；嵌套有序列表字母编号；
  超长 Mermaid 图性能；暗色主题与设计稿逐项比对；macOS / Linux。

## 下一步

1. Q-038 目录联动收尾；Q-039 / Q-031 手验。
2. Markdown 渲染的已知差异按需收：脚注上标、`==高亮==`、嵌套字母编号（上游）、
   超大图片 max-width、Mermaid 首次绘制移后台、行内大分式的上边界。
3. 视觉类任务开工先读 `docs/design/ui/visual-baseline.md`（AGENTS 已挂在必经流程）。

## 坑与注意

- **P-025（新）**：视觉任务不要照参考实现的 CSS 字面值/最小连通实现。开工先读
  `docs/design/ui/visual-baseline.md`，按实物与 112 稿逐项对照；表格圆角 8、标题 500、
  图片居中 + alt 题注、Mermaid 彩色都在基准里写死。
- **P-024（新）**：多个 tree-sitter 语言 feature 后 rustc 命令行超 Windows 限制，sccache
  spawn 失败；构建时 `$env:RUSTC_WRAPPER=""`。见 `.agents/pitfalls/P-024-sccache-tree-sitter-feature.md`。
- **vendor 不参与门禁**：pele-rs 放 `crates/loommd-app/vendor/`，根 Cargo.toml `exclude`
  + check-size 排除 `*/vendor/*`；新增 vendor 依赖时照此办。
- **frontmatter 解析是自研轻量版**：只认顶层简单映射与 `>-` / `|-` 块标量；复杂 YAML
  会回退成代码块（与 gpui-kit 插件同口径）。改它时同步 `loommd-md` 的 `NodeKind::Yaml`。
- **插件是每帧重建的**：`panes.rs::markdown_extensions()` 每帧构造一次；gpui-base 用
  parser configuration 比较避免重解析，不要在插件里放昂贵状态。
- **公式 / Mermaid 都在 render 时绘制**：Mermaid 首次同步绘制（有缓存）；不要在热路径
  再加无缓存绘制。
- **frontmatter key 列宽 8rem**：容纳 `description` 不换行；改窄会折行。
- **图片宽度**：HTML `width` 只作显示宽度；没有 max-width，超宽图片会按原尺寸撑出列宽
  （大图后续加限制，记 backlog）。
- **暗色文档主题是独立 token**：不要直接复用界面 `foreground` 以外的颜色猜；改色改
  `document_theme` 的 `DARK` 表。
- **tmp 探针**：用完删 `tmp/mdshot`、`tmp/dark-appdata`。

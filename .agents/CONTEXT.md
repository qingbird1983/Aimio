# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-20 · 会话主题：**Phase-12 统一 Markdown 排版基座（W1 内核+影子对比+绘制/交互环节已入库 → W2 阅读切换）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；Phase-1~11、Q-154~Q-165 已闭环；当前版本 0.1.0 不升。
- **Phase-12 进行中**（所有者 2026-12-20 确认开工，设计稿 §9 按推荐口径确认）：
  - 合同：`docs/design/plans/phase-12-unified-markdown-base.md`（定稿）。
  - 设计稿：`docs/design/specs/phase-12/00-unified-markdown-base.md`（定稿）。
  - ADR-0014 生效（部分取代 ADR-0013）；W0 审计：`docs/design/specs/phase-12/w0-audit.md`。
  - **W1 进展记录**：`docs/design/specs/phase-12/w1-kernel.md`（内核主体/影子高度对比/性能回测/G1~G9 处置）。
- **W1 已完成（已入库 `b491aa0` + 收尾提交）**：
  - `crates/aimio-app/src/md_base/`：统一输入 `RichDoc` → `LaidDoc/LaidBlock/Item`；块级缓存/局部重排/窗口化/离屏降级（`cache.rs`、`cache_estimate.rs`）；块内坐标统一。
  - 块/行内环节：代码块（`code.rs`：高亮/行号/语言胶囊/折行·复制胶囊/横滚/卡头圆角/内缘高光/外框）、Mermaid、块公式、块图/段落内联图、HTML 块/表格/图片（`html.rs` + `html_table.rs`：单元格图片/连续同对齐多图流式）、Callout 卡片（图标+描边）、frontmatter 折叠/展开、脚注定义与链接/任务热点、`<kbd>/<sub>/<sup>`（`inline_html.rs`）、引用式链接/图片解析；行内公式真实 TeX 混排（`math_inline.rs` + `math_inline_source.rs`）。
  - 交互契约：`UiState`/`BlockUiState`（悬停/复制/frontmatter 展开/代码不折行）进块级缓存键；`Item::{FillCorners, Icon, Border, Action}`；ActionKind = CodeWrap/CodeCopy/FrontmatterToggle/TableCopy。
  - 模型层 `aimio-richtext::meta`（G1/G2/G4/frontmatter 摘要）；`richtext/display_meta.rs` 委托它。
  - 影子对比正式门禁：`md_base::shadow_tests::shadow_preview_vs_base_corpus` 全绿；性能回测优于 Phase-11 基线。
  - **G9 = 硬换行**：预览 `html::inline_runs` 与 `richtext/tests_phase11_w3_table.rs` 已同步。
  - 文件已拆分守 600 行：`blocks.rs` / `blocks_table.rs` / `images.rs` / `inline.rs` / `inline_spans.rs` / `html.rs` / `html_table.rs` / `code.rs` / `math_inline.rs` / `math_inline_source.rs` 等。
- 旧预览仍是唯一用户路径（W1 未接入用户路径）；未改 `third_party/cpui`、未新增 crate、未升版本号、未推送。

## 下一步：W2 阅读切换

1. App 持有 `RichDoc`（`source_doc` 旁新增 `source_rich`）、`md_base::LayoutCache`、`md_base::UiState`、复制反馈计时、阅读选择状态。
2. `workspace/panes.rs::reading_body` 走 `LayoutCache::layout_windowed_with_ui` → 内容列 `ui.canvas` + `paint_doc`；图片层按 `Item::Image` 矩形叠加（位图 `ui.image` / GIF 帧 / SVG canvas）。
3. 交互覆盖层：链接/脚注（继续用 `app.footnote_index` → `link_jump`、`handle_link_click`）、任务（`task_at` → 原文字节 `[ ]` 偏移）、`Item::Action` 透明可访问按钮（代码折行/复制、表格复制、frontmatter 展开）、悬停态 `BlockUiState` 写入、滚动目标/大纲 tops 取 `LaidDoc.tops`。
4. 内部回退开关（开发内部，不进用户配置）可切回旧预览；用双路径截图对比做逐行行盒/绘制项校验与视觉修正。
5. W2 稳定后再 W3（翻译/缩略图）、W4（编辑收编 + 显示开关）、W5（清理/结构守卫/报告）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座：阅读/翻译/编辑/缩略图只是覆盖层，只做各模式覆盖层，不再另起排版。
- 编辑激活 = **整页所有块同时处于编辑态**（不是光标所在块才可编辑），光标随处游走，块高变化下方块整体下移。
- 编辑真源保留富文档模型 `RichDoc`（ADR-0013 核心继续有效）；阅读/翻译/缩略图也由 Markdown→解析→导入统一模型。
- 源码符号显隐是显示参数（默认隐藏=渲染结果 + 全局「显示 Markdown 标记」开关，落位设置 › 外观，默认关），光标接触 reveal 顺延；复杂块沿用现有显示态。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；缩略图卡片 W3 切换。
- 禁止 `md_base` 排版直接读 `aimio-md` AST；禁止模式层自算坐标/行盒/折行/列宽/块间距。
- 迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；随包任务/文案/主题走现有机制；不新增 crate、不改 cpui、不升版本号、不推送。

## 关键证据 / 注意

- 测试命令（PowerShell）：`cargo test --workspace --locked`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。
- 性能采样：`cargo test -p aimio-app --lib md_base::tests::probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 影子对比：`cargo test -p aimio-app --lib md_base::shadow_tests -- --nocapture`（正式测试，非 ignored）。
- 2026-12-20 命中：终端中文输出可能乱码，以 Read/Edit 文件内容为准；新源文件 ≤600 行、设计稿 ≤500 行、ADR ≤100 行、CONTEXT ≤150 行。
- 2026-12-20 命中：W1 收尾已入库（`md_base/` 多文件 + `code.rs`/`math_inline*.rs`/`html_table.rs`）；W2 开工前工作区应干净，提交前跑全门禁。`RichDoc` 顶层块与 `Document` 顶层块按序一一对应（含 Definition），`LaidDoc.blocks` 跳过 Definition 块 → 大纲/脚注跳转需做可见块索引映射。
- 2026-12-20 命中：`md_base` 行内折行复用 `preview::inline_text::wrap_styled`；`paint_doc` 只吃 `Item`，位图与覆盖层（选区/透明按钮）由 W2 阅读覆盖层叠加，不重算尺寸。
- 2026-12-20 命中：`preview/html/build.rs` 由 `pub(super)` 改为 `pub(crate)` 是基座复用 HTML 片段解析所需（G3），不是再生第二套 HTML 解析。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。

# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-20 · 会话主题：**Phase-12 统一 Markdown 排版基座（W0 已提交 → W1 内核/影子对比/性能回测）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；Phase-1~11、Q-154~Q-165 已闭环；当前版本 0.1.0 不升。
- **Phase-12 进行中**（所有者 2026-12-20 确认开工，设计稿 §9 按推荐口径确认）：
  - 合同：`docs/design/plans/phase-12-unified-markdown-base.md`（定稿）。
  - 设计稿：`docs/design/specs/phase-12/00-unified-markdown-base.md`（定稿）。
  - ADR-0014 生效（部分取代 ADR-0013）；W0 审计：`docs/design/specs/phase-12/w0-audit.md`。
  - **W1 进展记录**：`docs/design/specs/phase-12/w1-kernel.md`（内核主体/影子高度对比/性能回测/G1~G9 处置）。
- **W1 已完成（待提交或已入库，以 git 为准）**：
  - `crates/aimio-app/src/md_base/`：统一输入 `RichDoc` → `LaidDoc/LaidBlock/Item`；块级缓存/局部重排/窗口化/离屏降级（`cache.rs`、`cache_estimate.rs`）；块内坐标统一。
  - 块/行内环节：代码高亮/行号/语言胶囊（`blocks.rs`）、Mermaid（布局+绘制+回退）、块公式（TeX 布局+绘制）、块图/段落内联图（同步解码+题注+分段）、HTML 块/表格/图片（`html.rs`）、Callout 卡片、frontmatter 摘要、脚注定义与链接/任务热点（`link_at`/`task_at`）、`<kbd>/<sub>/<sup>`（`inline_html.rs` 移入基座，编辑页共用）、引用式链接/图片解析。
  - 模型层新增 `aimio-richtext::meta`（G1 定义表、G2 脚注索引、G4 图片 meta 含 title、frontmatter 摘要）；`richtext/display_meta.rs` 委托它。
  - 影子对比正式门禁：`md_base::shadow_tests::shadow_preview_vs_base_corpus`（CORE/COMPLEX/EXTRA/IMAGE × 多宽度 × 亮暗，逐块高度/top 容差 0.01px，全绿）。
  - 性能回测（测试构建）：200KB steady 0.76ms / scroll 窗口 0.75ms；1MB 导入 263ms + 首次排版 133ms、稳态 4.34ms、窗口滚动 4.43ms——优于 Phase-11 基线（1.56/3.90/9.98ms；1MB 2260/21.23/53.56ms）。
  - **G9 已由所有者确认 = 硬换行**：预览 `html::inline_runs` 的 `Block::Break` 同步为换行；`richtext/tests_phase11_w3_table.rs` 已知边界测试改为 `x\nz` 两行。
  - 文件已拆分守 600 行：`blocks.rs` / `blocks_table.rs` / `images.rs` / `inline.rs` / `inline_spans.rs` / `html.rs` / `cache.rs` / `cache_estimate.rs` 等。
- 旧预览仍是唯一用户路径（W1 未接入用户路径）；未改 `third_party/cpui`、未新增 crate、未升版本号、未推送。

## W1 剩余（收尾后才进 W2）

1. 影子对比补逐行行盒/绘制项差异与亮暗截图对比（当前只比顶层块高度/top）。
2. 行内公式真实 TeX 混排（当前行内公式按行内代码样式兜底，块公式已真绘）。
3. 位图层绘制适配（`Item::Image` 已带解码内容/矩形，但 cpui `Painter` 无位图绘制入口，需 W2 覆盖层图片层）。
4. 交互/细节环节迁入：HTML 表格单元格图片/多图流式排布、callout 图标/描边、frontmatter 折叠按钮、代码 pill 悬停/复制/折行切换、表格复制/横滚/虚拟化、Mermaid 错误态细节、锚点（大纲/脚注）。
5. 通过后把 `workspace/panes.rs` 阅读路径切到 `md_base`（W2，保留内部回退开关），再 W3/W4/W5。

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
- 2026-12-20 命中：W1 工作区已有本会话未提交改动（md_base 多文件、`preview/html/mod.rs`、`preview/html/build.rs` 可见性、`aimio-richtext/src/meta.rs`+`lib.rs`、`richtext/display_meta.rs`、`richtext/mod.rs`、`richtext/layout_inline.rs`、`richtext/tests_phase11_w3_table.rs`、docs/CHANGELOG/CONTEXT）；提交前跑全门禁。
- 2026-12-20 命中：`preview/html/build.rs` 由 `pub(super)` 改为 `pub(crate)` 是基座复用 HTML 片段解析所需（G3），不是再生第二套 HTML 解析。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。

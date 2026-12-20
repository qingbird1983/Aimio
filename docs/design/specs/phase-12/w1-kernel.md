# Phase-12 W1：统一内核、影子对比与性能回测

- 状态：进展记录（2026-12-20，内核主体与影子高度对比通过；绘制项/交互环节与 W2 切换未完）
- 日期：2026-12-20
- 关联：[Phase-12 设计稿](00-unified-markdown-base.md) · [W0 审计](w0-audit.md) ·
  [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) · [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md) ·
  [roadmap](../../roadmap/00-roadmap.md)
- 何时读：推进 W1 收尾（逐项绘制/交互迁入）与 W2 阅读切换前

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| 影子对比（顶层块高度/top，含块前间距） | **passed**：CORE/COMPLEX/EXTRA/IMAGE 四组语料 × 列宽 672/820 × 亮暗 = 16 组，0 差异（容差 0.01px） | `md_base::shadow_tests::shadow_preview_vs_base_corpus`（已转正式测试，纳入 `cargo test`） |
| 块级缓存与局部重排 | **passed（单测）**：稳态重复排版全命中；仅改 1 块时只重排该块，其余命中、下方块按高度差整体平移；宽度变化全篇重排 | `md_base::tests::layout_cache_reuses_unchanged_blocks_and_only_relays_out_changed_block` |
| 窗口化与离屏降级 | **passed（单测）**：视口（含 800px 余量）外未命中块以估算高度占位且不带绘制项；进入视口后实排并缓存 | `md_base::tests::windowed_layout_defers_offscreen_blocks_until_they_enter_viewport` |
| 200KB / 1MB 性能回测 | **passed（测试构建采样）**：见 §3，不劣于 Phase-11 基线 | `md_base::tests::probe_cache_performance_200kb_and_1mb --nocapture` |
| G1~G9 口径 | **passed（部分）**：G1/G2/G4 提升到 `aimio-richtext::meta`；G3/G5/G6/G8 基座接入；G9 所有者确认=硬换行并同步预览 | §4 |
| 绘制项/行盒逐项对比 | **not run**：影子工具当前只比顶层块高度/top；行盒/绘制项一致性与截图走查留待 W1 收尾 | §5 |
| 预览路径切换（W2） | **blocked（前置未完）**：待 W1 剩余绘制/交互环节迁入后切换，保持旧预览为唯一用户路径 | §5 |

## 2. 内核落地内容

- **输入唯一**：`RichDoc` → `md_base::LayoutCache::layout/layout_windowed`；基座不读 `aimio-md` AST。
- **块级缓存**：缓存键 = 顶层块语义哈希 + 块环境（引用/列表深度、任务完成、首块、编辑态、HTML 对齐传播）+ 列宽 + 亮暗/字号/行高/`still`/`strike`/显示参数；未变块复用 `Rc<LaidBlock>`。
- **块内坐标**：`LaidBlock` 的绘制项/行盒改为块内坐标（与设计稿 §3.2 一致），`tops` 保存内容坐标；绘制/查询叠加 `top`。
- **块环节**：段落/标题/列表任务/普通引用/Callout 卡片/GFM 表格/代码（语法着色 + 行号 + 语言胶囊 + 卡头分隔线）/块公式（`preview::math` 布局+绘制）/Mermaid（布局+绘制+失败回退）/块图片与段落内联图片（同步解码、尺寸缓存、圆角/题注/内联分段）/HTML 块与表格（raw → 片段解析/表格/图片）/frontmatter 读态摘要/脚注定义（编号+回链热点）/分隔线/源码回退。
- **行内**：富文本样式、`<kbd>/<sub>/<sup>` 标签状态机、链接/引用式链接解析与 `Item::Link` 热点、脚注上标编号与链接、图片引用图解析、高亮/删除线/行内代码；行内公式当前按行内代码样式兜底（真实 TeX 行内混排留 W1 收尾）。
- **查询/绘制**：`hit_test`、`caret_rect`、`selection_rects`、`link_at`、`task_at`、`paint_doc`（文本/底色/公式/Mermaid；位图与任务勾选命中项由覆盖层按 `Item` 绘制）。
- **模型只读辅助**：新增 `aimio-richtext::meta`（`doc_meta` 定义表/脚注编号回链、`image_meta`/`image_source_meta`/`image_object_meta` 含 title、`frontmatter_summary`、`normalize_label`/`definition_url`）；`richtext/display_meta` 改为委托，不再自行解析源码片段。

## 3. 性能回测（测试构建，`probe_cache_performance_200kb_and_1mb`）

| 场景 | 结果（近期运行） | Phase-11 基线 | 结论 |
|---|---|---|---|
| 200KB（204,868B，928 顶层块）导入 | 46.0ms | — | 参照 |
| 200KB 首次整篇排版 | 29.1ms | 1MB open 2260ms（规模不同） | 不用于直接比较 |
| 200KB 稳态重排（全命中） | 0.76ms | steady p95 1.56ms | 优 |
| 200KB 窗口化滚动（10 视口平均） | 0.75ms | scroll p95 3.90ms | 优 |
| 1MB（1,048,779B，4713 顶层块）导入 | 263.2ms | — | 参照 |
| 1MB 首次整篇排版 | 132.9ms | open 2260ms（含导入/渲染） | 优（合计约 396ms） |
| 1MB 稳态重排（全命中） | 4.34ms | scroll 21.23ms / type 53.56ms | 优 |
| 1MB 窗口化滚动（10 视口平均） | 4.43ms | scroll 21.23ms | 优 |

说明：采样在测试构建（optimized + debuginfo）下、单线程同步执行；不含覆盖层绘制成本与真实 60FPS 帧循环；数字记在测试输出与 git 记录，不作硬性时间断言以免抖动误报。

## 4. G1~G9 处置

- **G1 定义表 / G2 脚注索引 / G4 图片解析**：`aimio-richtext::meta` 唯一实现；引用式图片源码解析时附带定义行还原图片节点，保留 title；编辑展示页委托同一份结果。
- **G3 HTML 渲染**：基座 `md_base/html.rs` 吃 `HtmlBlock.raw`（复用 `preview::html::build` 缓存），`track_align` 跨顶层块传播参与块环境/缓存键；表格列宽/行高按基座规则重排。
- **G5 行内 HTML**：`inline_html` 状态机移入基座，编辑页 `layout_inline` 与基座行内排版共用。
- **G6 Frontmatter**：读态摘要用 `meta::frontmatter_summary`，编辑态源码框；预览折叠展开按钮交互留 W1 收尾迁入。
- **G7 任务定位**：基座产出 `Item::Task { block, checked, rect }` 与 `query::task_at`，读取侧走模型/事务；原文偏移换算由覆盖层在 W2 接。
- **G8 Callout 嵌套源范围**：模型 `RichDoc` 已以子块树+`DocPos` 表达，基座递归排版不依赖原文绝对偏移。
- **G9 表格单元格 `<br>`**：**所有者确认采用硬换行**（与编辑页/导出语义一致）；预览 `html::inline_runs` 的 `Block::Break` 同步改为换行，Phase-11 已知边界测试更新为 `x\nz` 两行口径。

## 5. 未完成 / 移交（W1 收尾 → W2）

1. 影子对比补逐行行盒/绘制项差异与多宽度/亮暗截图对比（当前仅顶层块高度/top 全绿）。
2. 基座补行内公式真实 TeX 混排、位图层绘制适配器（`Item::Image` 的位图绘制，cpui Painter 无位图入口）、HTML 表格单元格图片/多图流式排布、callout 图标/描边、frontmatter 折叠按钮、代码 pill 悬停/复制/折行切换、表格复制/横滚/虚拟化、Mermaid 错误态细节。
3. 上述绘制/交互环节迁入且 Harness 行为回归全绿后，W2 再切阅读页（保留内部回退开关），随后 W3/W4/W5。

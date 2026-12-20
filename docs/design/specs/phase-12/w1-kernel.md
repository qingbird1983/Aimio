# Phase-12 W1：统一内核、影子对比与性能回测

- 状态：进展记录（2026-12-20，内核主体、影子高度对比、绘制/交互环节迁入完成；逐行行盒/绘制项截图对比已在 W2 双路径对比收口，见 [W2 记录](w2-reading.md)）
- 日期：2026-12-20
- 关联：[Phase-12 设计稿](00-unified-markdown-base.md) · [W0 审计](w0-audit.md) ·
  [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) · [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md) ·
  [roadmap](../../roadmap/00-roadmap.md)
- 何时读：W2 阅读切换前（确认 W1 交付口径与已知边界）

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| 影子对比（顶层块高度/top，含块前间距） | **passed**：CORE/COMPLEX/EXTRA/IMAGE 四组语料 × 列宽 672/820 × 亮暗 = 16 组，0 差异（容差 0.01px） | `md_base::shadow_tests::shadow_preview_vs_base_corpus`（已转正式测试，纳入 `cargo test`） |
| 块级缓存与局部重排 | **passed（单测）**：稳态重复排版全命中；仅改 1 块时只重排该块，其余命中、下方块按高度差整体平移；宽度变化全篇重排 | `md_base::tests::layout_cache_reuses_unchanged_blocks_and_only_relays_out_changed_block` |
| 窗口化与离屏降级 | **passed（单测）**：视口（含 800px 余量）外未命中块以估算高度占位且不带绘制项；进入视口后实排并缓存 | `md_base::tests::windowed_layout_defers_offscreen_blocks_until_they_enter_viewport` |
| 200KB / 1MB 性能回测 | **passed（测试构建采样）**：见 §3，不劣于 Phase-11 基线 | `md_base::tests::probe_cache_performance_200kb_and_1mb --nocapture` |
| G1~G9 口径 | **passed（部分）**：G1/G2/G4 提升到 `aimio-richtext::meta`；G3/G5/G6/G8 基座接入；G9 所有者确认=硬换行并同步预览 | §4 |
| 绘制/交互环节迁入 | **passed（单测 + 影子 0 差异）**：行内公式真实 TeX 混排、位图 `Item::Image`、HTML 表格单元格图片/多图流式、callout 图标/描边、frontmatter 折叠/展开、代码折行/复制/悬停、表格列竖线/表头圆角/外框/复制/横滚 | §5 |
| 逐行行盒/绘制项对比 | **blocked（W2 双路径截图对比）**：块高度/行盒构造复用同一 `wrap_styled`；逐行像素/绘制项对比在 W2 切换时用双路径截图完成并逐项修正（见 §5） | §5 |
| 预览路径切换（W2） | **passed**（W2 完成，详见 [W2 记录](w2-reading.md)）：阅读页已切统一基座并保留内部回退开关 | W2 记录 |

## 2. 内核落地内容

- **输入唯一**：`RichDoc` → `md_base::LayoutCache::layout/layout_windowed`；基座不读 `aimio-md` AST。
- **块级缓存**：缓存键 = 顶层块语义哈希 + 块环境（引用/列表深度、任务完成、首块、编辑态、HTML 对齐传播）+ 列宽 + 亮暗/字号/行高/`still`/`strike`/显示参数；未变块复用 `Rc<LaidBlock>`。
- **块内坐标**：`LaidBlock` 的绘制项/行盒改为块内坐标（与设计稿 §3.2 一致），`tops` 保存内容坐标；绘制/查询叠加 `top`。
- **块环节**：段落/标题/列表任务/普通引用/Callout 卡片/GFM 表格/代码（语法着色 + 行号 + 语言胶囊 + 卡头分隔线）/块公式（`preview::math` 布局+绘制）/Mermaid（布局+绘制+失败回退）/块图片与段落内联图片（同步解码、尺寸缓存、圆角/题注/内联分段）/HTML 块与表格（raw → 片段解析/表格/图片）/frontmatter 读态摘要/脚注定义（编号+回链热点）/分隔线/源码回退。
- **行内**：富文本样式、`<kbd>/<sub>/<sup>` 标签状态机、链接/引用式链接解析与 `Item::Link` 热点、脚注上标编号与链接、图片引用图解析、高亮/删除线/行内代码；行内公式真实 TeX 混排（`math_inline.rs` + `math_inline_source.rs`：token 折行/公式盒/基线/表格单元格撑高，对齐预览 `preview::math::inline`）。
- **绘制/交互环节**：代码卡（语法着色/行号/语言胶囊/卡头按钮折行·复制/横滚 `ScrollRegion`/卡头圆角/内缘高光/外联描边/悬停描边）、表格（列竖线/表头圆角/外框/复制按钮 `ActionKind::TableCopy`/宽表横滚）、callout（图标居中于 24z 列/描边叠底色之上）、frontmatter（折叠按钮 + 展开键值表卡片 + `still` 摘要行）、HTML 表格单元格图片与连续同对齐多图流式排布；`Item::{FillCorners, Icon, Border, Action}` 与 `UiState`/`BlockUiState` 进入块级缓存键。
- **查询/绘制**：`hit_test`、`caret_rect`、`selection_rects`、`link_at`、`task_at`、`paint_doc`（文本/底色/图标/描边/公式/Mermaid；位图 `Item::Image` 与任务勾选命中项由覆盖层按 `Item` 矩形绘制）。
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

1. **逐行行盒/绘制项对比（移交 W2 双路径）**：块高度/top 影子对比已全绿，行内折行与预览共用同一 `wrap_styled`；
   逐行行盒与绘制项（像素级）在 W2 切换阅读页时用内部回退开关做同文档双路径截图对比，逐项修正差异
   （已知需对照项：代码卡/图片阴影 cpui `Painter` 无接口、按钮独立悬停色、选择高亮、图片位图层由覆盖层绘制）。
2. **W2 阅读切换**：`workspace/panes.rs` 阅读正文走 `md_base::LayoutCache` + `paint_doc` + 图片层/透明交互覆盖层
   （链接/脚注/任务/lightbox/选择复制/代码·表格 Action/frontmatter/横滚/大纲跳转）；内部开关可回退旧预览。
3. W2 稳定后再 W3（翻译/缩略图）、W4（编辑收编 + 显示开关）、W5（清理/结构守卫/报告）。

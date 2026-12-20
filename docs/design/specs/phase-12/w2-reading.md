# Phase-12 W2：阅读页切换基座与双路径视觉收口

- 状态：进展记录（2026-12-20，阅读页已切统一基座，双路径截图门禁与行为回归通过）
- 日期：2026-12-20
- 关联：[Phase-12 设计稿](00-unified-markdown-base.md) · [W1 记录](w1-kernel.md) ·
  [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) · [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md) ·
  [roadmap](../../roadmap/00-roadmap.md)
- 何时读：W3 翻译/缩略图切换前（确认阅读路径接入方式、覆盖层职责与已知边界）

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| 阅读页切换基座 | **passed**：`panes::reading_body` 走 `workspace::reading_base::render_document`（`RichDoc → LayoutCache::layout_windowed_with_ui → paint_doc` + 覆盖层）；`App.base_reading.enabled` 内部回退开关可切旧预览 | `workspace::reading_base::tests` |
| 双路径截图门禁 | **passed（含已知边界）**：四套语料（core/complex/extra/image）× 亮暗，与旧预览逐像素可见差异（通道差 >8）：core/image 0、complex-light 0、complex-dark 2px、extra-light 8px（均为圆角边框抗锯齿）；门禁阈值 ≤10px/图 | `workspace::reading_base::tests::base_matches_legacy_reading_screenshots` |
| 视觉差异修正 | **passed**：列表 marker（实心圆/空心圆 `Item::Ring`/方块、序号右对齐 + tabular_nums、任务框）、内描边口径、语言胶囊宽度取整、callout 正文色（不继承引用色）、frontmatter small ghost 按钮（39px 宽/13px 图标/13px 文本 + 主题前景色）、脚注编号基线、行内公式基准字号 `math.inline_size` 与字形顶偏移、`<kbd>` 键帽描边、图片容器阴影 + 四角圆角、SVG 图片无障碍 | 同上门禁 + 各集成测试 |
| 覆盖层行为 | **passed**：只读选择（拖选/双击选词/三击与 Ctrl+A 选叶/Ctrl+C 复制）、代码折行/复制/悬停胶囊、表格复制/悬停/横向滚动、frontmatter 展开、脚注跳转、任务勾选（锁定页忽略）、图片 lightbox（含本地 source）、公式/Mermaid/图片无障碍 | `base_selection_copy_and_double_click_work` / `base_code_and_table_actions_work` / `base_frontmatter_toggle_expands_entries` / `base_footnote_jump_task_lock_and_image_lightbox` / `base_renders_formula_and_mermaid_roles` |
| 既有集成回归 | **passed**：`code_block`、`diagrams_images`、`list_markers`、`math_block`、`w4_content`、`w5_table_lightbox` 在新路径下全过；旧预览专属测试在切换后 `harness.frame()` 重建无障碍树后仍走旧路径通过 | `cargo test --workspace --no-fail-fast` |
| 远程图片 | **passed（单测 + 旧集成占位）**：基座记录需求（`remote_wanted`）→ 覆盖层 `remote::poll` 触发/轮询 → `LayoutCache::set_remote_image` 注入并下帧按真实尺寸重排；失败/加载中走占位（含 `alt(url)` 与失败原因） | `md_base::tests::remote_image_cache_injection_replaces_placeholder`、`diagrams_images` |
| 横向滚动与裁剪 | **passed**：覆盖层在 `ScrollRegion` 上放 cpui 横向滚动代理（手势/滚动条），偏移进入 `BlockUiState.scroll_x`（进缓存键）→ `scroll_clip` 只平移/裁剪完全落在区域内的绘制项与无障碍叶、区域外卡片底/边框保持不动 | `md_base::tests::scroll_offset_shifts_and_clips_scrolled_items`、`w5_table_lightbox`、`base_footnote_...` 内含横滚用例 |
| 全门禁 | **passed**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --no-fail-fast`（lib 446 passed + 集成全过）、`check-size`、`check-secrets` | 本轮收尾运行 |

## 2. 本轮落地内容

- **模型接线**：`translate::Parsed.rich: Option<RichDoc>`，`parse_units` 用 `aimio_richtext::import_document(&doc, source)` 复用已解析 AST；解析落地写 `App.source_rich` 并 `base_reading.reset_doc()`。
- **基座契约扩展**：`Item::{Border.inside, NativeIcon, Ring, Checkbox, Label, A11yImage, Math.rect/label, Mermaid.label, Image.source, Link.label, Task.start/label}`、`Span.math_label`、`LaidBlock.leaves`、`LaidDoc.sources/estimated`、`LayoutCache::{remote, remote_wanted}`、`BlockUiState.scroll_x`、`md_base::query::{text_selection_rects, selection_text}`、`md_base/scroll_clip.rs`。
- **阅读覆盖层**（`workspace/reading_base/{mod.rs, overlay.rs, tests.rs}`）：主画布 `paint_doc`；覆盖层负责图片层（位图/GIF/SVG + 阴影 + lightbox source）、透明无障碍 Label/Role::Image/链接/任务/公式/Mermaid/代码胶囊/行号、Action 按钮命中与状态（折行/复制/表格复制/frontmatter）、横向滚动代理、选区和复制、大纲 tops/跳转/脚注跳转。
- **段落内 HTML 图片混排**：`md_base/html.rs` 新增 `has_inline_html_image` / `layout_mixed_paragraph`，Markdown 富文本片段与内联 `<img>`/`<picture>` 及链接包裹图片按顺序堆叠、连续图片流式排布（复用 `layout_image_flow`）。
- **段落内图片流式排布（2026-12-21 回归修复）**：`md_base/images.rs::layout_paragraph_with_images` 原先将每个 `InlineObject::Image/ImageRef` 逐张竖排；现与 HTML 图片路径共享 `layout_image_flow`，连续图片横向可换行流式排布、行内垂直居中、整行居中；非空文本段才打断图片组。`layout_mixed_paragraph` 同步修正：仅空白、硬换行与纯 HTML 标签占位（`RawHtml` 非图标签的 `OBJECT_CHAR`）不算可见文本，`<a><img></a>` 与裸 `<img>` 混排的徽标行不再被拆成单图竖排、也不再把原始标签当文本绘制（`images.rs::has_visible_text`）；独占 `<br>` 段落高度按旧预览 HTML `Break` 块 4z。门禁：`md_base::tests::{consecutive_inline_images_flow_and_wrap, raw_html_anchor_images_flow_without_text_splits, standalone_br_paragraph_keeps_html_break_height}`、`workspace::reading_base::tests::base_badge_rows_flow_like_legacy`（Markdown/原始 HTML 徽标与 `<br>`，亮暗与旧预览零可见差异）。
- **占位与失败文案**：`md_base/images.rs` 占位用基座行内排版输出 `alt(url)` + 失败原因（坏 SVG 等），自动获得 Role::Label。

## 3. 已知边界 / 移交

1. **悬停微交互未接**：链接 hover 下划线（旧预览 `inline_text` 的 link_hot）与胶囊按钮自身 hover 底色未在基座/覆盖层复刻；**W3 已补齐**（见 [W3 记录](w3-translate-thumb.md)）。
2. **圆角边框抗锯齿**：表格外框（深色 2px）与 callout 圆角（亮色 8px）与旧预览有 ≤9 通道差的抗锯齿像素，门禁以 ≤10px/图登记；不改 cpui。
3. **代码卡阴影**：cpui `Painter` 无阴影接口，代码卡阴影在双路径可见阈值内记为已知边界（图片阴影已在覆盖层容器补齐）。
4. **W3 移交**：翻译视图（`translate/translate_view.rs`）与缩略图卡片（`gallery/thumb`）切换基座；阅读覆盖层的 `paint_doc` / `Item` / `query` / `scroll_clip` 接口可直接复用；旧 `preview/` 路径继续只接受致命修复。

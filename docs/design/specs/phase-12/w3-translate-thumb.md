# Phase-12 W3：翻译视图与缩略图卡片切换基座

- 状态：进展记录（2026-12-21，翻译视图/缩略图卡片已切统一基座，双路径截图与行为回归通过；待 W4 编辑收编与所有者走查）
- 日期：2026-12-21
- 关联：[Phase-12 设计稿](00-unified-markdown-base.md) · [W2 记录](w2-reading.md) ·
  [W1 记录](w1-kernel.md) · [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) ·
  [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md) · [roadmap](../../roadmap/00-roadmap.md)
- 何时读：W4 编辑收编前；确认翻译/缩略图接入方式、已知边界与 W5 清理清单

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| W2 遗留微交互 | **passed**：链接悬停/聚焦下划线（`Item::Link` 携带 `underline_y/thickness/color`，口径同旧 `inline_text::build_links`）与代码/表格胶囊按钮自身悬停底色（`BlockUiState.hover_action`，逐按钮进入块级缓存键）已补齐 | `workspace::reading_base::tests::base_link_hover_draws_underline_and_pill_uses_hover_color` |
| 翻译视图切换基座 | **passed**：`translate/translate_base.rs` 逐行组织 `RichDoc → LaidDoc`（`ReadingBase::layout_row` 全量排版、行高来自基座，不再用 `RowWindow` 估算高度），可见行窗口化后用 `reading_base::render_document` + 阅读覆盖层绘制；`App.base_reading.enabled` 保留内部回退旧 `render_markdown`/`RowWindow` 路径 | `cargo test --workspace --locked`；`translate::translate_base::tests` |
| 翻译双路径截图门禁 | **passed（含已知边界）**：仅译文/对照 × 亮暗四组合，可见差异（通道差 >8）only-light 325 / only-dark 328（代码卡阴影边缘）、both-light 1348 / both-dark 1354（表格水平细线在分数行高下 1px 抗锯齿强度差，通道差 ≤15）；其余像素零差异 | `translate::translate_base::tests::base_translation_matches_legacy_screenshots` |
| 翻译交互/回填回归 | **passed**：对照行「翻译此段」链接经基座覆盖层触发单段翻译并回填、原文与源文件不变；既有回填/滚动续译/译文表格列宽测试通过 | `translate::translate_base::tests::base_translation_this_paragraph_link_starts_translation`；`layout.rs` 4 项翻译测试 |
| 缩略图卡片切换基座 | **passed**：`gallery/thumb/base_render.rs` 用每文档 `LayoutCache` + `still`/缩放参数排版与 `paint_doc` 绘制；跳过文首 H1、首屏裁切、行数预算（代码 24 行/表格 12 行，经 `DisplayOptions.max_code_lines/max_table_rows`）、静态图片层、透明无障碍叶；`ThumbParams.base_enabled` 保留回退旧渲染 | `gallery::thumb::state::tests` 15 项 + 新增截图门禁 |
| 缩略图双路径截图门禁 | **passed（含已知边界）**：亮暗对比可见差异（>8）light 1494 / dark 1787，集中在代码卡阴影边缘（缩略比例下阴影集中超阈值）；正文/列表/表格/图片/公式/frontmatter 等其余区域零差异 | `gallery::thumb::state::tests::base_thumbnail_matches_legacy_screenshot` |
| 基座修正（W3 发现） | **passed**：缩略 `still` 下 frontmatter 摘要行高改为 cpui 默认口径 `ceil(ascent+descent)`（原 `caption_size*1.6` 使后续块整体下移 1.08px，截图门禁暴露）；`render_document` 新增显式 `top` 参数（译文行视图逐行嵌套时绝对覆盖层不再硬编码页顶留白） | 同上门禁 |
| 性能回测（测试构建采样） | **passed（不劣于预算）**：`md_base` 200KB 稳态 0.96ms / 窗口滚动 0.94ms；1MB 稳态 6.29ms / 窗口滚动 5.62ms（Phase-11 基线 1.56 / 3.90 / 21.23ms；W1 记录同量级，测试构建采样非硬断言） | `md_base::tests::probe_cache_performance_200kb_and_1mb --nocapture` |
| 全门禁 | **passed**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`scripts/check-size`、`scripts/check-secrets` | 本轮收尾运行 |

## 2. 本轮落地内容

- **微交互补齐**：`Item::Link` 增加 `underline_y/thickness/color`（`inline_query.rs` 与脚注回链共用口径）；`overlay.rs` 链接画布悬停/聚焦时绘制下划线；`BlockUiState.hover_action` + `ReadingBase.action_hover` 记录逐按钮悬停，`md_base/code.rs`/`blocks_table.rs` 对折行/复制/表格复制胶囊使用 `code_pill_hover`。
- **翻译视图**：新增 `translate/translate_base.rs`（挂 `App.translate_base`）：`TranslateViewState` 按行缓存 `RichDoc`/`FootnoteIndex`/行高/`ReadingBase`，全局条件（列宽、亮暗、字号/行高、缩放、图片基准目录）变化整批重排，单行 markdown 变化只重排该行；`render_document` 增加 `top` 参数，译文行以行间距为 `top`、局部 viewport 覆盖整行，滚动跳转/大纲跳转/滚动跟随/可见块续译沿用旧逻辑；`LinkClick::Translate` 从 `render_document` 的 `link_action` 透传给调用方（阅读页忽略，译文页触发 `start_translation`）。
- **缩略图**：`ThumbDoc` 增存 `RichDoc` 与每文档独立 `LayoutCache`（`base_path` 固定，跨卡片互不清空）；`build_thumb_rich` 导入后跳过文首 H1；`base_render.rs` 用 `layout_windowed_with_ui` + `paint_doc` 绘制首屏；图片层抽到 `preview/md_image/item_static.rs`（位图/GIF 首帧/SVG 静态绘制，无 lightbox）；`DisplayOptions` 增加 `max_code_lines`/`max_table_rows`（缩略首屏预算，正文 `None`）；`md_base::row_spacing` 提供统一模型行间距首/尾口径。
- **测试**：新增 `base_link_hover_draws_underline_and_pill_uses_hover_color`、`base_translation_matches_legacy_screenshots`、`base_translation_this_paragraph_link_starts_translation`、`base_thumbnail_matches_legacy_screenshot`（含缩略图语料图片/表格/代码/列表/公式/frontmatter/HTML 等块）。

## 3. 已知边界 / 移交

1. **内部回退开关保留至 W5**：`base_reading.enabled` 同时控制阅读/翻译/缩略图新基座路径（false 回退旧预览/旧 `render_markdown` + `RowWindow`/旧缩略渲染），W5 随旧预览路径一并删除。
2. **视觉已知边界**：代码卡阴影缺失（cpui `Painter` 无阴影接口；缩略比例下阴影集中超过 >8 阈值约 1.5~1.8k 像素/图）；对照模式表格水平细线在分数行高下与旧路径有 ≤15 通道强度差；W2 登记的圆角边框抗锯齿边界不变。
3. **W3 未做所有者实机走查**：A6/A7 需所有者在亮暗主题下核对翻译对照/仅译文与宫格缩略图；W3 仅完成 AI 自测门禁。
4. **W4 移交**：编辑页整体切基座（整页全块编辑态、块高变化下方下移/滚动锚定、显示标记开关、复杂块显示态），删除 `richtext/` 自算排版/绘制/几何与 `tests_align`；翻译视图的逐行 `ReadingBase` 与阅读页 `ReadingBase` 可按需在 W5 进一步共用缓存/简化。

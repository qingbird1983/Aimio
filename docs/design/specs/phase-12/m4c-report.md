# Phase-12 M4c 阶段报告：显示 Markdown 标记与旧预览路径清理

- 状态：已完成（2026-12-21，AI 自测全门禁通过；待所有者实机验收）
> **M4d 修订（2026-12-21，[ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md)）**：编辑专用 `edit/` 排版层与 `edit/markup` 显示标记已随 M4d 删除（显示标记开关暂不生效，`Config.show_markup` 字段保留）；本报告保留为 M4c 历史记录，编辑页现况见 [m4d-report.md](m4d-report.md)。
- 日期：2026-12-21
- 关联：[后端分层设计](01-md-backend-layering.md) · [语法覆盖矩阵](02-syntax-coverage-matrix.md) ·
  [app 后端清单](03-app-backend-extraction-inventory.md) · [设计稿](00-unified-markdown-base.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md)
- 何时读：验收 M4c（显示标记开关 / 旧预览清理 W5）、复核旧预览删除清单与结构守卫、继续下沉 P1~P4 后端域前。

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| M4c-1 显示 Markdown 标记开关 | **passed**：配置 `show_markup`（默认关）+ 设置 › 外观 › 文档开关 + 中英文案；核心 `edit::markup` 规范标记以次要色并入展示文本，模型文本/模型偏移不变，光标/命中/行首尾/选区/查找高亮按模型↔展示映射；关闭恢复隐藏无残留；阅读/翻译/缩略图固定 `Hidden` | 核心 `m4c_show_markup` 3 条；app `richtext::tests_m4c` 2 条 + `settings::reading::tests::show_markup_switch_updates_config_and_persists`；config `show_markup_defaults_off_and_round_trips` |
| M4c-2 旧预览回退路径删除（W5） | **passed**：删除 `ReadingBase.enabled`/`AIMIO_MD_LEGACY_PREVIEW` 与旧渲染/窗口化外壳；阅读、译文、缩略图入口无条件走统一基座 `ReadingBase`/`TranslateViewState`/`ThumbStore + base_render`；旧对齐测试与旧高度表状态退役 | 见 §2；app lib 395 passed；`structure_guard` 5 passed；核心 `dependency_guard` 7 passed |
| 全仓仅一套块排版/绘制 | **passed**：唯一编辑排版在 `aimio-markdown::edit`（M4b）、唯一阅读/译文/缩略排版在 `aimio-markdown::typeset/scene/query` + `md_base` 端口/绘制适配；app 不再存在第二套块排版、窗口化高度表或回退开关 | app `tests/structure_guard.rs` 5 条 + 核心 `tests/dependency_guard.rs` 7 条；旧 `preview/{md_view,md_window,md_extra,md_inline,md_list,table,callout,code,html,inline_text}` 等文件不存在 |
| 结构守卫固化 | **passed**：app 守卫禁止旧预览符号/回退开关/第二套排版回潮（新增 `legacy_preview_fallback_and_second_layout_stay_deleted`，并校验 reading/translation/thumb 入口唯一路径）；核心守卫新增 `edit_respects_core_layers_and_lower_layers_never_depend_on_edit`（`edit` 禁读 `crate::parse`、所有下层禁引 `crate::edit`） | 同上门禁 |
| 回归与门禁 | **passed**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、`scripts/check-size`、`scripts/check-secrets` 全绿；app 全部集成测试（含阅读/翻译/编辑交互/宫格/无障碍）通过 | 本轮收尾运行；全量测试目标计数见 §2.3 |
| 性能基线 | **passed（沿用既有采样）**：`md_base::tests::probe_cache_performance_200kb_and_1mb` 通过（测试构建采样，非硬断言）；本轮未改核心排版路径 | 全量测试输出 |
| 所有者实机验收（A1~A12） | **pending**：M4b/M4c-1 编辑页显示标记效果与 M4c-2 阅读/翻译/缩略图外观需所有者走查；安装版按授权在验收合格后构建 | 待所有者 |
| 安装版构建 | **not run**：未收到验收合格通知，按红线不提前构建/不升版本号（0.1.0） | — |

## 2. 本轮落地内容（M4c-2 / W5 清理）

### 2.1 回退开关与旧渲染路径删除

- **阅读**：删除 `ReadingBase.enabled`（原由 `AIMIO_MD_LEGACY_PREVIEW` 决定）与旧 `preview::md_view::render_document` 分支；`workspace/panes.rs::reading_body` 无条件绑定 `app.source_rich` → `workspace::reading_base::render_document`，删除 `block_window`/`code_session`/`math_cache`/`mermaid_cache`/`image_cache` 的旧着色通道。
- **译文**：`translate/translate_view.rs::render` 只保留 `StreamingBlock`、`estimate_row` 并转交 `translate_base::render`；删除旧逐行 `md_view::render_markdown`、`RowWindow`、`row_docs`、`CodeCtx`、`md_extra::row_spacing` 分支；`translate_base.rs` 改取 `App.gifs` 并以基座 `render_document` 绘制。
- **缩略图**：`gallery/thumb/state.rs` 删除 `ThumbParams.base_enabled` 选择与旧 `render.rs` 调用，无条件 `base_render::render_base`；`ThumbStore` 删除旧 `session`/`math`/`mermaid`/`remote`/`lightbox`/`images` 与 `begin_frame`；`ThumbDoc` 只保留 `doc`/`rich`/`cache`，`insert_prefetched` 不再建旧脚注索引/旧渲染基准路径。
- **状态清理**：`App` 删除 `block_window`、`translation_window`、`row_docs`、`code_session`、`math_cache`、`mermaid_cache`、`heights_for`，新增 `gifs: GifPlayer` 承接基座绘制所需 GIF 播放状态；`translate/mod.rs` 与 `workspace/document.rs` 同步移除高度表/行解析缓存引用。

### 2.2 删除与保留清单

**删除的旧渲染外壳/模块**

| 路径 | 原职责 |
|---|---|
| `preview/md_view.rs`（+ `md_view_tests.rs`）、`md_window.rs`、`md_extra.rs`、`link_action.rs` | 旧块分发/文档渲染/窗口化/块辅助/旧链接语义 |
| `preview/md_inline.rs`、`md_list.rs`、`preview/inline_text/` | 旧行内 runs/列表任务框/旧行内富文本引擎 |
| `preview/table.rs`（+ `table_tests.rs`）、`callout.rs`、`code.rs`、`preview/html/` | 旧表格/旧 callout/旧代码卡会话/旧 HTML 渲染 |
| `preview/math/{inline,inline_layout,inline_select,inline_source,inline_tests}.rs` | 旧行内公式混排与段落缓存 |
| `gallery/thumb/render.rs`、`md_base/shadow_tests.rs`、`richtext/tests_baseline.rs` | 旧缩略渲染/旧影子对比/W0 旧基线采集 |

**保留的共享支撑（`preview/` 精简为基座适配层）**

- `body_width.rs`、`document_theme.rs` + `typography.rs` + `diagram_theme.rs`（阅读主题/排版规格门面/配色映射）、`fonts.rs`（随包字体）。
- `md_image/`（解码/缓存/SVG/GIF/远程会话与 `ImageContent` 类型，绘制经核心 `Scene`/`PaintBackend`）、`math/`（TeX 引擎/布局/`MathCache`/`draw_box`）、`mermaid/`（图表引擎/布局/`MermaidCache`/`draw_layout_at`）。
- `footnote.rs`（`FootnoteIndex` + 前缀常量；旧定义渲染函数删除）、`highlight/`（高亮门面，编辑器源码高亮消费）、`lightbox.rs`（图片查看器覆盖层）。
- 链接语义迁至 `workspace/reading_base/action.rs`：`LinkClick`/`OutlineMap`/`click_link`/`open_in_browser`（含外链协议白名单与开启测试）。
- 死代码顺带收口：`ui/buttons.rs` 删 `PillStyle`/`pill_button` 及测试片段（旧代码卡唯一调用方）；`ReadingStyle` 删 `block_align`/`list_depth`；`footnote` 删 `render_definition`；`md_image/remote.rs` 删旧 `render`（基线覆盖改调 `poll`），`md_image/mod.rs` 删旧 `render_image*`/`ImageOptions`/`render_placeholder`；`mermaid/mod.rs` 删旧 `render_block`/`layout_preview`；`math/mod.rs` 删旧段落缓存/`render_block`/`has_inline_math`；`ui`/`preview` 模块注释同步当前职责。

### 2.3 测试与守卫

- **新增/扩展守卫**
  - app `tests/structure_guard.rs`：更新旧 `preview/html` 门面断言，新增 `legacy_preview_fallback_and_second_layout_stay_deleted`（旧模块文件不得存在；全 app 源码禁现 `base_reading.enabled`/`AIMIO_MD_LEGACY_PREVIEW`/`md_view::`/`md_window::`/`md_extra::`/`preview::code::`/`BlockWindow`/`RowWindow`/`CodeCtx`/`CodeSession`/`render_block_inner`/`render_markdown(`；阅读/译文/缩略入口唯一走基座）；结构守卫现 5 条。
  - 核心 `tests/dependency_guard.rs`：新增 `edit_respects_core_layers_and_lower_layers_never_depend_on_edit`（`edit` 禁读 `crate::parse`；`parse/document/semantic/render/typeset/scene/query/ports` 禁引 `crate::edit`）；依赖守卫现 7 条。
- **退役的旧对照测试**：`workspace::reading_base::tests::base_matches_legacy_reading_screenshots`、`base_badge_rows_flow_like_legacy`、`translate::translate_base::tests::base_translation_matches_legacy_screenshots`、`gallery::thumb::state::tests::base_thumbnail_matches_legacy_screenshot`、`md_base::shadow_tests::shadow_preview_vs_base_corpus`、`richtext::tests_baseline`（随旧路径删除；不再保留双路径对照）。保留阅读/译文/缩略行为回归（公式与图表角色、选择复制/双击、代码/表格动作、frontmatter、链接 hover、脚注跳转、任务锁定、图片 lightbox、翻译此段、缩略淡入/预算/点击/静态等）。
- **重写回归**：`preview/md_image/remote_tests.rs` 改用新 `poll` 接口（静态缓存只读不下载、超预算双图常驻、放大宽度重解码升级、总预算淘汰、在飞上限）；`preview/md_image/gif.rs` 去掉回退开关切换；`preview/footnote.rs` 保留索引测试。
- **全量测试目标计数**（`cargo test --workspace --locked --offline`）：`aimio-app` lib 395 passed；`structure_guard` 5 passed；app 集成测试全过（`code_block` 4 / `diagrams_images` 8 / `display_filter` 2 / `editor_menu` 3 / `editor_proto` 6 / `gallery_card_click` 1 / `i18n` 1 / `input_and_dialogs` 3 / `layout` 48 / `list_markers` 2 / `math_block` 3 / `menu_icons` 1 / `readme_badges` 1 / `sidebar_standard` 2 / `sidebar_tree` 1 / `smoke_pages` 1 / `source_editor` 10 / `title_bar_actions` 2 / `w3_interactions` 1 / `w4_callout` 4 / `w4_content` 5 / `w5_table_lightbox` 2 / `window_chrome` 1）；`aimio-markdown` lib 47 passed + `dependency_guard` 7 + `m3_image_pipeline` 6 + `m4_edit_display` 6 + `m4b_edit_layout` 4 + `m4c_show_markup` 3 + `scene_query_flow` 3 + `semantic_normalize` 22 + `typeset_flow` 3 + doctest 1；`aimio-config` 15 lib + 34 + 6 + 3；`aimio-translate` 89 lib + 1 + 14 + 7；`aimio-update` 31；`aimio-md` 20；`aimio-richtext` 15+4+3+5+5+6+20+10+7+7；`xtask` 7；其余 doctest 全过。

## 3. 已知边界 / 移交

1. **M4c-1 显示标记边界**（登记于 `01 §11`）：仅标题 `#` 前缀与行内样式/链接规范标记；列表/任务/引用竖线/callout/代码卡/表格网格/脚注上标/源码框沿用既有图形显示态，不叠源码符号；不还原原文等价写法（`__` vs `**`）；链接 title 不显示；阅读/翻译/缩略图固定隐藏。
2. **所有者实机走查待做**：M4b/M4c-1 编辑页视觉与交互（显示标记开关的亮暗效果）、M4c-2 阅读/翻译/缩略图外观；截图双路径门禁已随旧路径退役，后续视觉回归以基座自身基线 + 所有者走查为准。
3. **安装版**：所有者验收合格后按授权主动构建 `cargo build --release -p aimio --locked` → ISCC → `dist/aimio-md-0.1.0-setup.exe`（不升版本号、不推送）。
4. **后续后端域**：Phase-12 核心 M0~M4 已完成；P1~P4（`aimio-workspace`、`aimio-editor`、扩展 `aimio-translate`/`aimio-config`/`aimio-update`、`aimio-gallery`/`aimio-platform`）按 [03 清单](03-app-backend-extraction-inventory.md) 与 ADR-0016 由所有者排期。
5. **引擎位置**：TeX/Mermaid 引擎与图片解码/SVG/GIF/远程下载仍留 app `preview/` 适配层经端口/场景资产供基座使用（ADR-0015 允许的端口适配边界）；其进一步核心化不在 M4c-2 范围。

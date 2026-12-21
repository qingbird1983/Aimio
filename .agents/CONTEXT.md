# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M4b（编辑页切换核心 `edit` 排版/几何/场景）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付；M0 评审通过；M1~M3、M4a 已落地并提交（`43c8bdf`）。
- **M4b ✅ 已完成（2026-12-21，本次会话，门禁全过；待 commit）**：
  - 核心新增顶层 `crates/aimio-markdown/src/edit/`（17 文件均 ≤600，零 UI/零 cpui/零 app，端口只经 `TextEngine`/`MediaProvider`/`Localizer`）：
    - `display.rs`/`display_walk.rs`/`stamp.rs`：编辑展示投影 `DisplayBlock`/`DisplayKind`/`Marker`/`SourceKind`/`TableCellMeta`/`collect_display`/`callout_meta`/修订戳。
    - `layout.rs`/`cache.rs`/`code.rs`/`items.rs`/`inline.rs`/`inline_query.rs`/`estimate.rs`：整篇编辑排版状态 `EditLayout`（`blocks`/`cache`/`ys`/`content_h`/`tables`/`callouts`/`quote_bars`/`images`）与 `EditLayout::ensure`（叶缓存、列宽/展开态/图片态/复制态失效、大文档 `HEAVY_DOC_BYTES` 估算与滚入重排）；叶布局 `BlockLayout { lines, items, pre_items, card, card_h, ... }` 与绘制项（代码卡 pill/复制按钮常显/copied 反馈/行号、列表/任务/脚注/引用/callout/分隔线、公式/Mermaid 预览、图片占位/Ready/题注）。
    - `table.rs`/`boxes.rs`/`geometry.rs`：表格（列宽/行等高/对齐/共享行顶/宽表横滚 offset clamp）、`TableBox`/`CalloutBox`/`QuoteBar`、编辑几何查询（`find_display_block`/`doc_pos`/`caret_geom_in_block`/`caret_geom_state`/`task_item_at`/`hit_pos`/`block_selection`/`current_table_cell`）。
    - `image.rs`/`scene.rs`/`scene_items.rs`：`ImageVisual`/`ImageGeometry`/`resolve_visual`；`edit::scene::build(&EditLayout, &EditEnv, viewport, selection_color, &overlays) -> Scene`（`BlockOverlays { selection, marks }`/`SearchMark`），按「表格网格/横滚条/callout 卡片/引用竖线 → 每块 `pre_items` → 查找高亮/选区 → `items` → 媒体资产」输出 `DrawOp`+`Scene.assets`；选区/查找高亮在正文文本之下；`Scene` 不输出 hits/a11y（编辑覆盖层自管命中/无障碍）。
  - app `richtext/` 切换：删除 14 个自算模块（`boxes`/`display`/`display_meta`/`display_stamp`/`layout`/`layout_inline`/`layout_code`/`layout_estimate`/`table_layout`/原 `geometry`/`image`/`paint*`，约 3,974 行）；`RichEditorState.layout: EditLayout` 经 `Deref/DerefMut` 兼容旧字段访问；`render()` = `edit::collect_display` → `EditMedia`（公式/Mermaid 复用 `PreviewCaches`）→ `EditLayout::ensure` → `media::prepare_images`（保留 `ImageCache` 异步解码/视口 near 并写 `layout.images`）→ `edit::scene::build` → `md_base::paint_ops` → `media::overlay`（`DrawOp::Image` 经 `Scene::asset` 还原 `ImageContent`，位图 `custom_area`+`image_paints`，SVG canvas）→ `overlay::paint_caret`。
  - 薄适配：`richtext/geometry.rs` 仅做 cpui `Font` 测量闭包↔核心 `FontSpec` 闭包并转调 `edit::geometry`；`richtext/preview.rs` 只留 `PreviewCaches`；`md_base/cache.rs` 暴露 `localizer()`/`cpui_font`；`table_scroll.rs` 消费核心 `TableBox`；删除死 `preview/html/preview_text.rs` 与 `preview/inline_text` 的 `wrap_styled` 外露。
  - 结构守卫：app `tests/structure_guard.rs` 增 `richtext_consumes_core_edit_layout_and_scene`（共 4 条）：旧自算模块/符号不得回潮；`richtext/mod.rs` 经 `EditLayout`/`edit::collect_display`/`edit::scene::build`，`media.rs` 经 `MediaProvider`/`DrawOp`，`geometry.rs` 经核心 `edit::geometry`；核心 `edit` 持 boxes/layout/geometry/scene。
  - 测试：核心新增 `tests/m4b_edit_layout.rs` 4 条（列表/任务/引用/callout/脚注/分隔线；代码卡 pill/复制按钮/行号/copied 失效；表格列宽/等高/对齐/共享行顶/宽表 clamp；源码框/图片占位↔Ready/Mermaid 预览/高亮在文本下/资产可还原）。
  - 证据：`cargo test --workspace --locked --offline` 全绿（app 库 431 含 `richtext::` 61 条 + `structure_guard` 4 条；三组双路径截图门禁、`shadow_preview_vs_base_corpus` 0 mismatch、`probe_cache_performance_200kb_and_1mb` 通过）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 全绿。
  - 文档已同步：`01 §11` M4b 记录、`02 矩阵`、`03 清单`、roadmap、`architecture/02-app-modules.md`、根/app `AGENTS.md`、`crates/aimio-markdown/README.md`、CHANGELOG、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 核心新增 `edit/` 模块，完整承载编辑展示投影、叶布局/绘制项（`pre_items`/`items` 分层）、表格/callout/引用/脚注/列表/代码卡/图片视觉与编辑几何。
2. 核心 `edit::scene::build` 输出编辑 `Scene`+媒体资产表，选区/查找高亮位于文本之下；`EditLayout::ensure` 保持叶缓存/失效/大文档估算。
3. app `richtext/` 删除 14 个自算模块切换核心，`RichEditorState` 内嵌 `EditLayout`，保留输入/IME/菜单/查找/工具栏/横滚/媒体异步解码覆盖层；媒体经 `EditMedia` 与 `Scene.assets` 还原绘制。
4. 新增核心 `m4b_edit_layout` 4 条 + app 结构守卫 1 条；全门禁与全部 Phase-10/11 编辑交互测试、截图门禁通过。
5. 同步 01/02/03、roadmap、架构/AGENTS/README/CHANGELOG/CONTEXT。

## 下一步（按优先级，注明阻塞项）

1. **M4c（下一批）**：新增「显示 Markdown 标记」显示参数（默认隐藏 + 设置›外观开关 + i18n）：L1 由 `RichDoc.source` + 块源范围投影标记片段（次要色），隐藏/显示参与同一排版缓存键；删除旧预览回退路径（`preview::md_view::render_document`、`base_reading.enabled`、未用 `md_base` 残片/旧对齐测试）；结构守卫固化（app 不持几何/状态机、禁止第二套排版）；阶段报告并所有者验收。见 `01 §11` M4 表。
2. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）。
3. 待所有者实机走查：W3 的 A6/A7；编辑页 M4b 视觉验收；backlog：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余。
4. 安装版：待所有者验收后按红线主动构建（`cargo build --release -p aimio --locked` → ISCC → `dist\aimio-md-{版本}-setup.exe`，不升版本号）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout/查询入口；L3 不读 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock.raw`/`.runs`（只经 L1 `FlatInline`/`LayoutGroup`）。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- L2 单一真源在 `aimio-markdown::render`；L3 在 `typeset`；编辑显示态排版/几何/场景在 `aimio-markdown::edit`（顶层模块，不受 `typeset` 源形态守卫约束，直接用 `document`/`DisplayBlock`）；L4 阅读出口/查询在 `scene`/`query`；app `md_base` 仅端口适配/`PaintBackend`/类型重导出/远程需求派生；旧 `preview` 冻结只重导出/致命修复。
- M4b 口径：`edit` 核心 Scene 只输出 `ops`+`assets`（不输出 hits/a11y，编辑页命中/无障碍由 app 覆盖层负责）；`Scene.asset(AssetId)` 还原 `ImageContent`/`MathBox`/`DiagramLayout` 供 app 媒体叠加；图片异步解码与视口 near 策略留 app `media::prepare_images` 写 `EditLayout.images`；编辑态代码卡 pill/复制按钮常显、复制反馈按 `(BlockId, until_ms)`；`EditLayout::ensure` 接 `env, source_bytes, viewport, caret_block: Option<BlockId>, copied_code: Option<(BlockId, u64)>, now_ms, table_hscroll: &mut HashMap<BlockId, f32>`；`HEAVY_DOC_BYTES` 判大文档估算。
- M3 已知边界：Markdown 独立块图有 alt 题注、HTML `<img>` 无题注；TeX/Mermaid 引擎、图片解码/SVG/GIF/远程下载仍在 app 经 `MediaProvider`；`Scene.media_requests` 只含未就绪/失败请求。
- M4c 待做：显示标记开关（`MarkVisibility`）尚未实现；旧预览回退路径尚未删除。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心测试：`cargo test -p aimio-markdown --test m4b_edit_layout --locked --offline`；编辑页回归：`cargo test -p aimio-app --lib richtext:: --locked --offline`（61 条）；守卫：`cargo test -p aimio-app --test structure_guard --locked --offline`（4 条）；核心依赖：`cargo tree -p aimio-markdown --depth 1`。
- 2026-12-21 M4b 注意：核心 `edit/items.rs` 596 行、`display_walk.rs` 444、`inline.rs` 454、`scene_items.rs` 386、`code.rs` 374、`layout.rs` 408、`table.rs` 390——新增代码前注意 600 行上限，优先拆 `items.rs`。`edit` 模块为顶层（`pub mod edit;`），`dependency_guard` 只约束 `typeset/semantic/render/scene/query/ports`；若后续纳入 `edit` 守卫需评估其合法使用 `document` 的边界。
- 2026-12-21 M4b 注意：app `richtext/mod.rs` 保留 `pub(crate) use aimio_markdown::edit::{boxes, display, estimate as layout_estimate, image, inline as layout_inline, layout};` 别名以兼容既有测试/路径（`#[allow(unused_imports)]`），新增交互不要依赖别名重新定义同名模块。
- 2026-12-21 注意：PowerShell 5 不支持 `Set-Content -NoNewline`，批量替换会破坏 UTF-8 中文；文本修改用 edit 工具，不要做宽泛 `-replace`。
- 2026-12-21 注意：`scripts/check-size` 需 Git Bash；核心/app 文件新增前查行数，避免逼近 600。
- 2026-12-21 M4b 注意：`media::visual_bitmap` 仅测试使用（`#[cfg_attr(not(test), allow(dead_code))]`）；`preview::mermaid::layout_preview` 现仅兼容保留（`#[allow(dead_code)]`），后续 M4c 清理可评估删除。
- 收尾后自测合格可主动 commit（不推送）；本次 M4b 变更已全门禁通过，可 commit；安装版构建须所有者验收合格后主动执行。

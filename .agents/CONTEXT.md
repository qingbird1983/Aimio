# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M3（图片/徽标/HTML 混排收口 + L1 源投影 + 媒体请求入 Scene + 守卫）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付；设计定稿（ADR-0015/0016、01/02/03、standards/11）；M0 完成。
- **M1 ✅**（`a51a487`）：`aimio-markdown` 骨架 + `parse`/`document` 迁入 + L1 `semantic/` + `scene/` + `ports` + 等价矩阵 22 条。
- **M2a ✅**（`8e10406`）：L2 单一真源 `render/`（阅读偏好、排版规格、调色板、语法高亮词法/语言表）；app 仅 cpui 映射/门面。
- **M2b ✅**（`d37d23b`）：L3 唯一 `InlineFlow`/`BlockFlow`/块族/缓存/窗口化迁 `typeset/`；`TextEngine`/`MediaProvider`/`Localizer` 端口；`md_base` 薄门面。
- **M2c ✅**（`ad035c7`）：L4 `scene::build`/`query/` 迁核心 + app `PaintBackend`（`CpuiPaint`）/阅读·缩略·译文覆盖层切 `Scene`/`query` + 结构守卫初版。
- **M3 ✅ 已完成（2026-12-21，本次会话，门禁全过，未改用户可见行为；待 commit）**：
  - L1 投影：`semantic/source.rs`（`LayoutGroup`/`LayoutBlock`/`LayoutFamily`/`LayoutCell`/`SourcedInline`/`InlineSource`/`SourcePiece`）；`semantic::html` 公开为唯一 HTML 解析/构树/`HtmlCache`（`Block/Piece/ImageSpec/HtmlTable/blocks_of/html_blocks/track_align`）；`semantic/{block,inline}` 拆分 `html_bridge.rs`/`inline_atoms.rs`/`inline_build.rs` 守 600 行；删除 `typeset/html` 重复解析与旧类型。
  - L3 收口：`typeset/inline_flat.rs`（`FlatInline`/`FlatNode`/`flatten_inlines`）；`typeset/layout_flow.rs`（段落分段 `split_paragraph_segments` + HTML 展开组 `layout_html_group`）；`typeset/images.rs` 唯一图片策略（`layout_image_block`+`layout_image_row`、`resolve_image_node`、`MediaRequest`、统一占位/`image_a11y_name`）；`typeset/table_width.rs` + `blocks_table.rs` 统一 `LayoutTable{from_html}` GFM/HTML 表格；删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html`/`layout_image_flow`/`html_layout.rs`/`html_table.rs`。
  - 媒体请求：`LaidBlock.media_requests` → `Scene.media_requests`（`scene::build` 合并可见块，同源取最大目标宽）；app `md_base/cache.rs::remote_wanted()` 从 `laid.blocks` 派生过滤 Remote，`Host` 删除旁路登记；`md_base::cache` 命中路径不归一，离屏估算缓存保性能。
  - app 旧预览适配：`preview/html/{mod,align,img,table,preview_text}.rs` 消费 `semantic::html`（`Align: Option`/`ImageSizing`/`Piece.link_title`）；`preview/html/align.rs` 包装核心 `track_align`；`md_image`/GIF/SVG/远程逻辑未动。
  - 测试/守卫：核心新增 `tests/m3_image_pipeline.rs` 6 条；app 新增 `tests/readme_badges.rs`（ArcMD/cc-haha README 顶部离线夹具，记录来源、不联网、不写死本机路径）；核心 `dependency_guard` 6 条（新增 `typeset_never_reads_source_forms`/`semantic_does_not_depend_on_l3_or_scene`）；app `structure_guard` 3 条（旧布局/`typeset::html` 不得回潮）。
  - 证据（实测）：`cargo test --workspace --locked --offline` 全绿（核心 lib 47 + `dependency_guard` 6 + `semantic_normalize` 22 + `typeset_flow` 3 + `scene_query_flow` 3 + `m3_image_pipeline` 6 + doctest 1；app lib 431 + `structure_guard` 3 + `readme_badges` 1 + 既有集成全过）；三组双路径截图门禁通过（既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；perf 200KB steady 981.76µs/滚动 965.22µs、1MB steady 7.97ms/滚动 5.35ms；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿（既有 briefs/tmp 提醒）。
  - 文档：01 §11 M3 方案+落地记录、02 矩阵 §4.2/§5/§7、03 清单、roadmap、CHANGELOG、架构总览/`02-app-modules`、根/app `AGENTS.md` 地图、`crates/aimio-markdown/README.md`、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 先写 M3 方案（L1 投影/统一图片流/表格/媒体请求/守卫）再改码。
2. 核心完成 L1 源投影与唯一 HTML 缓存、L3 `FlatInline` 输入/统一图片流/块图/表格、媒体请求与缓存性能修复。
3. app 旧预览改消费 `semantic::html`，`remote_wanted` 从核心结果派生；删除旧图片/HTML layout 入口。
4. 补核心 `m3_image_pipeline` 6 条、app `readme_badges` 离线夹具与依赖/结构守卫。
5. 文档闭环 + 全门禁验证。

## 下一步（按优先级，注明阻塞项）

1. **M4（W4/W5，下一批）**：W4 编辑页收编核心（`richtext` 展示/编辑显示态、源码框/预览/表格/公式/图片叠加）、W5 删旧 `preview`/`md_base` 残片与双轨、结构守卫 CI 化。见 [01 §11](../docs/design/specs/phase-12/01-md-backend-layering.md)。
2. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）。
3. 待所有者实机走查：W3 的 A6/A7；backlog：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余。
4. 安装版：待所有者验收 M3 后按红线主动构建（`cargo build --release -p aimio --locked` → ISCC → `distimio-md-{版本}-setup.exe`，不升版本号）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout/查询入口；L3 不读 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock.raw`/`.runs`（只经 L1 `FlatInline`/`LayoutGroup`）。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- L2 单一真源在 `aimio-markdown::render`；L3 在 `typeset`；L4 出口/查询在 `scene`/`query`；app `md_base` 仅端口适配/`PaintBackend` 绘制适配/类型重导出/远程需求派生；旧 `preview` 冻结只重导出/致命修复（`preview/html` 已改消费 `semantic::html`）。
- 旧 `DocMeta.definitions` 只存 URL 字符串；引用式链接/图片 title 在语义层为 None（HTML `<a title>` 保留在 `Piece.link_title`，L3 行内链接暂无 title 出口）。
- M3 已知边界：Markdown 独立块图有 alt 题注、HTML `<img>` 无题注（旧预览口径保留）；HTML 表格表头不加粗、GFM 表头加粗；未知/坏图占位文案原因由 `MediaProvider::image_error` 决定；TeX/Mermaid 引擎、图片解码/SVG/GIF/远程下载仍在 app 经 `MediaProvider`；`Scene.media_requests` 只含未就绪/失败请求（已加载本地图不重复登记）。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心测试：`cargo test -p aimio-markdown --locked --offline`（`--test m3_image_pipeline` / `typeset_flow` / `scene_query_flow` / `semantic_normalize` / `dependency_guard`）；依赖 `cargo tree -p aimio-markdown --depth 1`。截图门禁：`cargo test -p aimio-app --lib base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot`；性能：`cargo test -p aimio-app --lib probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 M3 注意：`semantic::html` 是唯一 HTML 解析/构树/`HtmlCache`（`typeset/html` 已删）；`typeset` 模块仅消费 `LayoutGroup`/`FlatInline`；`LayoutTable{from_html}` 区分 GFM/HTML 表头字重与列宽；`cache` 命中路径不得调用 `normalize_group`（性能门禁靠此）；离屏估算缓存键包含对齐/内容/宽度/显示参数。
- 2026-12-21 M3 注意：`Item::A11yImage` 仅用于占位/公式回退等；`image_a11y_name` 统一空 alt 名回退源 URL/`"image"`；`layout_image_row(wrap=false)` 表格单元顶部对齐，`wrap=true` 段落/徽标流垂直居中；表格单元图片用临时 `BuiltBlock` 合并 `media_requests` 后再按 `content_top` 平移。
- 2026-12-21 M3 注意：`Scene.media_requests` 合并键 `(source, origin)`，`target_px_width` 取最大；app `remote_wanted()` 仅过滤 `ImageOrigin::Remote`，`Host.load_image` 不再写入需求。
- 2026-12-21 M3 注意：`crates/aimio-app/tests/readme_badges.rs` 使用临时目录内嵌 SVG 离线夹具（ArcMD/cc-haha 结构来源注释在文件头），不引入网络或本机绝对路径；`m3_image_pipeline.rs` 的 MockMedia 按 URL 片段做确定性加载/失败/亮暗 dims。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。

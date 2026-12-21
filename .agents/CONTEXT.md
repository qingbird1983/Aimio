# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M4a（核心编辑显示态：源码框 + 预览 + 折叠 frontmatter + Mermaid 代码卡）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付；M0 评审通过；M1~M3 已落地。
- **M3 ✅**（`1582953`）：L1 源投影 + 唯一 HTML 解析缓存 + L3 唯一图片流/表格 + 媒体请求入 `Scene` + 守卫 8+3 条。
- **M4a ✅ 已完成（2026-12-21，本次会话，门禁全过，未改用户可见行为；待 commit）**：
  - L1：`semantic/source.rs::LayoutBlock` 增 `edit_source: Option<String>`（编辑显示态源码文本，`SemanticDoc` 等价不变）；`semantic/block.rs` 为 `HtmlBlock` 首块/`Image` 填源码；`semantic::html::preview_text` 迁入核心（原 app `preview/html/preview_text.rs` 重导出）；`scene::IconName` 增 `ChevronUp`。
  - L3：新增 `typeset/source_box.rs`：`layout_editing_block` 在 `DisplayOptions.editing=true` 分派到 `layout_math_source`（公式源码框 + 下方公式预览）、`layout_html_source`（HTML 源码框 + 纯文本预览；预览为装饰不进模型文本）、`layout_image_source`（独占图源码框 + 图片预览/占位/alt 题注，只按 card 宽缩小不放、远程不加载）、`layout_frontmatter_source`/`layout_frontmatter_summary_edit`（展开源码框 + ChevronUp / 折叠摘要行）、`layout_mermaid_code`（Mermaid 代码卡 + 图表预览/错误行）；`layout.rs` 阅读态分支恢复纯阅读路径；`code.rs` 语言 pill 对 mermaid 显示 "Mermaid"；`blocks.rs::layout_math` 删除旧编辑分支。
  - app 适配（零行为变化）：`md_base/cache.rs::Strings` 补 `richtext-image-remote`/`richtext-image-failed`/`preview-image-loading`；`md_base/paint.rs` 映射 `ChevronUp`；`preview/html/preview_text.rs` 改重导出。
  - 测试/证据（实测）：新增 `tests/m4_edit_display.rs` 6 条；`cargo test -p aimio-markdown --locked --offline` 全绿（lib 47 + `dependency_guard` 6 + `semantic_normalize` 22 + `typeset_flow` 3 + `scene_query_flow` 3 + `m3_image_pipeline` 6 + `m4_edit_display` 6 + doctest 1）；`cargo test --workspace --locked --offline` 全绿（app lib 431 + `structure_guard` 3 + `readme_badges` 1 + 既有集成全过）；`cargo check --workspace --locked --offline`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 全绿。
  - 文档：01 §11 新增 M4 三批方案 + M4a 落地记录；02 矩阵 §5 编辑显示态行与 §7 M4 行；03 清单状态行；roadmap Phase-12 行；CHANGELOG；`crates/aimio-markdown/README.md`；CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 调研编辑页现状（`richtext/` 自算 layout/paint/几何）与核心 `typeset` 差距，定 M4 拆三批（M4a 核心编辑显示态 → M4b 编辑页切核心 → M4c 显示标记开关 + W5 清理）。
2. L1 增编辑源码投影、`preview_text` 迁核心、`IconName::ChevronUp`。
3. L3 新增 `source_box.rs` 覆盖 Math/HTML/Image/Frontmatter/Mermaid 编辑显示态源码框 + 预览，并保持阅读态路径不变。
4. 补核心 `m4_edit_display` 6 条独立端口测试与 app 文案/图标适配。
5. 文档闭环 + 全门禁验证。

## 下一步（按优先级，注明阻塞项）

1. **M4b（下一批，最大体量）**：编辑页切换核心——`richtext/` 删除自算 layout/paint/几何（`layout*.rs`/`table_layout.rs`/`layout_estimate.rs`/`geometry.rs`/`boxes.rs`/`image.rs` 绘制/`paint*.rs`/`preview.rs`），改消费核心 `LayoutCache`/`LaidDoc`/`Scene`/`query`；编辑显示态参数经核心 `DisplayOptions/BlockUiState`；补齐编辑态代码卡按钮策略（复制常显、编辑页无折行切换）与表格/列表/callout/脚注/代码逐项对齐 + 影子几何对照；Phase-10/11 全部交互回归 + 三组双路径截图 + 性能门禁。见 [01 §11](../docs/design/specs/phase-12/01-md-backend-layering.md) M4 表。
2. **M4c**：新增「显示 Markdown 标记」显示参数（默认隐藏 + 设置›外观开关 + i18n）：L1 由 `RichDoc.source` + 块源范围投影标记片段；删旧预览回退路径（`preview::md_view::render_document`、`base_reading.enabled`、旧对齐测试/死代码）；结构守卫固化（app 不持几何/状态机、核心禁读 AST/不依赖上层、禁止第二套排版）；阶段报告。
3. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）。
4. 待所有者实机走查：W3 的 A6/A7；backlog：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余。
5. 安装版：待所有者验收后按红线主动构建（`cargo build --release -p aimio --locked` → ISCC → `dist\aimio-md-{版本}-setup.exe`，不升版本号）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout/查询入口；L3 不读 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock.raw`/`.runs`（只经 L1 `FlatInline`/`LayoutGroup`）。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- L2 单一真源在 `aimio-markdown::render`；L3 在 `typeset`；L4 出口/查询在 `scene`/`query`；app `md_base` 仅端口适配/`PaintBackend` 绘制适配/类型重导出/远程需求派生；旧 `preview` 冻结只重导出/致命修复（`preview/html`、`preview/highlight`、`preview/html/preview_text` 已改消费核心）。
- 旧 `DocMeta.definitions` 只存 URL 字符串；引用式链接/图片 title 在语义层为 None（HTML `<a title>` 保留在 `Piece.link_title`，L3 行内链接暂无 title 出口）。
- M3 已知边界：Markdown 独立块图有 alt 题注、HTML `<img>` 无题注（旧预览口径保留）；HTML 表格表头不加粗、GFM 表头加粗；未知/坏图占位文案原因由 `MediaProvider::image_error` 决定；TeX/Mermaid 引擎、图片解码/SVG/GIF/远程下载仍在 app 经 `MediaProvider`；`Scene.media_requests` 只含未就绪/失败请求（已加载本地图不重复登记）。
- M4a 边界：`DisplayOptions.editing` 下源码框/预览（Math/HTML/Image/Frontmatter/Mermaid）在核心；显示标记开关（`MarkVisibility`）尚未实现（M4c）；app 编辑页仍走 `richtext` 自算排版（M4b 切换）；编辑覆盖层切换后需校对编辑态代码卡按钮策略、表格/callout/脚注/列表与核心阅读态差异。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心测试：`cargo test -p aimio-markdown --locked --offline`（`--test m4_edit_display` / `m3_image_pipeline` / `typeset_flow` / `scene_query_flow` / `semantic_normalize` / `dependency_guard`）；依赖 `cargo tree -p aimio-markdown --depth 1`。截图门禁：`cargo test -p aimio-app --lib base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot`；性能：`cargo test -p aimio-app --lib probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 M4a 注意：编辑显示态源码框在 `typeset/source_box.rs`，`layout_editing_block` 只覆盖编辑专属块族（Math/Diagram/Image/Frontmatter/Mermaid code）；其余块族（段落/标题/表格/代码/callout/脚注/列表等）在 `layout.rs`/`blocks*.rs` 共用阅读态实现（M4b 逐项校对差异）。源码框文本用 `synthetic_text` 经 `append_inline_at` 写入 `LaidBlock.text`（可定位模型偏移）；HTML/Mermaid 预览文本只经 `inline::layout + inline_query::items` 输出绘制项，不写入 `LaidBlock.text/spans/lines`（装饰文本）。
- 2026-12-21 M4a 注意：图片编辑预览按编辑页口径（`card_w` 只缩不放、占位 240×120、远程不加载显示 `richtext-image-remote`、失败 `richtext-image-failed`、pending `preview-image-loading`），与阅读态 `layout_image_block`（`image_max_width`/题注左对齐）不同口径；核心文案键在 app `md_base/cache.rs::Strings` 映射。
- 2026-12-21 M4a 注意：`LayoutCache` 块缓存键不含媒体状态；更换媒体来源（公式/图表/图片结果）须先 `clear` 或重建缓存（测试中用新 `LayoutCache`）。
- 2026-12-21 M4a 注意：`LayoutBlock.edit_source` 为 L1 编辑源码投影（HtmlBlock 首块 raw、Image source）；`SemanticDoc` 等价断言不受影响（`to_semantic` 不读取）。
- 收尾后自测合格可主动 commit（不推送）；本次 M4a 变更已全门禁通过，可 commit；安装版构建须所有者验收合格后主动执行。

# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M4c-2（旧预览回退清理 W5 + 结构守卫固化 + M4c 阶段报告）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 核心 M0~M4 已全部完成**（2026-12-21）：W0~W3、M0~M3、M4a（`43c8bdf`）、M4b（`9f27eb8`）、M4c-1（`bf4857c`）、**M4c-2（本次，全门禁通过）**。后续 P1~P4 后端域与安装版待所有者安排/验收。
- **M4c-2 ✅ 已完成（2026-12-21，本次会话）**：
  - 删除回退开关与旧路径：`ReadingBase.enabled`（`AIMIO_MD_LEGACY_PREVIEW`）删除；`workspace/panes.rs` 无条件 `reading_base::render_document`；`translate/translate_view.rs` 只留 `StreamingBlock`/`estimate_row` 转交 `translate_base::render`；`gallery/thumb/state.rs` 删 `ThumbParams.base_enabled`/旧 `render.rs` 调用，无条件 `base_render::render_base`；`translate_base.rs` 改用 `App.gifs`。
  - app 状态清理：`App` 删 `block_window`/`translation_window`/`row_docs`/`code_session`/`math_cache`/`mermaid_cache`/`heights_for`，新增 `gifs: GifPlayer`；`translate/mod.rs`、`workspace/document.rs`、`gallery/{mod,snapshot}.rs` 同步。
  - 删除旧 `preview/` 渲染外壳：`md_view.rs`(+`md_view_tests`)、`md_window.rs`、`md_extra.rs`、`link_action.rs`、`md_inline.rs`、`md_list.rs`、`table.rs`(+`table_tests`)、`callout.rs`、`code.rs`、`html/`、`inline_text/`、`math/{inline,inline_layout,inline_select,inline_source,inline_tests}.rs`；删除 `gallery/thumb/render.rs`、`md_base/shadow_tests.rs`、`richtext/tests_baseline.rs`。
  - 保留 `preview/` 共享支撑：`body_width`/`document_theme`/`typography`/`diagram_theme`/`fonts`/`highlight`/`footnote`/`lightbox`/`math`/`md_image`/`mermaid`；`LinkClick`/`OutlineMap`/`click_link`/`open_in_browser` 迁 `workspace/reading_base/action.rs`；`footnote.rs` 只留 `FootnoteIndex` + 常量。
  - 死代码收口：`ui/buttons.rs` 删 `PillStyle`/`pill_button` 与其测试片段；`ReadingStyle` 删 `block_align`/`list_depth`；`footnote` 删 `render_definition`；`md_image/{mod,remote}.rs` 删旧 `render_image*`/`ImageOptions`/`render_placeholder`/`remote::render`（`remote_tests` 改调 `poll`）；`mermaid` 删旧 `render_block`/`layout_preview`/`paint::draw`；`math` 删旧段落缓存/`inline*`/`has_inline_math`/`render_block`。
  - 守卫：app `tests/structure_guard.rs` 现 5 条（新增 `legacy_preview_fallback_and_second_layout_stay_deleted`：旧模块文件不得存在；源码禁现回退开关/旧渲染符号；阅读/译文/缩略入口唯一走基座；同时移除旧 `preview/html` 引用）；核心 `tests/dependency_guard.rs` 现 7 条（新增 `edit_respects_core_layers_and_lower_layers_never_depend_on_edit`：`edit` 禁读 `crate::parse`；`parse/document/semantic/render/typeset/scene/query/ports` 禁引 `crate::edit`）。
  - 测试：退役旧双路径对齐测试（`base_matches_legacy_reading_screenshots`、`base_badge_rows_flow_like_legacy`、`base_translation_matches_legacy_screenshots`、`base_thumbnail_matches_legacy_screenshot`、`shadow_preview_vs_base_corpus`、`richtext::tests_baseline`）；保留阅读/译文/缩略行为回归；`md_image/remote_tests` 改写为 `poll` 接口（静态只读/宽度升级/超预算双图常驻/预算淘汰/在飞上限）。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 395 passed + `structure_guard` 5 + 全部集成；核心 lib 47 + `dependency_guard` 7 + 既有集成；config/translate/update/i18n/xtask 全过）、`scripts/check-size`、`scripts/check-secrets` 全绿。
  - 文档：新增 [M4c 阶段报告](../../docs/design/specs/phase-12/m4c-report.md)；同步 `01 §11`（M4c-2 记录）、`02` 矩阵、`03` 清单、`00-unified`/合同状态、roadmap（Phase-12 核心完成）、`architecture/{overview,02-app-modules}`、`crates/aimio-app/{README,AGENTS}`、`crates/aimio-markdown/README`、CHANGELOG。

## 上一轮完成了什么（M4c-1，已提交 `bf4857c`）

1. `Config.show_markup`（默认关，兼容缺字段，不升 `FORMAT_VERSION`）+ 设置 › 外观 › 文档开关 + 中英文案。
2. 核心 `edit/markup.rs`：`DisplayBlock.markup` 规范标记投影 + `BlockLayout.display_text`/`StyleSpan.model`/`markup_shown` 与模型↔展示映射。
3. `edit::geometry`/`edit::scene`/`edit::items` 按模型/展示分离排版与交互，`CachedLayout.mark_visibility` 缓存重排。
4. app `richtext/` 接线与薄改（导航/光标/IME/浮条/对象 chrome）；阅读/译文/缩略图固定 `Hidden`。
5. 核心 `m4c_show_markup` 3 条 + app `tests_m4c` 2 条 + 设置/config 测试，全门禁通过并提交。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机走查与验收**：M4b/M4c-1 编辑页显示标记开关（亮/暗）+ M4c-2 阅读/译文/缩略图外观；无阻塞，待所有者。
2. **安装版**：验收合格后按红线主动构建 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（不升版本号、不推送；待验收）。
3. **其它后端域**：按 [03 清单](../../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 与 ADR-0016 排期 P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展 `aimio-translate`/`aimio-config`/`aimio-update`、P4 `aimio-gallery`/`aimio-platform`（待所有者排期）。
4. **迁移期门面 crate 退役（已登记 roadmap §3.3 顺延，先不急）**：`crates/aimio-md`/`crates/aimio-richtext` 仅重导出，实现已在 `aimio-markdown::{parse,document}`；当前仍被 app/translate/xtask 使用并承载 102 条旧集成测试（20+82），所有者 2026-12-21 确认先保留；触发条件：调用方改经 `aimio_markdown` 且测试迁移/退役后，一并删目录/Cargo 依赖/README；根 `aimio-md/` exe 薄壳不删。
5. **backlog**：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余等既有项不变；TeX/Mermaid/图片引擎进一步核心化不在 M4 范围（当前保留 `preview/` 端口适配）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset`/`edit` 不直接读 `parse` AST；`edit` 为顶层且下层禁引 `crate::edit`；禁止 app 按语法分支与平行 layout/查询入口。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；旧路径只接受致命修复的原则随 M4c-2 删除旧路径而终；新能力只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- M4c-1 口径：显示标记是**编辑页专属**（阅读/翻译/缩略图固定 `MarkVisibility::Hidden`）；`MarkVisibility::Shown` 时标题 `#` 前缀 + 行内样式/链接规范标记以 `DocumentColors.caption` 插入 `display_text`；映射必须传 `layout.markup_shown`；列表/任务/引用竖线/callout/代码卡/表格网格/脚注上标/源码框沿用既有图形显示态，不还原原文写法，链接 title 不显示。
- M4c-2 口径：`preview/` 只留共享支撑（主题/排版门面/字体/图片解码/公式图表引擎/脚注索引/高亮/lightbox/正文列宽）；旧双路径截图/影子对齐测试随旧路径退役，后续视觉回归以基座自身基线 + 所有者在场走查为准；`App.gifs` 取代旧 `CodeSession` 仅承载 GIF 播放；`ReadingStyle` 不再带旧布局字段（`block_align`/`list_depth`）。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-secrets`。
- 守卫修改后不要恢复被禁符号（app 源码/测试源码行禁止 `base_reading.enabled`/`AIMIO_MD_LEGACY_PREVIEW`/`md_view::`/`md_window::`/`md_extra::`/`preview::code::`/`BlockWindow`/`RowWindow`/`CodeCtx`/`CodeSession`/`render_block_inner`/`render_markdown(`；核心 `edit` 不出现 `crate::parse`，下层不出现 `crate::edit`）。
- `App.gifs` 由 `reading_base::render_document`（经参数 `gifs`）与 `translate_base::render` 使用；`gallery/thumb/state.rs` 现无 `begin_frame`，`App.ui` 只调 `image_cache.begin_frame()`。
- `md_image/remote.rs` 的 `Entry::Failed(String)` 字段保留诊断文案但当前不展示（`#[allow(dead_code)]`）；`poll(ui,url,max_px,still,remote)` 是不绘制状态查询入口（`RemoteState::{Ready,Pending,Failed}`），`remote_tests` 已改调它。
- `DocumentColors` 保留核心调色板全量镜像（未用字段 `#[allow(dead_code)]`）；`CalloutTone`/`callout_tone` 仅测试消费（`#[allow(dead_code)]`）；`FootnoteIndex::{number,definition_info}` 为 `#[cfg(test)]`；`FootnoteIndex` 实体渲染走核心 `typeset` 块族。
- 测试基线：app lib 395（含 `richtext::` 62 + 其它）；`structure_guard` 5；核心 lib 47；`dependency_guard` 7；`m4c_show_markup` 3；`m4b_edit_layout` 4；`m4_edit_display` 6。
- 2026-12-21 注意：`edit/items.rs` 596 行接近 600 上限；PowerShell 5 无 `Set-Content -NoNewline`，文本修改用 edit/write 工具（尤其中文文档）；`docs/architecture/02-app-modules.md` 是全量架构盘点，改动区域/模块职责需同步。
- 收尾后自测合格可主动 commit（不推送）；安装版须所有者验收合格后主动执行。

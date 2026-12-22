# Phase 15 设计稿：ADR-0016 剩余批次 P2~P4 后端域下沉

- 状态：已完成并验收（2026-12-22 所有者验收通过；P2 `aimio-editor`、P3 `aimio-translate` 扩展、P4 `aimio-gallery`/`aimio-platform` 均已落地；[阶段报告](report.md)）
- 日期：2026-12-22
- 关联：[Phase-15 方案](../../plans/phase-15-backend-remaining.md) ·
  [ADR-0016 UI 层零纯逻辑](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md) ·
  [03 app 可独立后端清单](../phase-12/03-app-backend-extraction-inventory.md) ·
  [Phase-14 设计稿](../phase-14/00-workspace-backend.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [CONTEXT](../../../../.agents/CONTEXT.md)
- 何时读：实施/验收 `aimio-editor`/`aimio-translate` 扩展/`aimio-gallery`/`aimio-platform` 下沉，
  或修改编辑/翻译/宫格/单实例入口前。

## 1. 背景

- ADR-0016 立规：`aimio-app` 只留 UI/适配/编排，与 UI 无关的逻辑全部归后端分组并暴露唯一公开入口。
  Phase-14 已完成 P1 `aimio-workspace` 并验收；本阶段完成剩余 P2~P4，完成 ADR-0016 收口。
- 现状：源码编辑器模型/布局/高亮、查找/命令计划、富文本源码框与查找状态散在 app `editor/` 与
  `richtext/`；翻译会话线程/窗口/导出/探测/解析与 `settings_probe` 线程协议混在 app；宫格卡片装配/
  缩略预算/缩放与单实例 IPC/互斥在 app `gallery/` 与 `single_instance.rs`。
- 本轮不改用户可见行为，只改归属与依赖方向；验收核心是「等价 + 零回归 + 边界固化」。

## 2. 目标与不覆盖

- 目标：新建 `aimio-editor`、`aimio-gallery`、`aimio-platform`，扩展 `aimio-translate`，承接 P2~P4
  纯逻辑并作为唯一公开入口；`aimio-app` 只做 UI 适配、事件转发、事务应用与渲染编排。
- 不覆盖：Markdown 总后端分层（`aimio-markdown`）、P1 工作区域、`aimio-md`/`aimio-richtext` 门面退役、
  界面视觉与交互行为、清单外逻辑、安装版重建。

## 3. 后端归属判定（standards/11 §1.3）

| 能力 | 能否脱离 UI 运行/单测 | 归属 | 公开入口 | App 侧职责 |
|---|---|---|---|---|
| 源码编辑器文本模型/选区/撤销栈/缩进/词移动 | 能 | `aimio-editor::model` | `EditorState`/`Cursor`/`EditGroup`/`LineIndex`/`TextEdit`/`Join`/`apply`/`clamp_pos`/`next_boundary`/`prev_boundary`/`word_left`/`word_right` | 输入/IME/快捷键事件翻译、绘制调用 |
| 可视行布局与命中/几何 | 能（字体量测回调注入） | `aimio-editor::layout` | `Layout`/`VisualLine`/`ensure_layout`/`PAD_*`/`TAB_WIDTH` | 字体量测回调、绘制 |
| 源码高亮缓存 | 能 | `aimio-editor::highlight` | `Highlights`/`HIGHLIGHT_LIMIT` | 配色映射与绘制 |
| 源码查找/替换计划 | 能 | `aimio-editor::find` | `FindState`/`sync_matches`/`step`/`replacement_edits` | 查找条 UI、输入框与焦点 |
| 选区包裹/链接命令计划 | 能 | `aimio-editor::commands` | `wrap_plan`/`link_plan`/`SelectionPayload`/`SelectionReceiver` | 菜单/快捷键触发、剪贴板/事务应用 |
| 富文本源码框纯计算 | 能 | `aimio-editor::source_box` | `SourceContext`/`source_context`/`normalize_newlines`/`source_insert`/`source_backspace`/`source_delete`/`source_cut_selection` | 编辑覆盖层事件、事务应用与渲染 |
| 富文本查找状态 | 能 | `aimio-editor::find_edit` | `FindEdit`/`next_match_after` | 查找条 UI、高亮绘制与滚动 |
| `EditorCommand` 可用性门控/执行、粘贴与选区轮询 | 否（依赖 running/readonly/focus/inflight 瞬态） | 留 `aimio-app` | — | UI 编排 |
| 翻译目标/可见源块/窗口泵 | 能 | `aimio-translate::window` | `translation_targets`/`visible_source_blocks`/`select_window_targets`/`should_pump_window` | 每帧调用、视图/滚动状态 |
| 导出判定与缓存目录清理 | 能 | `aimio-translate::export` | `is_source_target`/`export_is_expected`/`clear_cache_directory` | 导出确认/提示与状态刷新 |
| 翻译会话线程调度/事件/缓存节流 | 能（唤醒端口注入） | `aimio-translate::session` | `TranslateEvent`/`UnitResult`/`STREAM_REFRESH`/`CACHE_SAVE_INTERVAL`/`should_flush_cache`/`spawn_session` | 注入 `ui.waker()`、轮询事件、回填视图/缓存 |
| 探测请求与 models.dev 目录 | 能 | `aimio-translate::probe` | `catalog_path`/`catalog_age_days`/`load_catalog`/`refresh_catalog`/`fetch_models`/`test_connection`/`test_free_source`/`test_model` | 线程+mpsc 适配（`ProbeEvent`/`spawn`）、错误文案映射、设置页/通知 |
| 文档解析成翻译单元 | 能 | `aimio-translate::parse` | `Parsed`/`parse_units` | 后台解析线程调度与结果应用 |
| `EngineFingerprint` 配置指纹、`settings_probe` 事件协议/线程适配 | 否（App 状态/线程适配） | 留 `aimio-app` | — | 与 `ui.waker()`、`App` 字段、i18n 文案映射 |
| 宫格卡片模型/扫描树查找/目录装配/前纸 | 能 | `aimio-gallery::index` | `GalleryEntry`/`FolderDoc`/`Card`/`entries_under`/`entries_from`/`subtree_for`/`same_path`/`card_data`/`display_name` | 缓存句柄、每帧取数、卡片绘制 |
| 缩略预算/估算/任务规划 | 能 | `aimio-gallery::thumb` | `MAX_DOCS`/`MAX_BYTES`/`PREFIX_BYTES`/`DOC_FIXED_BYTES`/`DOC_ESTIMATE_FACTOR`/`REVEAL`/`estimate_doc_bytes`/`plan_tasks` | 预取线程/`ThumbStore` 缓存与渲染会话 |
| 缩略缩放规格 | 能 | `aimio-gallery::scale` | `thumb_ratio`/`thumb_content_width` | 组装 `ReadingStyle`、`ThumbScale` 与绘制 |
| 单实例互斥/命名管道 IPC/路径转发 | 能（唤醒端口注入） | `aimio-platform` | `Guard`/`Launch`/`acquire`/`send_to_running`/`start_incoming`/`set_waker`/`waker_registered`/`take_incoming` | `MessageBoxW`、路径落工作区/文档、入口编排 |
| 宫格渲染/卡片/转场/布局/动效、`ThumbStore`（`RichDoc`+`LayoutCache`）与预取线程 | 否（渲染会话/UI 句柄） | 留 `aimio-app` | — | 调 `aimio-markdown` 与媒体端口 |

## 4. 方案

### 4.1 crate 结构与依赖

- **P2 `crates/aimio-editor`**：内部模块 `model`/`layout`/`highlight`/`find`/`commands`/`source_box`/
  `find_edit` 私有，`lib.rs` 只重导出公开入口；依赖 `aimio-markdown` 公开入口（`render::highlight`、
  `document::{RichEditor, search, ...}`、`query::caret`），零 `cpui`/`aimio-app`。
- **P3 扩展 `crates/aimio-translate`**：新增私有模块 `window`/`export`/`session`/`probe`/`parse`，
  `lib.rs` 重导出；新增直接依赖 `aimio-markdown`（`parse::{Document, Heading, outline}` 与
  `document::{RichDoc, import_document}`），既有 `aimio-config`/`aimio-update`/`ureq` 依赖不变。
- **P4 `crates/aimio-gallery`**：内部模块 `index`/`thumb`/`scale` 私有；依赖 `aimio-workspace`、
  `aimio-i18n`；零 `cpui`/`aimio-app`。
- **P4 `crates/aimio-platform`**：单一平台模块（Windows FFI + 非 Windows 桩）；仅 `std` 与
  `kernel32` `#[link]` 声明，零外部依赖、零 `cpui`/`aimio-app`。
- 依赖图（单向、无环）：

```
aimio-app → aimio-editor → aimio-markdown
          → aimio-gallery → aimio-workspace, aimio-i18n
          → aimio-platform (std + Win32 kernel32)
          → aimio-translate → aimio-markdown, aimio-md, aimio-config, aimio-update, ureq
          → aimio-workspace → aimio-config, aimio-markdown, aimio-translate, trash
```

### 4.2 P2 迁移清单（`aimio-editor`）

| 来源（app） | 去向（editor） | 处理 |
|---|---|---|
| `editor/model.rs`、`editor/layout.rs`、`editor/highlight.rs` 与测试 | `model`/`layout`/`highlight` | 原样迁移 + 测试随迁；app 侧 `model.rs`/`layout.rs` 变薄重导出，`highlight.rs` 删除，`preview/highlight` 只重导出 `Token`/`TokenKind` |
| `editor/find_replace.rs` 纯部分 | `find` | `FindState`/`sync_matches`/`step`/`replacement_edits` 迁入；查找条 UI 留 app |
| `editor/editor_commands.rs` 纯部分 | `commands` | `wrap_plan`/`link_plan`/`SelectionPayload`/`SelectionReceiver` 迁入；命令门控/执行留 app |
| `richtext/input_source.rs` 纯计算 | `source_box` | `SourceContext`/`source_context`/`normalize_newlines`/`source_insert`/`source_backspace`/`source_delete`/`source_cut_selection` 迁入；App 只做事务应用 |
| `richtext/find.rs` 状态部分 | `find_edit` | `FindEdit`/`next_match_after` 迁入；查找条/绘制留 app |

### 4.3 P3 迁移清单（扩展 `aimio-translate`）

| 来源（app） | 去向（translate） | 处理 |
|---|---|---|
| `translate/mod.rs`：`translation_targets`/`parse_units`/`Parsed` | `window`/`parse` | 迁入并重导出；`EngineFingerprint` 与 App 方法留 app |
| `translate/translate_window.rs` 纯部分 | `window` | `should_pump_window`/`visible_source_blocks`/`select_window_targets` 迁入；视图/滚动留 app |
| `translate/translate_export.rs` 纯部分 | `export` | `is_source_target`/`export_is_expected`/`clear_cache_directory` 迁入；导出 UI 编排留 app |
| `translate/translate_run.rs` 会话线程与节流 | `session` | `TranslateEvent`/`UnitResult`/`STREAM_REFRESH`/`CACHE_SAVE_INTERVAL`/`should_flush_cache`/`spawn_session` 迁入；App 注入 `ui.waker()`、轮询事件 |
| `settings/settings_probe.rs` 请求/目录 | `probe` | `catalog_path`/`catalog_age_days`/`load_catalog`/`refresh_catalog`/`fetch_models`/`test_connection`/`test_free_source`/`test_model` 迁入；`ProbeEvent`/`spawn`/`spawn_on` 与错误文案映射留 app |

- `aimio-config`/`aimio-update` 维持既有职责（`config_store.rs` 为 21 行写回适配，无新增纯逻辑；
  更新检查/下载已在 `aimio-update`）。

### 4.4 P4 迁移清单（`aimio-gallery` + `aimio-platform`）

| 来源（app） | 去向 | 处理 |
|---|---|---|
| `gallery/data.rs`：卡片模型/`entries_under`/`same_path`/`subtree_for`/`card_data`/`display_name` 与测试 | `aimio-gallery::index` | 迁入并重导出；App 保留 `current_dir`/`store_cards`/`SnapshotState`/`snapshot_state`/`entries_for`/`entries_under` 包装 |
| `gallery/thumb/state.rs`：预算常量/`estimate_doc_bytes`/`REVEAL` | `aimio-gallery::thumb` | 迁入并重导出；`ThumbStore`/`ThumbDoc` 渲染会话留 app |
| `gallery/thumb/prefetch.rs`：`dir_tasks` 预算/去重/顺序 | `aimio-gallery::thumb::plan_tasks` | 纯规划迁入；预取线程/`PrefetchState`/mtime 校验留 app |
| `gallery/thumb/scale.rs`：比例/内容宽 | `aimio-gallery::scale` | 迁入并调用；`ThumbParams::at` 的 `ReadingStyle` 组装留 app |
| `single_instance.rs`：互斥/命名管道/监听/发送/转发队列 | `aimio-platform` | 迁入；`MessageBoxW`、`notify_running`、`poll_incoming` 路径落工作区留 app；唤醒端口改为 `set_waker` 注入 `ui.waker()` |

### 4.5 结构守卫

- `crates/aimio-editor/tests/dependency_guard.rs`、`crates/aimio-gallery/tests/dependency_guard.rs`、
  `crates/aimio-platform/tests/dependency_guard.rs`：读自身 `Cargo.toml`/源码，断言无 `cpui`/`aimio-app`。
- `crates/aimio-app/tests/phase15_structure_guard.rs`（独立守卫文件；app 结构守卫共 7 条：
  `structure_guard.rs` 6 + `phase15_structure_guard.rs` 1）新增 `backend_domain_logic_lives_in_extracted_crates`：
  - app 源码不得出现 P2~P4 已迁实现符号（`fn wrap_plan(`、`fn link_plan(`、`fn next_match_after(`、
    `fn sync_matches(`、`fn replacement_edits(`、`fn source_context(`、`fn translation_targets(`、
    `fn parse_units(`、`fn should_pump_window(`、`fn select_window_targets(`、`fn visible_source_blocks(`、
    `fn export_is_expected(`、`fn clear_cache_directory(`、`fn should_flush_cache(`、`fn catalog_age_days(`、
    `fn catalog_path(`、`fn load_catalog_cache(`、`fn fetch_catalog(`、`fn save_catalog_cache(`、
    `fn spawn_session(`、`fn card_data(`、`fn same_spelling(`、`fn subtree_for(`、`fn estimate_doc_bytes(`、
    `fn plan_tasks(`、`fn thumb_ratio(`、`fn thumb_content_width(`、`CreateMutexW`、`CreateNamedPipeW`、
    `fn acquire_named(`、`fn listen_loop(`、`fn send_message(`）；
  - app 必须引用 `aimio_editor::`/`aimio_translate::`/`aimio_gallery::`/`aimio_platform::` 公开入口，
    manifest 依赖四个 crate，新 crate 依赖守卫存在；`single_instance.rs` 保留 `MessageBoxW` 适配。

### 4.6 测试与验证策略

- 迁移测试随模块进入各后端 crate 单测（等价性优先）；`aimio-translate` 既有集成测试（cache/export/
  plan/openai）保持全绿；`aimio-gallery`/`aimio-platform` 自含单测与依赖守卫。
- app 侧保留既有 Harness 行为测试，不删除断言，只改调用路径；新增结构守卫。
- 每批提交前跑对应 crate 与 app 测试/clippy；收尾跑全 workspace 门禁、`cargo xtask selfcheck --perf --shots`
  与 `bash scripts/check-*`。

## 5. 公开入口清单（实际落点，以各 crate `lib.rs` 为准）

```rust
// aimio-editor/src/lib.rs
pub use commands::{SelectionPayload, SelectionReceiver, link_plan, wrap_plan};
pub use find::{FindState, replacement_edits, step, sync_matches};
pub use find_edit::{FindEdit, next_match_after};
pub use highlight::{HIGHLIGHT_LIMIT, Highlights};
pub use layout::{Layout, PAD_BOTTOM, PAD_TOP, PAD_X, TAB_WIDTH, VisualLine, ensure_layout};
pub use model::{Cursor, EditGroup, EditorState, INDENT, Join, LineIndex, TextEdit, apply, clamp_pos,
                next_boundary, prev_boundary, word_left, word_right};
pub use source_box::{SourceContext, normalize_newlines, source_backspace, source_context,
                     source_cut_selection, source_delete, source_insert};

// aimio-translate/src/lib.rs 新增重导出
pub use export::{clear_cache_directory, export_is_expected, is_source_target};
pub use parse::{Parsed, parse_units};
pub use probe::{catalog_age_days, catalog_path, fetch_models, load_catalog, refresh_catalog,
                test_connection, test_free_source, test_model};
pub use session::{CACHE_SAVE_INTERVAL, STREAM_REFRESH, TranslateEvent, UnitResult,
                  should_flush_cache, spawn_session};
pub use window::{select_window_targets, should_pump_window, translation_targets, visible_source_blocks};

// aimio-gallery/src/lib.rs
pub use index::{Card, FolderDoc, GalleryEntry, card_data, display_name, entries_from, entries_under,
                same_path, subtree_for};
pub use scale::{thumb_content_width, thumb_ratio};
pub use thumb::{DOC_ESTIMATE_FACTOR, DOC_FIXED_BYTES, MAX_BYTES, MAX_DOCS, PREFIX_BYTES, REVEAL,
                estimate_doc_bytes, plan_tasks};

// aimio-platform/src/lib.rs
pub use windows::{Guard, Launch, acquire, send_to_running, set_waker, start_incoming,
                  take_incoming, waker_registered};
```

## 6. 验收

- A1~A8 见 [Phase-15 方案](../../plans/phase-15-backend-remaining.md) §6；本设计的测试落点：
  - P2：`aimio-editor` lib 42 条 + 依赖守卫 2 条；app 编辑/富文本 Harness 测试全绿。
  - P3：`aimio-translate` 102 lib + 集成测试 + doctest 全绿；app 翻译/设置行为测试全绿。
  - P4：`aimio-gallery` 6 lib + 2 守卫、`aimio-platform` 2 lib + 2 守卫；app 宫格/缩略/单实例行为测试全绿。
  - 结构守卫：`crates/aimio-app/tests/phase15_structure_guard.rs` 新增 `backend_domain_logic_lives_in_extracted_crates` 且可复现失败；`structure_guard.rs` 6 条 + 本文件 1 条。

## 7. 风险与边界说明

- 拆缝时容易把 App 状态机整体搬空或复制一份：按 §3 边界表执行，App 只收集输入、应用结果。
- `ThumbStore`/预取线程与 `RichDoc`/`LayoutCache` 渲染会话深绑，P4 只迁可独立的数据装配/预算/规划/
  缩放；渲染会话留 app 适配，不复制第二套预算/排序规则（app 已改为调用 `aimio_gallery::plan_tasks`
  与常量/估算函数）。
- 平台 FFI：`MessageBoxW` 留 app 适配（`#[link(name = "user32")]`），IPC/互斥的 `#[link(name = "kernel32")]`
  与 SAFETY 注释随迁；Windows 单测覆盖互斥与管道坏客户端存活。
- 不新增外部依赖；若后续需要跨平台抽象再评估平台 crate 依赖，不在本轮引入。

## 8. 待决问题

无待决：沿用 Phase-14 默认口径——按子域（P2/P3/P4）分提交、不重建安装版、不升级版本号；
未要求建分支/推送/开 PR/打 tag，均未执行。

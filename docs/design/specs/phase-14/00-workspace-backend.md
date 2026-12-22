# Phase 14 设计稿：`aimio-workspace` 后端域（P1 工作区/文件/文档域下沉）

- 状态：已定稿（2026-12-22 所有者按默认定稿，含 §8 三项待决按默认执行）；M1/M2/M3 已落地，AI 自测门禁全过，待所有者验收（[阶段报告](report.md)）
- 日期：2026-12-22
- 关联：[Phase-14 方案](../../plans/phase-14-workspace-backend.md) ·
  [ADR-0016 UI 层零纯逻辑](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md) ·
  [03 app 可独立后端清单](../phase-12/03-app-backend-extraction-inventory.md) ·
  [Phase-12 分层设计](../phase-12/01-md-backend-layering.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [CONTEXT](../../../../.agents/CONTEXT.md)
- 何时读：实施/验收 `aimio-workspace` 下沉、修改工作区/文件/文档域入口或拆分 app 混合文件前。

## 1. 背景

- ADR-0016 立规：`aimio-app` 只留 UI/适配/编排，与 UI 无关的逻辑全部归后端分组并暴露唯一公开入口；
  03 清单把 P1 定为 `aimio-workspace`（高优先）：先迁今日零 UI 的约 1,171 行骨架，再拆
  `document`/`filter`/`links`/`outline`/`file_ops`/`save` 混合文件（预计再收约 1,000~1,500 行）。
- 现状：工作区扫描、路径规范、侧栏行模型、面包屑、格式过滤、文件动作、保存判定、链接与大纲
  提取散在 `aimio-app/src/workspace/` 与 `files/`；其中不少函数已经零 `cpui`/零 `App` 引用，
  却仍与 UI 同 crate，边界靠自觉，无法独立测试与复用。
- 本轮不改用户可见行为，只改归属与依赖方向；验收核心是「等价 + 零回归 + 边界固化」。

## 2. 目标与不覆盖

- 目标：新建零 UI crate `aimio-workspace`，承接工作区/文件/文档域纯逻辑并作为唯一公开入口；
  `aimio-app` 只做状态收集、结果应用、对话框/toast/刷新与 UI 瞬态。
- 不覆盖：`aimio-editor`/translate/config/update/gallery/platform 域；`aimio-md`/`aimio-richtext`
  门面退役；Markdown 解析/排版/渲染逻辑；界面视觉与交互行为；状态栏字数统计、滚动/排版几何等
  清单外逻辑（留在原处，记 backlog）。

## 3. 后端归属判定（standards/11 §1.3）

| 能力 | 能否脱离 UI 运行/单测 | 归属 | 公开入口 | App 侧职责 |
|---|---|---|---|---|
| 工作区扫描、条目树、截断、格式判断 | 能 | `aimio-workspace::scan` | `scan`/`Entry`/`Kind`/`ScanOutcome`/`is_markdown`/`markdown_stem`/`root_label` | 后台线程调度、waker、状态存储 |
| 路径规范/去重/前缀比较/根匹配 | 能 | `aimio-workspace::path` | `native`/`absolute`/`plain`/`strip_path_prefix`/`same_path`/`workspace_root_for`/`normalize_config_paths` | 配置读写触发 |
| 文档面包屑链 | 能 | `aimio-workspace::trail` | `document_trail` | 每帧缓存与渲染 |
| 内容显示过滤 | 能 | `aimio-workspace::filter` | `format_of`/`is_selected`/`filter_outcome`/`WorkspaceFilter` | 收集 epoch/格式/定位路径并写回句柄 |
| 侧栏可见行模型 | 能 | `aimio-workspace::sidebar` | `SectionId`/`RowKey`/`RowKind`/`Row`/`build_rows` | 行高/绘制/命中/展开动画驱动 |
| 文档加载与缓存规则 | 能 | `aimio-workspace::document` | `Document`/`load`/`cache_dir_for`/`cache_scope`/`legacy_cache_scopes`/`save_target`/`modified_since` | 切换/清空编排、对话框、翻译任务取消 |
| 链接解析与标题 slug | 能 | `aimio-workspace::links` | `heading_slugs`/`percent_decode`/`same_file`/`is_markdown_link`/`resolve_link`/`LinkTarget` | 跳转滚动、打开文档、toast |
| 大纲标题提取 | 能 | `aimio-workspace::outline` | `heading_plain`/`extract_outline`/`plain_titles` | 面板渲染、开合/滚动跟随、缓存失效时机 |
| 文件动作（新建/副本/重命名/移动/删除/缓存迁移） | 能 | `aimio-workspace::files` | `FileError`/`next_path`/`valid_component`/`rename_case_only_with`/`markdown_targets`/`migrate_caches_in`/`is_cross_device`/`create_document`/`create_folder`/`duplicate`/`rename`/`move_to`/`delete` | 确认框/toast、刷新侧栏/宫格、写回配置 |
| 保存写盘与外部修改判定 | 能 | `aimio-workspace::save` | `write_document`/`plan_save_as`/`modified_since` | 保存对话框、状态/基线更新、提示 |
| 文档切换/清空的 App 字段重置 | 否（UI/编辑器/翻译/滚动瞬态） | 留 `aimio-app` | — | 编排：调用 workspace 入口后重置 UI 状态 |
| 窗口标题/文档显示名/错误文案 | 否（本地化文案与界面展示） | 留 `aimio-app` | — | 用 `aimio-i18n` 组装文案 |
| 对话框、确认框、toast、快捷键、焦点 | 否（UI） | 留 `aimio-app` | — | 交互与展示 |
| 删除到回收站 | 能（OS 文件动作） | `aimio-workspace::files` | `delete` | 确认与提示 |

## 4. 方案

### 4.1 crate 结构与依赖（D1~D4）

- **D1 域分组独立 crate**：`crates/aimio-workspace`，内部模块 `scan`/`path`/`trail`/`filter`/
  `sidebar`/`document`/`links`/`outline`/`files`/`save` 均为私有 `mod`；`lib.rs` 只 `pub use`
  重导出公开类型与入口。外部（含 app）不能 import 子模块私有实现，只能走 facade 重导出。
- **D2 `SectionId` 拆分**：workspace 定义纯数据枚举 `SectionId { Home, Library }`（侧栏行模型
  只依赖它）；app `workspace/section.rs` 保留 UI 映射（标题文案、`IconName`、`ActiveSurface`、
  设置覆盖切换等）为自由函数/本地适配，不把 `cpui`/`cpui-icons` 类型带进 workspace。
- **D3 依赖方向**：`aimio-workspace → aimio-config`（`Config`/`RecentDocument`/`ContentFormat`/
  `write_atomic`）、`aimio-markdown`（`parse` 的 `Document`/`Heading`/`outline`）、
  `aimio-translate`（`cache_path`/`load_cache`/`TranslationCache`/`UnitKind`/版本常量）、`trash`
  （回收站删除，从 app 迁入）。不依赖 `aimio-i18n`/`aimio-update`/`cpui`/`aimio-app`；网络仍只在
  translate/update（workspace 不使用网络，`aimio-update` 仅经既有 translate 传递依赖）。
  - 取舍：缓存路径/载入规则当前公开在 `aimio-translate`，workspace 直接调用而不复制算法；若所有者
    不希望 workspace 依赖 translate，可把缓存路径/载入规则上移到 `aimio-config` 并让 translate
    重导出（改动更大，见 §8 待决 1）。默认按直接依赖执行。
- **D4 删除依赖迁移**：`trash` 从 `aimio-app/Cargo.toml` 移到 `aimio-workspace/Cargo.toml`
  （既有依赖，不新增）；app 不再直接调用 `trash`。
- 依赖图（单向、无环）：

```
aimio-app → aimio-workspace → aimio-config → aimio-markdown, aimio-i18n
                            → aimio-markdown
                            → aimio-translate → aimio-md → aimio-markdown
                                              → aimio-config, aimio-update
                            → trash (OS 回收站)
```

### 4.2 M1：零 UI 骨架迁移

| 来源（app） | 去向（workspace） | 处理 |
|---|---|---|
| `workspace/mod.rs`：`Entry`/`Kind`/`ScanOutcome`/`SCAN_MAX_*`/`scan`/`read_dir`/`sort`/`is_markdown`/`markdown_stem`/`root_label` | `scan` | 原样迁移 + 测试随迁 |
| `workspace/mod.rs`：`native`/`absolute`/`plain`/`strip_path_prefix`/`same_path`/`normalize_config_paths`/`workspace_root_for` | `path` | 原样迁移 + 测试随迁；`pub(crate)` 放宽为 `pub`（经 facade） |
| `workspace/sidebar/model.rs`：`RowKey`/`RowKind`/`Row`/`build_rows`/`push_entries`/`open_share` | `sidebar` | 依赖 `SectionId`（D2）；`Row.scale`/`guides` 作为纯数据保留 |
| `workspace/document_trail.rs`：`document_trail`/`TrailCacheEntry` | `trail` | 原样迁移 + 测试随迁 |
| `files/file_ops_fs.rs`：`next_path`/`valid_component`/`rename_case_only_with`/`markdown_targets`/`migrate_caches_in`/`is_cross_device` | `files` | 原样迁移 + 测试随迁；内部改用 `crate::path`/`crate::scan` |
| `workspace/document.rs`：`cache_dir_for`/`Document`/`load`（纯部分） | `document` | `Document::load` 归 workspace；`window_title` 留 app |

- app 侧保留同名薄转接（`pub(crate) use aimio_workspace::{...}`）或直接改调用点，删除旧实现，
  不保留第二份逻辑。`aimio-app` 内调用点按模块更新（`crate::workspace::scan` 等改经 facade）。
- `Sidebar` 的 `SectionId` 使用点改为 workspace 的纯枚举；UI 映射（图标/文案/surface）留 app。

### 4.3 M2：混合文件拆接缝

每个子项按「先补等价测试 → 抽纯内核进 workspace → app 改调并删旧分支」推进，单独提交。

1. **filter**：`format_of`/`is_selected`/`filter_outcome`/`filter_entries` 与 `Visibility` 核心
   迁为 `WorkspaceFilter`（持 `keep_dirs`/`key`/`visible`，提供 `keep_new_dir`、`sync(epoch,
   formats, locators, scanned)`）；app 的 `ensure_visible` 只收集 `scan_epoch`/`config.formats`/
   `gallery_stack.last()`/`document_path.parent()` 并调用 `sync`。`App.visibility` 类型改为
   `WorkspaceFilter`（字段访问同步调整）。
2. **links**：`heading_slugs`/`github_slug`/`percent_decode`/`is_markdown_link`/`same_file` 与
   链接目标解析（拆分 path/anchor、相对 `.md` 基准目录、`#slug` 归一、目标存在判定）迁入；
   app 的 `follow_document_link`/`jump_to_anchor` 只消费 `LinkTarget` 并执行打开/滚动/确认框。
   任务勾选（等长 `[ ]`↔`[x]`）属编辑文本变换，本轮留在 app 现有路径，后续归 `aimio-editor`。
3. **outline**：`heading_plain` 与大纲提取（`extract_outline` 包装 `aimio_markdown::parse`）及
   译文标题纯文本映射（`plain_titles(outline, units, cache)`）迁入；`rebuild_titles`/`invalidate_titles`/
   `sync_active*`/面板渲染留 app（消费 workspace 结果与 UI 滚动状态）。
4. **document**：`cache_scope`/`legacy_cache_scopes`/`model_cache_scope`（依赖 `Config`、mock 标记、
   env 模型覆盖）、`save_target`、`modified_since`、`remember_document` 的时间戳/配置更新规则迁入；
   `switch_to`/`clear_document` 的 App 字段重置（编辑器/翻译/排版/滚动/侧栏 reveal）留 app 编排，
   仅把加载、缓存载入/作用域计算、最近打开规则换为 workspace 入口；`window_title`/`document_name`
   文案留 app。
5. **save**：`write_document`（原子写封装）、`plan_save_as(path, exists)`（非 Markdown 自动补 `.md`
   与目标冲突拒绝）、外部修改检测迁入；`save`/`save_as` 的 App 状态更新（`saved_text`/`dirty`/
   `loaded_mtime`/缓存与图片基准/提示）与 `prompt_save_as`/确认框留 app。
6. **files**：`create_document`/`create_folder`/`duplicate`/`rename`/`move_to`/`delete` 的磁盘动作与
   命名冲突/大小写安全/回收站/缓存迁移规则迁入 `FileService`（自由函数 + `FileError`）；路径前缀
   迁移纯函数（对当前文档/工作区/最近打开等路径列表的 `rewrite_path_prefix`/`drop_path_prefix`
   规则）迁入；app 的确认框、toast、侧栏/宫格刷新、配置写回、未保存告警判定留 app。

### 4.4 结构守卫

- `crates/aimio-workspace/tests/dependency_guard.rs`：读自身 `Cargo.toml`/源码，断言依赖不含
  `cpui`/`aimio-app`，源码不出现 `cpui::`/`use cpui`/`aimio_app`。
- `crates/aimio-app/tests/structure_guard.rs` 扩展：
  - `aimio-app` 不得再定义扫描/过滤/链接解析/大纲提取/写盘/文件动作实现（按符号/源码特征检查，
    如 `fn scan(`、`fn read_dir(`、`fn filter_outcome(`、`fn write_document(`、`fn heading_slugs(`、
    `fn migrate_caches_in(` 等不得出现在 app `src/`）；
  - `aimio-app` 必须经 `aimio_workspace::` 公开入口调用（存在引用）；
  - 既有守卫（编辑页/基座）保持全绿。
- 守卫测试可复现失败：新增违规符号/依赖时测试变红。

### 4.5 测试与验证策略

- 迁移测试随模块进入 workspace 单测（等价性优先：同输入同输出）；对涉及临时目录的测试保持自清理。
- app 侧保留并扩充 Harness 行为测试：文档切换/保存/外部修改/文件动作/链接跳转/大纲/侧栏过滤；
  既有测试不得删除断言，只改调用路径。
- 每批提交前跑全门禁；收尾跑 `cargo xtask selfcheck --perf --shots` 与 `bash scripts/check-*`。

## 5. 数据与接口定义（草案，语义定稿；签名可按实现微调）

```rust
// lib.rs：只重导出公开入口与类型
pub use scan::{Entry, Kind, SCAN_MAX_DEPTH, SCAN_MAX_ENTRIES, ScanOutcome, is_markdown, markdown_stem, root_label, scan};
pub use path::{absolute, native, normalize_config_paths, plain, same_path, strip_path_prefix, workspace_root_for};
pub use trail::document_trail;
pub use filter::{WorkspaceFilter, filter_outcome, format_of, is_selected};
pub use sidebar::{Row, RowKey, RowKind, SectionId, build_rows};
pub use document::{Document, cache_dir_for, cache_scope, legacy_cache_scopes, load, modified_since, save_target};
pub use links::{LinkTarget, heading_slugs, is_markdown_link, percent_decode, resolve_link, same_file};
pub use outline::{extract_outline, heading_plain, plain_titles};
pub use files::{FileError, create_document, create_folder, delete, duplicate, is_cross_device,
                 markdown_targets, migrate_caches_in, move_to, next_path, rename, rename_case_only_with,
                 valid_component};
pub use save::{plan_save_as, write_document};
```

- `SectionId`：`#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum SectionId { Home, Library }`。
- `WorkspaceFilter`：`Default`；字段 `keep_dirs: BTreeSet<PathBuf>`、`visible: Vec<(PathBuf,
  ScanOutcome)>`（`key` 私有）；方法 `keep_new_dir(&mut self, dir: PathBuf)`、
  `sync(&mut self, epoch: u64, formats: &[ContentFormat], locators: &[PathBuf], scanned: &[(PathBuf,
  ScanOutcome)])`；`visible()` 访问器。
- `Document`：`Loaded { name, text }` / `Failed { name, error }` / `None`；`load(path: Option<&Path>)`；
  `save_target(document: &Document, path: Option<&Path>) -> Option<PathBuf>`；
  `modified_since(path: &Path, baseline: Option<SystemTime>) -> bool`。
- `cache_scope(config: &Config, mock: bool, env_model: Option<&str>) -> String`；
  `legacy_cache_scopes(config: &Config, mock: bool) -> Vec<String>`。
- `LinkTarget`：`Anchor(String)` / `Document { path: PathBuf, anchor: Option<String> }` /
  `Unsupported`；`resolve_link(raw: &str, current_document: &Path) -> LinkTarget`（含百分号解码、
  相对基准目录、仅 `.md`/`.markdown`、目标存在判定；目标为当前文档时返回 `Anchor`/自身）。
- `FileError`：枚举（`InvalidName`/`AlreadyExists`/`NotFound`/`Io(std::io::Error)`/`DeleteFailed`
  等，文案由 app 映射）。
- `plan_save_as(path: PathBuf) -> Result<PathBuf, SaveAsError>`（非 Markdown 补 `.md`；改写后目标
  已存在返回冲突错误，原目标冲突由对话框层确认）。
- `plain_titles(outline: &[Heading], units: &[aimio_translate::Unit], cache: &TranslationCache) ->
  Vec<Option<String>>`（无译文/无单元返回 `None`，app 回落原文标题）。
- `resolve_link` 与 `heading_slugs` 使用 `aimio_markdown::parse::Heading`；workspace 不引入
  `aimio-md` 门面新依赖（仅既有传递）。

## 6. 验收

- A1~A8 见 [Phase-14 方案](../../plans/phase-14-workspace-backend.md) §6；本设计的测试落点：
  - M1：各模块等价单测 + `dependency_guard`；app 编译与既有测试全绿。
  - M2：每子项等价单测 + 对应 Harness 行为测试（文档切换/保存/外部修改拒写/文件动作/链接跳转/
    大纲/过滤/侧栏）；`selfcheck --perf --shots` 基线不回退。
  - M3：结构守卫失败可复现；文档同步检查（断链/登记/README）。

## 7. 风险

- 拆缝时容易把 App 状态机整体搬空或复制一份：按 §4.3 边界表执行，App 只收集输入、应用结果。
- `WorkspaceFilter` 改变 `App.visibility` 类型会触及侧栏/宫格/快照/预取读取点：先全文检索
  `visibility` 调用方，再统一改为访问器；保持字段语义与缓存键不变。
- 文件动作/保存涉及数据安全：先补外部修改拒写、大小写重命名回滚、缓存迁移、删除确认等测试；
  不改变原子写与回收站语义。
- 依赖图：若 `aimio-workspace → aimio-translate` 被否决，按 §8 待决 1 调整后再开工。

## 8. 待决问题（2026-12-22 已按默认定稿执行）

1. **D3 依赖取舍（按默认直接依赖）**：workspace 直接依赖 `aimio-translate` 公开的缓存 API；
   若所有者希望文件/文档域不依赖翻译域，改为把缓存路径/载入规则上移到 `aimio-config` 并让
   translate 重导出（涉及 translate 公开 API 调整，需在 M2 前定）。
2. **安装版（按默认不重建）**：本轮用户可见行为不变，默认不重建安装版；是否仍按惯例验收后重建由所有者决定。
3. **提交粒度（按默认执行）**：M1 一个提交、M2 按 filter/links/outline/document/save/files 分提交、
   M3 收尾一个提交；如需合并/拆分按所有者意见调整。

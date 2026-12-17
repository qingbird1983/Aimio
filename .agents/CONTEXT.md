# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-156 设置页「显示」分区与按功能类显示格式筛选——实现完成，待所有者实机验收**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- Q-155（2026-12-18 已验收）：首个可安装版本、`.md` 关联、外部单文档收起侧栏（细节见 git 与方案）。
- **Q-156（2026-12-18 实现完成，待所有者实机验收）**：设置页新增「显示」分区 + 资料库显示格式筛选。
  - 设置页：`Section::Display`（通用/外观/**显示**/模型/翻译/文档库/快捷键/关于，`IconName::Eye`）；
    `settings/settings_display.rs` 按功能类卡片，本轮「资料库」卡：多选 `.md 文档（含 .markdown）`
    （`cpui::ui.checkbox`，默认勾选，来自 `ContentFormat::AVAILABLE`），下方说明目录规则 + 全不选提示；
    勾选变化 → 写 `config.display.library.formats` → `save_config` → `app.scan_epoch += 1`。
  - 配置（`aimio-config/src/display.rs`）：`ContentFormat::{Md}`（`AVAILABLE` 与默认值/设置页共用）、
    `SectionDisplay { formats }`、`DisplaySettings { library }` 挂 `Config.display`；缺字段默认 `[md]`，
    未知格式逐项跳过、空数组保持全不选、非数组回默认；**不升 `FORMAT_VERSION`（仍 7）**。
  - 过滤（`aimio-app/src/workspace/filter.rs`）：`format_of`（`.md`/`.markdown` → Md，不区分大小写）/
    `is_selected` / `filter_outcome` / `ensure_visible` + `Visibility`（`App::visibility` 缓存：
    key = scan_epoch + formats + keep_dirs + locators(宫格栈顶、当前文档父目录)；`visible` 供读取）。
    文件只留所选格式；目录保留当且仅当过滤后子树非空或 `keep.iter().any(|k| k.starts_with(dir))`
    （祖先链保留）；`formats` 为空返回空树；新建目录经 `file_ops::create_folder` 登记 `keep_new_dir`。
  - 接入点：侧栏 `sidebar/model.rs`（新增 `RowKind::LibraryFormatEmpty` 提示行；`build_rows` 追加
    `formats_empty: bool` 参数；无工作区时仍先显示无工作区空态）与 `tree.rs`（render 先 `ensure_visible`；
    点提示行 → 设置「显示」分区）；宫格 `data.rs`（`entries_under` 读 `app.visibility.visible`；
    `entries_for`/`snapshot_state` 调用前 ensure；`collect_folder_docs`/`folder_docs_from_walk`/
    `walk_selected_files` 按所选格式且缓存随 `scan_epoch` 失效）、`rebuild.rs`（`cards_for` ensure；
    后台重建传 formats，静默期结果按 epoch 校验）、`gallery/mod.rs`（空卡片且全不选 → 提示 + 「去设置勾选」
    按钮；`breadcrumb` 的 `exit_anchor` 前 ensure）、`thumb/prefetch.rs`（读可见树；`start_prefetch` 带 formats）；
    `sidebar::remove_workspace` 提升 `scan_epoch` 使缓存立即失效。
  - 文案：`settings.ftl` `settings-display*`（中英）；`workspace.ftl` `sidebar-library-formats-empty` /
    `workspace-gallery-formats-empty` / `workspace-gallery-formats-empty-action`（中英）。
  - 自检：`boot::offscreen` 支持 `--page settings/display` 与后缀 `+formats-empty`
    （`settings/display+formats-empty`、`gallery+formats-empty` 已入 `common::PAGES` 冒烟）；
    `tests/display_filter.rs` 2 条行为测试（设置勾选→树过滤/空态提示/回流设置、宫格过滤/空选引导）；
    `workspace::filter` 5 条单测；config 3 条测试；既有 `layout::clicking_a_workspace_folds_the_other`
    的空目录子项改为 `.md` 文件（空目录现按规则隐藏）。
  - 证据：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
    `cargo test --workspace --locked` 全通过；Git Bash `check-size` / `check-secrets` 通过；
    亮/暗 shot 自查（`tmp/shots/q156-*.png`：设置页显示默认/全不选/暗色、宫格过滤/全不选、
    文档+侧栏空态）。
  - 文档：方案 [q-156-section-display-filter.md](docs/design/plans/q-156-section-display-filter.md)（§11 实施记录）·
    roadmap §1.1（Q-156 进行中待验收）/ §4 / §3.1 / §3.3 · `docs/design/ui/pages.md` 设置页行 ·
    `docs/architecture/02-app-modules.md` · `CHANGELOG.md`。

## 下一步（新会话从这里开工）

1. **等所有者实机验收 Q-156**（打开设置→显示→取消/勾选 .md，观察资料库树与宫格；新建文件夹例外；
   全不选 → 侧栏/宫格「去设置勾选」引导；点击回设置）。
2. Phase-8 剩余（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 悬挂项：图片覆盖精修另行开版；权限门禁/只读模式与设置页只读｜读写选择顺延至知识库阶段
   （见 Q-156 §6）；多格式查看与显示（`.txt`/图片/PDF）触发条件见 roadmap §3.1；Q-098 CI/更新通道等外部条件。
4. 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。

## 未决问题 / 已知边界

- Q-156 已知边界：当前扫描仍只收 Markdown，取消 `.md` = 资料库/树全隐；一级文件夹（资料库）子树无匹配文档
  且非例外时同普通目录隐藏（设置页「资料库」区仍可移除；若所有者要始终显示，加入例外即可）。
- 安装器运行需 UAC；不静默改系统默认 `.md` 程序；外部单文档不进资料库、只写 `config.recent`。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感、阅读固定像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
- Q-156 未写 ADR：可逆小功能（新增配置字段按默认补齐、不改协议/依赖），未达 ADR 立项门槛；决策记 roadmap §4。

## 关键提醒（坑/规范变更/易错点）

- **Q-156（改显示过滤/list 必读）**：
  - 读侧栏/宫格数据前必须先 `workspace::filter::ensure_visible(app)`（会重算 `app.visibility.visible`）；
    `entries_for`/模型读取本身不 ensure。`Visibility` key：`scan_epoch`、`formats`、`keep_dirs`、
    locators（`gallery_stack.last()` + `document_path.parent()`）。
  - 会令可见树失效的事件：扫描落地（`scan_epoch += 1`）、勾选变更（`scan_epoch += 1`，同时重算宫格卡/
    纸源/预取缓存；缩略内容缓存不必清）、新建目录（`keep_new_dir`）、当前定位目录变化（自动在 key 中）、
    `remove_workspace`（手动 `scan_epoch += 1`）。
  - `formats` 为空返回空树；提示由 `formats.is_empty()` 在 UI 层分派（侧栏 `LibraryFormatEmpty` 行、
    宫格空态按钮），不是在 `filter_outcome` 里保留例外。
  - 配置枚举宽容：`ContentFormat` 自身严格反序列化（未知值报错），由 `lenient_formats` 在数组层过滤未知值；
    空数组必须保持为空（否则全不选无法持久）。
  - 当前扫描只收 Markdown；新增格式时同步 `workspace::scan`、`filter::format_of`、`ContentFormat::AVAILABLE`、
    显示名/卡片/打开链路；新格式默认不自动勾进已有配置。
  - `settings` 组体量最大（12 文件 / 3,727 行）；`app.rs` 598/600、`tree.rs` 584/600、`boot.rs` 575/600，
    再加内容前先拆/精炼；`docs/architecture/02-app-modules.md` 300/300 行（加行必须同步压行）。
- **Q-155（已验收但仍有效）**：
  - 外部单文件入口只走 `boot::apply_startup` 文件分支与 `single_instance::poll_incoming` 的
    `App::open_external_file`；不要放回通用 `switch_to`。
  - 安装包重建：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`（路径见 `local/paths.md`）。
- **Q-154 图片管线**：`Raster.size` 是原图尺寸、`bitmap.size()` 存储像素；内存统计 `ImageContent::bytes()`；
  `ImageCache` 键含 `max_px`；后台 worker 只回传 `DecodedImage`（Send，无 Rc）；lightbox 高清只认本地路径。
- **历轮坑**：cpui 隐式 ID（P-032）——条件兄弟元素改后续 ID，占位容器/浮层始终声明；换文档
  `set_scroll_offset(0)`；`aimio-md` 树深上限 256；宽容枚举统一 `aimio-config/src/lenient.rs`；
  选区翻译快照语义；缩略前缀 64 KiB；ThumbStore `MAX_DOCS=128`/12 MiB；离屏截图 `--example shot -- --page ...`
  （新页/后缀需在 `boot::offscreen` 识别）；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
- 源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `bash scripts/check-size` / `check-secrets`（pwsh 里 `bash` 会落到 WSL，须用 Git 的
  `...\Git\bin\bash.exe`）。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行，
  推送/发布/改设置须所有者明确要求。
- 本机启动脚本在桌面 `Start-Aimio-Dev.bat`：会 `cargo build -p aimio` 再启动；运行中的 `aimio-md.exe`
  会锁住二进制，重启前须先关窗口与脚本窗口。

# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-157 bug：顶栏左上移除重复的「添加文件夹」按钮——修复完成，待所有者实机验收**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- Q-155（2026-12-18 已验收）、**Q-156（2026-12-18 已验收）**：Q-156 设置页「显示」分区 + 资料库显示格式筛选，
  所有者实机验收通过（"完美通过"）；实现细节见方案 §11 与提交 `4a0a53f`：
  - 设置页 `Section::Display`（`settings/settings_display.rs`）按功能类卡片；本轮「资料库」卡多选
    `.md 文档（含 .markdown）`（默认勾选，来自 `ContentFormat::AVAILABLE`），全不选提示；勾选变更写
    `config.display.library.formats` 并 `scan_epoch += 1`。
  - 配置 `aimio-config/src/display.rs` + `Config.display`：缺字段默认 `[md]`、未知格式跳过、空数组保持
    全不选、非数组回默认；不升 `FORMAT_VERSION`。
  - 过滤 `aimio-app/src/workspace/filter.rs` + `App::visibility`：`ensure_visible` 缓存（key：`scan_epoch` +
    formats + keep_dirs + locators）→ `visible`；文件只留所选格式，目录递归剪枝，新建目录（`keep_new_dir`）
    与当前目录及祖先例外；空 selection 空树。侧栏 `RowKind::LibraryFormatEmpty`、宫格空态按钮引导去设置；
    宫格纸源/缩略预取/快照同源；`remove_workspace` 提升 `scan_epoch`。
  - 自检：`cargo fmt` / `clippy -D warnings` / `cargo test --workspace --locked` / `check-size` /
    `check-secrets` 通过；`tests/display_filter.rs` 2 条行为测试 + `workspace::filter` 5 条单测 + config 3 条；
    `smoke_pages` 三新页；亮暗 shot 已自查（`tmp/shots/q156-*.png`）。
  - 验收备注（所有者）：当前一个格式直接勾选可接受；**未来多格式后格式选择器应改为按钮 + 弹窗面板，
    面板内按「文档类 / 图片类 / 代码类」三类分组列表勾选**（已记 roadmap §3.1 backlog，方案 §6/§11）。
  - 安装版（2026-12-18 验收后按新规则主动构建）：`dist/aimio-md-0.1.0-setup.exe`（6,662,322 字节；
    `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`；版本资源 0.1.0，未升版）。
- **Q-157（2026-12-18 修复完成，待所有者实机验收）**：文档阅读页顶栏左上重复显示「添加文件夹」图标
  （侧栏展开/收起都在）；入口已在侧栏「资料库」行尾 `+`。修复：`title_bar.rs` 删除 `shows_add` 与顶栏
  添加文件夹按钮，`left_actions` 只留侧栏开关；侧栏收起时顶栏左侧内边距 `pad` 80 → 52；快捷键
  Ctrl+Shift+O（`add_folder`）与资料库行尾 `+` 保留。新测 `tests/title_bar_actions.rs`（文档页展开/收起
  侧栏均只剩 1 个左侧按钮）；亮色 shot 自查 `tmp/shots/q157-doc-topbar.png`；`cargo fmt` / `clippy -D warnings` /
  `cargo test --workspace --locked` / `check-size` / `check-secrets` 通过；`pages.md`、`glossary.md`、
  `specs/phase-8/00-sidebar-sections.md` 入口矩阵同步。验收通过后按规则主动构建安装版（默认仍 0.1.0）。

## 下一步（新会话从这里开工）

1. **等所有者实机验收 Q-157**：打开文档阅读页，顶栏左上应只剩侧栏开关；按 Ctrl+] 收起侧栏也不出现
   添加文件夹；添加文件夹只走资料库分组行尾 `+`（或快捷键 Ctrl+Shift+O）。验收通过后按规则主动构建
   安装版（仍 0.1.0）并移入 roadmap 已完成表。**新规则**：功能/优化/修复经所有者验收合格后，
   **主动构建安装版**（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`）；
   无特别要求**默认不升级版本号**，升版本号须所有者明确通知（见 AGENTS.md 授权边界 / standards/05 §3）。
2. Phase-8 剩余（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 悬挂项：图片覆盖精修另行开版；权限门禁/只读模式与设置页只读｜读写选择顺延至知识库阶段
   （见 Q-156 §6）；多格式查看与显示（`.txt`/图片/PDF）触发条件见 roadmap §3.1；**多格式落地时同时做
   「显示格式选择器弹窗分类列表」backlog**；Q-098 CI/更新通道等外部条件。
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
- **Q-157（顶栏动作）**：顶栏左上固定动作只允许侧栏开关（`title_bar::left_actions`）；「添加文件夹」入口
  只在资料库分组行尾 `+`（`sidebar/tree.rs`）与快捷键 Ctrl+Shift+O，不要再挪回顶栏；`title_bar::bar`
  左侧内边距 = 侧栏展开 10 / 收起 52。`toolbar_button` 仍供宫格动作与其它顶栏按钮使用。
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
  推送/发布/改设置须所有者明确要求；**验收合格后主动构建安装版**（默认不升版本号，升版须所有者通知；
  命令见 AGENTS.md 授权边界）。
- 本机启动脚本在桌面 `Start-Aimio-Dev.bat`：会 `cargo build -p aimio` 再启动；运行中的 `aimio-md.exe`
  会锁住二进制，重启前须先关窗口与脚本窗口。

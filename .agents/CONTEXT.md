# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-156 设置页「显示」分区 + 按功能类显示格式筛选——方案已定稿，未实现**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- Q-155（2026-12-18 已验收）：首个可安装版本、`.md` 关联、外部单文档收起侧栏；同前轮记录。
- **本轮（2026-12-18）只落文档，无代码改动**：Q-156 方案定稿
  [docs/design/plans/q-156-section-display-filter.md](docs/design/plans/q-156-section-display-filter.md)；
  roadmap 已登记 §1.1（Q-156 未开始）、§4 决策日志、§3.1（多格式查看 backlog 触发）、§3.3（权限顺延行补设置项归属）。
  - 所有者 4 项确认：① 设置页**新增独立分区「显示」**，按功能类分卡片（本轮资料库一张卡，未来知识库/仓库管理等各自卡片）；
    ② **本轮只做显示格式筛选**，只读/读写选择与门禁留到知识库阶段（方案 §6 记录设计）；
    ③ 资料库文件树与宫格只显示勾选格式（当前仅 `.md 文档`，默认勾选；涵盖 `.md/.markdown`），
    目录递归剪枝、不含所选格式文档的目录隐藏，**新建目录与当前目录（及祖先链）例外**；
    ④ **允许全不选**，侧栏/宫格显示空态提示 + 去设置「显示」分区的引导。
  - 方案要点：`aimio-config` 增 `ContentFormat::{Md}` / `SectionDisplay { formats }` / `DisplaySettings { library }`
    挂在 `Config.display`（`serde(default)`，缺字段默认 `[Md]`，未知格式宽容跳过，空数组保持空，**不升 FORMAT_VERSION**）；
    app 新增 `workspace/filter.rs` 纯函数 `format_of` / `filter_tree`（例外判据 `keep.iter().any(|k| k.starts_with(dir))`）；
    `App` 可见树缓存（key：`scan_epoch` + 格式集合 + 例外 + 当前定位目录），扫描落地/勾选变更（并 `scan_epoch += 1`）/
    新建目录/进出目录时失效；侧栏 `model`、宫格 `entries_for`/`entries_under`/`folder_docs_from_walk`/`rebuild`/`snapshot`
    统一读可见树；文件夹卡 `child_count` 与纸源按过滤后口径；设置页新增 `Section::Display`（导航置于外观之后，
    `group_label`+`card`+`ui.checkbox`，全不选提示；中英 `.ftl` `settings-display*`）；`--page display` 供 shot。
    实施拆分 W0 配置/格式 → W1 过滤与视图 → W2 设置页分区 → W3 自测收尾（方案 §7）。
  - 门禁：`check-size` 通过（2 项既有本地提醒：briefs/tmp 超软上限）、`check-secrets` 通过（未跑构建类门禁——无代码改动）。

## 下一步（新会话从这里开工）

1. **Q-156 开工**：按方案 §7 W0→W3 实现；文档先行已就绪，可直接改配置层与过滤纯逻辑（新增单测）。
2. Phase-8 剩余（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 悬挂项：图片覆盖精修另行开版；权限门禁/只读模式顺延至知识库阶段（含设置页只读｜读写分段选择，见 Q-156 §6）；
   Q-098 CI/更新通道等外部条件；其余见 roadmap §3.3。
4. 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。
5. 已知边界（roadmap §3.1）：远程图/data URL 后台解码、非本地/动图 lightbox 高清补解码、GIF lightbox 高清。

## 未决问题 / 已知边界

- Q-156 待实现，方案中未定的小项（实现时按方案默认值即可）：一级文件夹（资料库）子树叶空且非例外时同普通目录隐藏
  （设置页「资料库」区仍可管理；若所有者要始终显示，加入例外即可）。
- 安装器运行需 UAC（Q-155 已由所有者实机安装通过）；重建 ISCC 路径见 `local/paths.md`。
- 不静默改系统默认 `.md` 程序；外部单文档不进资料库，只写 `config.recent`。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感、阅读固定像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
- Q-156 未写 ADR：可逆小功能（新增配置字段按默认补齐、不改协议/依赖），未达 ADR 立项门槛；决策记 roadmap §4。

## 关键提醒（坑/规范变更/易错点）

- **Q-156（即将动工的约束）**：
  - 扫描仍只收 Markdown；设置里只列已开放格式（当前仅 `.md`），新格式**默认不自动勾选已有配置**。
  - 显示过滤只作用于资料库浏览（树/宫格/卡片/快照）；文档打开、最近打开、链接跳转不过滤。
  - 可见树失效点：扫描落地、勾选变更（需 `scan_epoch += 1` 让宫格卡/纸源/预取缓存重建；缩略内容缓存不必清）、
    新建目录、当前定位目录变化；行为测试要覆盖。
  - `Config` 新增字段沿用 `#[serde(default)]` 默认补齐、不升版本；枚举宽容读取参考 `lenient.rs`，
    但 `formats: Vec<...>` 要逐项跳过未知值（空数组保持空，不能回落默认，否则全不选无法持久）。
  - 权限选择/门禁不在本轮；不要加没有消费者的权限配置字段或假控件（Phase-8 §7 口径）。
- **Q-155（已验收但仍有效）**：
  - 外部单文件入口只走 `boot::apply_startup` 文件分支与 `single_instance::poll_incoming` 的
    `App::open_external_file`；不要放回通用 `switch_to`。`poll_incoming` 由 `boot::apply_startup` 每帧调用。
  - 安装包重建：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`（路径见 `local/paths.md`）。
- **Q-154 图片管线**：`Raster.size` 是原图尺寸、`bitmap.size()` 存储像素；内存统计 `ImageContent::bytes()`；
  `ImageCache` 键含 `max_px`；后台 worker 只回传 `DecodedImage`（Send，无 Rc）；lightbox 高清只认本地路径。
- **历轮坑**：cpui 隐式 ID（P-032）——条件兄弟元素改后续 ID，占位容器/浮层始终声明；换文档
  `set_scroll_offset(0)`；`aimio-md` 树深上限 256；宽容枚举统一 `aimio-config/src/lenient.rs`；
  选区翻译快照语义；`app.rs` 600 行贴线；宫格退避 `gallery_idle_rebuilds`；缩略前缀 64 KiB；
  ThumbStore `MAX_DOCS=128`/12 MiB；离屏截图 `--example shot -- --page gallery ...`（`--page` 新增页需在
  `boot.rs` 识别）；配置 v7；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
- 源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `bash scripts/check-size` / `check-secrets`（pwsh 里 `bash` 会落到 WSL，须用 Git 的
  `...\Git\bin\bash.exe`）。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行，
  推送/发布/改设置须所有者明确要求。
- 本机启动脚本在桌面 `Start-Aimio-Dev.bat`：会 `cargo build -p aimio` 再启动；运行中的 `aimio-md.exe`
  会锁住二进制，重启前须先关窗口与脚本窗口。

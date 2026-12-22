# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Q-189 实现（设置页进出场接入页面转场 + 左导航宽度快照）+ 术语表对齐** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- 安装版：上一轮重建的 `dist\aimio-md-0.1.0-setup.exe`（7,259,401 B）；本轮尚未重建。
- Q-186~Q-188 所有者已验收通过（根视图 / 联动分档 / 定位到侧栏）。
- **Q-189 实现完成，实机验收反馈的快照取样问题已修正，待所有者复验**：方案与实现记录
  [q-189-settings-motion-and-nav-width.md](docs/design/plans/q-189-settings-motion-and-nav-width.md)。
  已按所有者口径接入 **页面转场**（`gallery/transition.rs`，非 Presence、非自造状态机），
  左导航宽度取进入时主侧栏宽度快照。
- 本轮改动在 `main` 提交（实现 + 反馈修正 + 测试 + 文档），未推送；验收通过后按根 AGENTS 授权主动重建安装版。

## 本轮实现（Q-189）

- **术语**：`docs/glossary.md` 已登记「页面转场」（口语「进出场动效 / 进入与返回动效」）、
  「页面快照」、「出现/消失状态机」；沟通统一用「页面转场」。
- **宽度快照**：`App::settings_nav_width`（初值 280）；`open_settings()` 真正从未进设置页进入时取
  `clamp_width(sidebar_width)`；设置页期间 `settings::render` 左导航外/内层宽、返回入口宽
  （快照宽 - 28）、`settings_nav_visible` 显示阈值全部只读快照；退出不写回；删除
  `SETTINGS_NAV_WIDTH` 固定 token；默认 280→252 保持既有断言。
- **接入页面转场**：
  - `snapshot::view_key` 增加 Settings → `"settings"`；`can_capture` 维持 false（设置页不做快照）。
  - `transition::arm_now` 统一武装；`snapshot::{toggle,open,close}_settings_with_transition`
    在切换 `main_view` 前捕获旧画面/武装，导航后 `start`；覆盖侧栏底部设置行、返回入口、
    宫格空态引导、树 FormatEmpty、Settings 快捷键；`reduce_motion` 直接切页且不捕获快照；
    启动路径 `boot::offscreen("settings")`/`open_settings` 直接调用不播转场。
  - 进入 `Dir::Enter`：旧页可快照（主页/资料库根/宫格/列表）→ `Target::Live` 旧画面淡出；
    文档→实时设置页 `live_content_opacity` 淡入。返回 `Dir::Exit`：返回页可快照→
    `Target::Snapshot` 新画面进场；返回文档→`Target::Live` 实时内容淡入。
  - 移除 `app::ui` 的 Settings `cancel_all`、`title_bar::root` 的 Settings `render_over` 跳过；
    `main_column` Settings 早返回。
- **渲染分层（`title_bar.rs::root`）**：设置页作为满窗绝对覆盖层（left/top 0，w/h 满窗，
  脱离侧栏占位）；实时淡入外层铺不透明主题底色防暗色首帧白闪；`sidebar` 出现/消失状态机只看
  `sidebar_visible(width)`，不再乘 `main_view != Settings`，Settings 期间不渲染占位/主侧栏面板
  但保持状态，返回后主侧栏在原位；消除旧占位联动侧滑。绘制顺序：底层壳 → 设置页覆盖层 →
  `render_over`（Settings 也画）→ 主侧栏浮层（非 Settings）→ `left_actions` → 根层覆盖物。
- **入口统一**：`workspace/section.rs` 删除 `toggle_settings`，保留 `open_settings`/`close_settings`
  逻辑状态；调用点改用 snapshot helper。`main_view` 逻辑立即切换，转场只影响呈现。
- **实机反馈修正（快照取样按当前页面）**：列表模式从设置页返回/列表内进退误播宫格卡片快照。
  根因：`capture_state` 的 `LibraryRoots` 分支写死 `roots_cards` + `list:false`（Q-187 遗留），
  未看当前视图模式。现 `data::snapshot_state` 同时覆盖根视图与工作区：`is_list` 决定取
  `roots_rows`/`rows_for`（列表）或 `roots_entries`/`entries_for`（宫格），排序取 `roots_sort`/
  `sort_spec`；`capture_state` 两分支共用。宫格快照补当前滚动窗口：取可见首行起
  `scroll_off`，`render_grid` 按绝对行位+视口裁剪（原固定 0 跳回顶部）。文档/设置页仍不拍快照，
  走 Live/Snapshot 降级。

## 测试与证据

- 新增 `crates/aimio-app/src/gallery/settings_transition_tests.rs`（`snapshot.rs` 内 test module）：
  主页↔设置 Enter/Live(old Some) 与 Exit/Snapshot(new 进场)、文档↔设置 Live 双向淡入、
  快速反向取消旧转场、宽度快照 420→392 会话内冻结/再进入 320→292、侧栏关闭隐藏导航且返回入口
  保留、`reduce_motion` 直切、暗色首帧无白闪；快照取样回归：
  `snapshot_state_follows_current_surface_and_grid_or_list_view`、
  `grid_snapshot_carries_current_scroll_window`、
  `list_page_snapshots_stay_list_for_workspace_and_roots`（根视图/工作区列表往返设置页位图对比）。
- 既有 `sidebar_standard`（默认 252 标准）、`display_filter`（空态引导与返回）、layout 转场/
  roots/list 测试、全仓测试通过（当前 323 个 app lib 测试）。
- 门禁已跑：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`、`check-size`、`check-secrets`。全仓测试曾出现一次既有
  `layout::translation_refills_translated_text` 并行超时，单跑与全量复跑均通过。
- 未跑安装版构建（待所有者实机验收后按授权主动构建）。

## 已确认口径（红线，不重议）

- **页面转场**：所有者口语「进出场动效 / 进入与返回动效」= `gallery/transition.rs`（Enter 360 /
  Exit 340 / Switch 280ms，`Target::Live/Snapshot`，`reduce_motion` 直切）；「出现/消失状态机」
  （`Presence`）只管侧栏、目录面板、设置导航这类控件收展，不是页面切换。
- **Q-189**：设置页进出接页面转场，不自造状态机/时长/缓动；设置页导航宽 = 进入时主侧栏宽快照
  （240..=800，会话内不变，退出不写配置）；设置页不做位图快照；移除旧占位联动侧滑；不新增
  动效状态字段；不改 `third_party/cpui`、不加依赖、不升版本号、不推送。
- **ADR-0018**：右栏→侧栏联动按 `library_expanded` 分档；定位 = 显式菜单手风琴聚焦；资料库根视图 =
  工作区文件夹卡片；根视图/列表/排序/缩略复用原管线。
- **ADR-0016**：UI 层零纯逻辑；纯逻辑归各后端 crate 公开入口，`aimio-app` 只留 UI/适配/编排。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`。
- 原文仅「保存」写回；Winc(GPL) 只读不抄；文档中文、代码/commit message 英文；密钥与个人路径不入仓库
  （唯一例外 `local/`）；`briefs/` 所有者自管；看板不记流水账（细节归 CHANGELOG/design/CONTEXT/git）。

## 下一步（按优先级）

1. **所有者复验 Q-189（含快照修正）**：宫格/列表/资料库根视图列表进入设置再返回、列表内进退目录
   应播放当前页面形态（列表或宫格）且保留滚动位置；再验收左导航等宽、返回入口宽度、文档↔设置、
   窄窗/减少动效/快速往返；有问题先改 UI/设计再改码。
2. 验收通过后重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`
   → `dist\aimio-md-0.1.0-setup.exe`，0.1.0 不升），再由所有者安排后续。
3. backlog 候选：Phase-8 剩余（布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）、表格/瀑布流、
  roundtrip 长尾、`thumbnail_image_area…` 偶发失败、长函数拆分、设置改独立窗口（须先批准+ADR）。
4. 暂缓变体：定位到侧栏时目标自身也不展开（所有者暂缓，需要时再排期）。

## 关键证据 / 注意

- Q-189 根因备忘：旧侧滑来自 `title_bar::root` 的 `placeholder = sidebar_width *
  presence("sidebar").share` 与 `main_column` 排布，进入 Settings 时 sidebar 判定翻 false；
  现已用 Settings 满窗覆盖层 + 页面转场替代。
- 页面转场快照边界：主页/资料库根/宫格/列表可离屏快照（根视图与工作区按当前宫格/列表与滚动窗口
  取样）；文档与设置页不可快照，走 Live 实时淡入或返回页 Snapshot 进场；主页快照不携带滚动位置。
- 本轮修改文件（反馈修正）：`gallery/data.rs`、`gallery/grid.rs`、`gallery/snapshot.rs`、
  `gallery/settings_transition_tests.rs`；文档 `q-189` 方案 §7、`CHANGELOG.md`、roadmap、本文件。
- 本轮修改文件（Q-189 主体）：`app.rs`、`app_init.rs`、`workspace/section.rs`、`ui/tokens.rs`、
  `settings/mod.rs`、`gallery/snapshot.rs`、`gallery/transition.rs`、`shell/title_bar.rs`、
  调用点 `workspace/sidebar/mod.rs`、`workspace/sidebar/tree.rs`、`gallery/mod.rs`、
  `shell/shortcuts.rs`；新增测试 `gallery/settings_transition_tests.rs`。
- 本轮修改文件（文档）：`docs/glossary.md`、`docs/design/plans/q-189-settings-motion-and-nav-width.md`、
  `docs/design/roadmap/00-roadmap.md`、`docs/design/ui/pages.md`、`CHANGELOG.md`、本文件。

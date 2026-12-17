# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-148 高亮内嵌加粗与粗体字面清晰度**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；**Q-143 / Q-146 / Q-147 已所有者实机
  验收关行**；**Q-142 缩略图运行时仍待所有者实机复验**（ArcMD README 正文显示/打开卡顿/列表比例）。
- **Q-148 已实施，待所有者实机目测**（2026-12-17；AI 自检 passed）：
  - 高亮内嵌样式：`aimio-md` `split_highlights` 改为容器级扫描，`==` 标记可跨兄弟行内节点
    （`==**高亮里的 加粗**==` 正确成 Highlight[Strong[Text]]；斜体/行内代码/链接同样保留）；
    未配对/转义/空内容/跨行保持普通文本；原文偏移切片不变。
  - 粗体清晰度：`TYPOGRAPHY.bold_weight` 600→700（callout 标题同用），命中系统真实 Bold 字面，
    消除 cpui 请求 600 无档位时合成描边导致的发虚（P-034）。
  - 测试：`aimio-md` `parse::highlight_keeps_nested_inline_markup`；规格测试断言改 700；
    spec phase-6 §2.3、visual-baseline 已更新；离屏 `shot` 自查 `排版语法演示.md` 亮主题。
- **Q-147 已落地并所有者实机验收通过**（2026-12-17，roadmap 关行）：列表标记对齐 ArcMD（自绘
  实心圆/空心圆/方块 + 有序十进制/小写字母/罗马数字 + 24z 缩进 + 首行顶对齐）；详见 CHANGELOG。
- **Q-146 已落地并所有者实机验收通过**（2026-12-17，roadmap 关行）：页面切换转场覆盖主页/资料库、
  侧栏点击、最近打开、文档/宫格面包屑回退；方案
  [plans/q-146-page-transitions.md](../docs/design/plans/q-146-page-transitions.md)。
- **Q-145 已实施**（2026-12-17；AI 自检 passed；**所有者已确认实机流畅暂无问题**）：
  `gallery/thumb/prefetch.rs` 状态驱动预取；`ThumbStore` 条数 128 / 字节 12 MiB / 文档空闲 5 min /
  全局空闲 10 min 清辅助渲染缓存。**后期待办：内存缓存管理机制效果验证**（TTL/字节上限/辅助缓存
  释放后实机内存回落）——所有者 2026-12-17 明确需 AI 后期做测试验证，未给排期（记录于 roadmap
  Q-145 行与本节）。方案 [plans/q-145-gallery-thumb-prefetch.md](../docs/design/plans/q-145-gallery-thumb-prefetch.md)。
- **Phase-8 进行中 · 功能方向已通过**（2026-12-17 所有者实机确认功能与方向通过；AI 自检 passed）：
  侧栏「主页/资料库」分组 + 自研虚拟行 + 主页简单页 + 资料库概览占位 + 分组↔右栏绑定；
  2026-12-17 侧栏 UI 精修/目录树细化/分组交互/设置启动项已落地（待所有者实机验收）。
  **布局与页面 UI 仍需精修，由所有者后续安排**（pages.md 相关行保持 L1，未代判 L2；不做未经安排
  的顺手精修）。**所有者裁决：只读模式、权限门禁、导出译文限制暂不生效，延后到知识库阶段**；
  主页收藏后续细调。
- **Q-144 AI 自测体系已落地**：standards/07 §6 自测义务 + §7 配方；`tests/common` 工具箱；离屏页亮暗
  冒烟矩阵；IME/快捷键/文件对话框打桩；perf p95≤16.7ms；`cargo xtask selfcheck [--perf] [--shots]`。
- 无失败门禁（`cargo test --workspace --locked` 36 个测试目标全过）。

## 上轮完成了什么（3~5 条）

- Q-148：`aimio-md/src/node.rs` 重写高亮拆分为 Atom 流 + 跨兄弟节点配对（保留内嵌行内节点与原文
  偏移）；`preview/typography.rs` `bold_weight` 600→700；`preview/callout.rs` 标题用
  `colors.typo.bold_weight`；`tests/parse.rs` 新增 `highlight_keeps_nested_inline_markup`。
- Q-148 文档：roadmap Q-148 行 + Q-147 关行、spec phase-6 §2.3、visual-baseline、CHANGELOG、
  pitfall P-034、本卡。
- Q-148 门禁：`cargo fmt`、`clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（36 目标全过）、`check-size`、`check-secrets`。

## 下一步（下会话从这里开工）

1. **Q-148 实机目测**：所有者看验收用「排版语法演示.md」的 `==**高亮里的 加粗**==` 与粗体/Callout
   标题观感（亮暗主题）；通过后 roadmap 关行。若还有字重/高亮圆角细节偏差按反馈微调。
2. **Q-145**：流畅性已确认；**后期做内存缓存效果验证**（TTL/字节上限/辅助缓存释放后实机内存回落）
   并补验收记录。
3. **UI 精修轮**：按所有者逐项反馈调主页/概览等布局与视觉并走 standards/10 所有者目测；行为改动按
   standards/07 §6 补测。侧栏后续动视觉一律复用 `tokens::NAV_*` / `nav_fill` / `nav_icon_slot` 与
   `components::nav_action_row`，别再加回 `row_fills` / `RADIUS_ITEM` 或 `.scrollbar_gutter()`。
4. Phase-8 W4 欠项：侧栏键盘/焦点/无障碍、50k 侧栏性能场景、阶段报告
   `docs/design/specs/phase-8/report.md`；Q-142 复验仍悬挂。
5. 后续分组/权限：知识库阶段一并启权限门禁/只读/导出限制；主页收藏、概览数据源、我的项目/其它仓库、
   自定义分组（另立 ADR/配置升版）。
6. 测试体系可选后续：存量测试逐步迁 `common`；金图默认不启（需 ADR）。
   债务：`briefs/` 100、`tmp/` 超限（本地目录，非阻断）；layout.rs 偶发 flake 备忘。

## 未决问题

- Q-148 实机目测；Q-145 内存缓存效果验证（后期待办）；Q-142 复验。
- Phase-8 布局/页面 UI 精修清单待所有者安排（功能方向通过）；主页收藏形态；资料库概览数据源（延后）。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **自测入口**：行为/UI 改动先看 standards/07 §6 义务与 §7 配方；`cargo xtask selfcheck [--perf] [--shots]`
  一键收口；新离屏页登记 `tests/common::PAGES` 自动进亮暗冒烟。
- **Q-148 高亮/粗体**：`split_highlights` 是容器级 Atom 扫描（Text 区间 + `==` 标记 + 不透明 Node），
  非 `Text`/非原文一致节点整体保留；新增行内样式不会自动被高亮穿透，如需要保持标记位于 Text 兄弟。
  文档粗体用 700（真实 Bold）；别改回 600，cpui 会合成描边发虚（P-034）；UI 字重仍守 400 规则。
- **Q-147 列表渲染**：标记列宽 = `ListSpec.indent`（24z），嵌套靠内容列自然累积，勿再加
  `pl(indent*depth)`；列表项行必须 `.items_start()`（`ui.row()` 默认垂直居中，P-033）；层级取
  `colors.list_depth`，子块用 `item_style.list_depth = level + 1`；有序长序号用固定列 + 内部文本
  `.absolute().right(6z).top(0)`（别用 `min_w`/`w_fill` 会推正文列或折行）；颜色 `colors.marker`。
- **离屏快捷键**：`Harness::with(offscreen(...))` 不会装应用 keymap；走 `common::open` 或手动
  `harness.ctx.set_keymap(aimio_app::default_keymap())`（P-031）。
- **自检图**：`--shots` 输出到 `tmp/shots/selfcheck/`；金图门禁默认不启（standards/10 §5）。
- **Q-146 转场**：`render_over` 调用必须在 `title_bar::root` 的固定定位容器里始终声明、条件放内部
  （P-032）；`render_over` 主区底色只在 `target == Target::Snapshot` 时画；文档正文不做快照；
  `snapshot::capture` 对 `!can_capture(app)` 提前返回 None；`view_key` 失配时 `cancel_snapshot`；
  仅 Settings 时 `cancel_all`。集成测试用 `TRANSITION_LOCK` + 像素探针/树元素存在性。
- **Q-145 缩略预取/释放**：触发在 `thumb/prefetch::poll`（由 `rebuild::poll_rebuild(app, ui)` 帧首调用）；
  预取状态挂在 `ThumbStore.prefetch`（勿往顶到 600 行的 `app.rs` 加字段）；后台禁 tokio；释放后
  `seen_library`/`seen_workspace` 不复位，别在淘汰后自动重扫；`ThumbStore` 字段用 `total_bytes`、
  测试用 `aux_cleared()`；`doc_bytes = source.len()*2 + 2048`。
- **Phase-8 侧栏**：`ui.list` 虚拟列表默认行高就是 `theme.row_height`（不要再 `.row_height(30)` 二次
  缩放）；行用 `canvas(...).aria_role(TreeItem).aria_label(label)` 保测试/无障碍名称；滚动条槽用
  `.scrollbar_gutter()`；右键菜单挂在行 canvas response 上（内层使用 `sidebar_row::menu_items`）；
  资料库头点击区分：左侧本地 x≤20 走箭头折叠（只改 `library_expanded`），右侧 36px 走 `+` 添加文件夹，
  中部进概览。
- **离屏自检**：`offscreen("home"|"library-overview", ...)` 必须 `Startup::Empty` 防启动策略自动打开
  最近文档覆盖分组表面；`home` 的 `--path` 会塞一条 `config.recent` 样本。
- **右栏表面**：`App.active_surface()` 优先级 Settings > Home > LibraryOverview > LibraryContent；
  `open_document` 入口先 `enter_library_content()`；`render_over` 已放宽到除 Settings 外所有表面；
  仅 `ActiveSurface::Settings` 时 `transition::cancel_all`。
- **设置页返回**：`open_settings()` 存 `settings_return`，侧栏底部设置/快捷键/返回都走
  `toggle_settings/close_settings`，别再直接写 `main_view = Document`。
- **权限/只读延后**：本轮不做门禁、不限制编辑/导出；别按旧设计稿 §2.6/§6.4 提前接只读。
- **配置 v7**：`FORMAT_VERSION = 7`；新增 `favorites`/分组配置等需另行设计是否升版。**改文案只改
  `.ftl`**，改完跑 `cargo test -p aimio-i18n`。
- **缓存/体量/分层**：新缓存挂显式 App 状态；源文件 600 行上限（`typography.rs` 553、`md_view.rs` 557、
  `document_theme.rs` 565、`app.rs` 596、`tree.rs` 562，接近上限先拆）；设计稿 ≤500 行/篇、账本
  ≤300 行/篇；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回，导出有守卫。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`（Git Bash 执行）。

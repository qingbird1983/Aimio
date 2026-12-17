# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-150 脚注引用与定义行精修**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；**Q-143 / Q-146 / Q-147 / Q-148 /
  Q-149 已所有者实机验收关行**；**Q-142 缩略图运行时仍待所有者实机复验**（ArcMD README 正文
  显示/打开卡顿/列表比例）。
- **Q-150 已实施，待所有者实机目测**（2026-12-17；AI 自检 passed）：
  - 正文脚注引用不再用 Unicode 上标字符（字体自带字形极小≈6px）；改普通数字 0.72em +
    基线上移 0.35em（`TextRun::font_scale` / `baseline_shift`），沿用 `link` 色与点击跳转；
    `superscript()` 仅保留给行内公式源码层（`math/inline_source.rs`）。
  - 脚注定义行按 ArcMD 口径：左侧 36z 标记列在同一行显示 `编号 ↩…`（12z、`link` 色，每个引用
    仍各一个可点 `↩` 回链），正文在其右侧起排（`ui.row().items_start()`），修复旧版编号被行垂直
    居中错位/回链另起一行的问题。
  - 测试：`tests/w4_content.rs` 更新脚注引用名 `1`、定义 marker 与正文首行同行断言 + 多处回链
    往返跳转；spec phase-6 §2.3 / 04-w4-details、visual-baseline 已更新。
- **Q-149 已落地并所有者实机验收通过**（2026-12-17，roadmap 关行）：任务框 16z/圆角 4z，
  未完成 `stroke_path` 细边，已完成 `link` 浅蓝实心 + 白对勾（P-035）。
- **Q-148 已落地并所有者实机验收通过**（2026-12-17）：高亮内嵌加粗/斜体/代码等行内样式
  （`aimio-md` 容器级 `==` 配对）；文档粗体 700 命中真实 Bold 字面（P-034）。
- **Q-147 已落地并所有者实机验收通过**（2026-12-17）：列表标记对齐 ArcMD（自绘圆/空心圆/方块 +
  有序十进制/小写字母/罗马数字 + 24z 缩进 + 首行顶对齐，P-033）。
- **Q-146 已落地并所有者实机验收通过**（2026-12-17）：页面切换转场覆盖主页/资料库、侧栏点击、
  最近打开、文档/宫格面包屑回退；方案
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

- Q-150：`preview/md_inline.rs` 脚注引用改普通数字 0.72em 上标偏移；`preview/footnote.rs`
  `render_definition` 改左侧 36z 标记列（编号 + 回链链接色，与正文首行同行）；移除旧末行回链块。
- Q-150 测试/文档：`tests/w4_content.rs` 脚注断言更新；roadmap Q-150 行 + Q-149 关行、spec phase-6
  §2.3 / 04-w4-details、visual-baseline、CHANGELOG、本卡。
- Q-150 门禁：`cargo fmt`、`clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（36 目标全过）、`check-size`、`check-secrets`。

## 下一步（下会话从这里开工）

1. **Q-150 实机目测**：所有者看验收用「排版语法演示.md」脚注引用上标数字清晰度、定义行
   `1 ↩↩ 正文…` 同行排布与点击回链（亮暗主题）；通过后 roadmap 关行。若需调上标字号（当前 0.72em）/
   标记列宽（36z）按反馈微调。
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

- Q-150 实机目测；Q-145 内存缓存效果验证（后期待办）；Q-142 复验。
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
- **Q-150 脚注**：引用用普通数字 `font_scale(0.72).baseline_shift(-0.35)`（别再用 Unicode 上标
  字符，字形过小）；`superscript()` 只留给公式源码层；定义行走 `ui.row().items_start()` + 左侧
  `w(36z)` rich_text 标记列（编号 + 每个引用 `t.link("↩", ..)`，`colors.link`）+ 右侧正文 column；
  `w4_content` 测引用链接名为 `"1"`（不再是 `¹`）。
- **Q-149 任务框**：canvas 内圆角边框走 `Path::rounded_rect` + `stroke_path`（路径向内缩
  `stroke/2`），别再用外层填色+内层背景覆盖（P-035）；框 16z/圆角 4z、`link` 浅蓝底 + 白勾。
- **Q-148 高亮/粗体**：`split_highlights` 是容器级 Atom 扫描；文档粗体用 700（真实 Bold），别改回
  600（cpui 会合成描边发虚，P-034）；UI 字重仍守 400 规则。
- **Q-147 列表渲染**：标记列宽 = `ListSpec.indent`（24z），嵌套靠内容列自然累积，勿再加
  `pl(indent*depth)`；列表项行必须 `.items_start()`（`ui.row()` 默认垂直居中，P-033）；层级取
  `colors.list_depth`；有序长序号用固定列 + 内部文本 `.absolute().right(6z).top(0)`；颜色
  `colors.marker`。
- **离屏快捷键**：`Harness::with(offscreen(...))` 不会装应用 keymap；走 `common::open` 或手动
  `harness.ctx.set_keymap(aimio_app::default_keymap())`（P-031）。
- **自检图**：`--shots` 输出到 `tmp/shots/selfcheck/`；金图门禁默认不启（standards/10 §5）。
- **Q-146 转场**：`render_over` 调用必须在 `title_bar::root` 的固定定位容器里始终声明、条件放内部
  （P-032）；`render_over` 主区底色只在 `target == Target::Snapshot` 时画；文档正文不做快照；
  `view_key` 失配时 `cancel_snapshot`；仅 Settings 时 `cancel_all`。
- **Q-145 缩略预取/释放**：触发在 `thumb/prefetch::poll`（由 `rebuild::poll_rebuild(app, ui)` 帧首调用）；
  预取状态挂在 `ThumbStore.prefetch`（勿往顶到 600 行的 `app.rs` 加字段）；后台禁 tokio；释放后
  `seen_library`/`seen_workspace` 不复位，别在淘汰后自动重扫；`doc_bytes = source.len()*2 + 2048`。
- **Phase-8 侧栏**：`ui.list` 虚拟列表默认行高就是 `theme.row_height`；行用
  `canvas(...).aria_role(TreeItem).aria_label(label)`；滚动条槽用 `.scrollbar_gutter()`；资料库头
  点击区分：左侧本地 x≤20 折叠，右侧 36px `+`，中部进概览。
- **离屏自检**：`offscreen("home"|"library-overview", ...)` 必须 `Startup::Empty`；`home` 的
  `--path` 会塞一条 `config.recent` 样本。
- **右栏表面**：`App.active_surface()` 优先级 Settings > Home > LibraryOverview > LibraryContent；
  `open_document` 入口先 `enter_library_content()`；`render_over` 覆盖除 Settings 外所有表面；
  仅 `ActiveSurface::Settings` 时 `transition::cancel_all`。
- **设置页返回**：`open_settings()` 存 `settings_return`，走 `toggle_settings/close_settings`。
- **权限/只读延后**：本轮不做门禁、不限制编辑/导出。
- **配置 v7**：`FORMAT_VERSION = 7`；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
- **缓存/体量/分层**：源文件 600 行上限（`typography.rs` 553、`md_view.rs` 557、
  `document_theme.rs` 565、`app.rs` 596、`tree.rs` 562）；cpui 只在 `aimio-app`；禁 tokio；HTTP
  唯一 ureq；原文仅保存写回，导出有守卫。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`（Git Bash 执行）。

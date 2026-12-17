# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**侧栏顶栏拖动/双击修复 + 阅读滚动复位与侧栏收起保位置**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；**Q-143 / Q-146 / Q-147 / Q-148 /
  Q-149 / Q-150 / Q-151 已所有者实机验收关行**；**Q-142 缩略图运行时仍待所有者实机复验**。
- **本轮修 2 个 bug（AI 自检 passed，待所有者实机确认）**：
  - 侧栏顶栏（所有页面）：空白区补 `.drag_window()`，可按住拖动窗口、双击最大化/还原；右栏顶栏不变。
  - 阅读滚动：① 切换文档（`switch_to`/`clear_document`）置 `preview_scroll_reset`，阅读区首帧
    `set_scroll_offset(0)`，打开文档从顶部开始，不再沿用旧文档/宫格的偏移（中段/底部）；
    ② `title_bar::root` 侧栏占位列与浮层改为始终声明的稳定容器（隐藏时占位宽 0，面板内容条件
    移入容器内部），收起动画结束不再改变主区子树隐式 ID；拉窄窗口触发侧栏自动收起保持阅读位置。
  - 回归测试：`tests/window_chrome.rs`（拖动+双击）、`workspace/scroll_persist_tests.rs`
    （打开新文档从顶部、侧栏收起保位置）均已先红后绿；全量测试/fmt/clippy/check-size/check-secrets 通过。
- **Q-151 已验收关行**（2026-12-17）：流程图连线正交圆角化交付见 CHANGELOG；`flow/` 目录与
  `DrawItem::Polyline` 已落地（`graph_algo.rs` 579、`route.rs` 587 接近 600 行上限，再加逻辑先拆）。
- **Q-145**：流畅性已确认；**后期待办：内存缓存机制效果验证**（TTL/字节上限/辅助缓存释放后实机
  内存回落，未给排期）。
- **Phase-8 进行中**：侧栏分组/主页简单页/资料库概览功能方向已通过；**布局与页面 UI 精修待所有者
  后续另行安排**；只读模式/权限门禁/导出译文限制延后至知识库阶段。
- 无失败门禁。

## 上轮完成了什么（3~5 条）

- 复现测试先行：新增 `tests/window_chrome.rs` 与 `workspace/scroll_persist_tests.rs`，3 条用例
  在修复前均失败（拖动无效 / 新文档保留 400 / 侧栏收起后归 0）。
- 侧栏顶栏：`workspace/sidebar/mod.rs::render_header` 加 `.drag_window()`。
- 根 ID 稳定：`shell/title_bar.rs::root` 侧栏占位始终声明（隐藏宽 0）、浮层包进固定绝对容器。
- 文档切换滚动复位：`app.rs` 加 `preview_scroll_reset`；`document.rs::switch_to/clear_document`
  置位；`panes.rs::reading_body` 首帧清动画并 `set_scroll_offset(0)`。
- 文档：CHANGELOG Fixed 条目、P-032 pitfalls 补同根因与滚动状态说明、本交接卡。

## 下一步（新会话从这里开工）

1. **等所有者实机确认本轮 2 个 bug 修复**：试侧栏顶栏拖动/双击（各页面）、翻看文档切换后是否
   从顶部开始、拉窄窗口触发侧栏收起后是否保持阅读位置。若有问题按复现测试继续调。
2. 债务清点：检查 roadmap §3 backlog / 未决问题，挑可推进项（或等所有者指派下一任务）。
3. 其它悬挂项：Q-142 缩略图实机复验；Q-145 内存缓存效果验证；Phase-8 布局/UI 精修（所有者安排）。
4. 后续分组/权限：知识库阶段一并启权限门禁/只读/导出限制；主页收藏、概览数据源等延后。
5. 图片覆盖精修按所有者安排另行单独开版。

## 未决问题

- 本轮 2 个 bug 修复待所有者实机确认。
- 图片覆盖精修单独开版（所有者另行安排）。
- Q-145 内存缓存效果验证（后期待办）；Q-142 复验；Phase-8 布局/页面 UI 精修清单待所有者安排。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **自测入口**：行为/UI 改动先看 standards/07 §6 义务与 §7 配方；`cargo xtask selfcheck [--perf] [--shots]`
  一键收口；新离屏页登记 `tests/common::PAGES` 自动进亮暗冒烟。
- **离屏截图命令**：`cargo run -q -p aimio-app --example shot -- --page preview|document --path "..."`
  `--size 1000x1500 --out tmp/shots/x.png --wait-ms 300`；验收用文档由所有者本地提供（绝对路径勿写进
  仓库，`check-secrets` 会拦）。`document` 页是分栏窄宽，预览细节用 `--page preview` 更大。
- **cpui 隐式 ID（P-032）**：`local_mut`、滚动容器、canvas 状态全按隐式 ID 存；根布局的条件
  兄弟元素会改后续 ID。占位容器/浮层要始终声明（条件放内部）；换文档须显式 `set_scroll_offset(0)`
  清掉旧容器沿用的偏移（`preview_scroll_reset`）。
- **窗口拖动/双击**：空白顶栏容器加 `.drag_window()`（侧栏顶栏在 `workspace/sidebar/mod.rs::render_header`，
  主区空白在 `shell/title_bar.rs::bar`）；cpui 输出 `drag_window`/`title_bar_double_click` 一次性请求。
- **Q-151 Mermaid flow 结构**：`flow/` 文件（`graph_algo.rs` 579、`route.rs` 587、`layout.rs` 573、
  `typography.rs` 562）已近 600 行上限，再加逻辑先拆文件。几何测试在 `flow/tests.rs`（辅助
  `pub(super)`）+ `flow/route_tests.rs`；canonical 坐标 `(cross, primary)`，四方向只经
  `Graph::map` 翻转；端口边界需与 `node.rs::draw_node` 形状一致（六边形 inset `min(16, w*0.18)`）；
  子图框算原始成员包围盒 + `cluster_pad` + 顶部 24，非成员靠 `graph_algo::pack_subgraphs` 分离。
- **Q-146 转场**：`render_over` 必须在始终声明的固定容器里（P-032）；主区底色只在 `Target::Snapshot`
  时画；文档正文不做快照；`view_key` 失配 `cancel_snapshot`。
- **Q-149 任务框**：canvas 圆角边框走 `Path::rounded_rect` + `stroke_path`（P-035），别用外填内盖。
- **Q-148 高亮/粗体**：文档粗体 700 真实 Bold，别改回 600（cpui 合成描边发虚，P-034）；`split_highlights`
  是容器级 Atom 扫描。
- **Q-147 列表**：标记列宽 = `ListSpec.indent`（24z），行必须 `.items_start()`（P-033）；有序长序号
  固定列 + 内部文本 `.absolute().right(6z).top(0)`。
- **离屏快捷键**：`Harness::with(offscreen(...))` 不装 keymap；走 `common::open` 或
  `harness.ctx.set_keymap(aimio_app::default_keymap())`（P-031）。`Setup::new()` 默认 motion=false，
  测侧栏动画/收集合须 `.motion(true)` 并 `advance` 足够帧。
- **Q-145 缩略**：预取状态挂 `ThumbStore.prefetch`（勿往 600 行的 `app.rs` 加字段）；后台禁 tokio；
  淘汰后不自动重扫。
- **Phase-8 侧栏**：视觉改动复用 `tokens::NAV_*`/`nav_fill`/`nav_icon_slot` 与 `components::nav_action_row`；
  `ui.list` 行高 `theme.row_height`；滚轮槽 `.scrollbar_gutter()`；资料库头左侧 x≤20 折叠。
- **右栏表面**：`App.active_surface()` 优先级 Settings > Home > LibraryOverview > LibraryContent；
  `open_document` 先 `enter_library_content()`；仅 Settings 时 `transition::cancel_all`。
- **配置 v7**：`FORMAT_VERSION = 7`；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
- **体量/分层**：源文件 600 行上限（`app.rs` 598、`graph_algo.rs` 579、`route.rs` 587、`layout.rs` 573、
  `typography.rs` 562、`title_bar.rs` 559、`md_view.rs` 557、`document_theme.rs` 565、`tree.rs` 562）；
  cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- **门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（`layout::translation_refills_translated_text` 并行偶发 5s 超时，
  单跑/复跑通过；`diagrams_images` 并发重时偶发失败）、Git Bash
  `C:\Program Files\Git\bin\bash.exe scripts/check-size` / `scripts/check-secrets`（WSL bash 不可用）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交在门禁全连后主动
  执行，推送/发布/改设置须所有者明确要求。

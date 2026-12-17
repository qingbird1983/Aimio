# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-151 Mermaid 流程图连线正交圆角化——实施完成，待所有者实机目测验收**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；**Q-143 / Q-146 / Q-147 / Q-148 /
  Q-149 / Q-150 已所有者实机验收关行**；**Q-142 缩略图运行时仍待所有者实机复验**。
- **Q-151 已实施、AI 自检 passed，待所有者实机目测验收**（2026-12-17）：
  - 范围内：公共 `DrawItem::Polyline`（圆角折线/虚线）+ `paint.rs` 二次曲线倒圆角 + `layout.rs`
    包围盒/平移分支；`DiagramSpec` 增 `edge_corner_radius = 8`、`flow_rank_gap_v/h = 46/52`
    （均随字号/缩略缩放）；`mermaid/flow.rs` 拆为 `mermaid/flow/`（`mod.rs` / `graph.rs` /
    `graph_algo.rs` / `node.rs` / `route.rs` + 测试文件）；四方向 canonical `(cross, primary)`、
    DFS 回边 + longest-path rank + 虚节点/label dummy、barycenter 层序、通道标签/子图标题预留、
    PAV 交叉轴 + 多级虚节点拉直、子图框打包让位、形状端口分配、六类正交圆角路径（直连/相邻弯/
    多级/回边外侧/自环方括号/平行边 bow）、标签锚点带底色、线型与箭头保持。
  - 不在范围：sequence/class/state/er/pie 连线不动；图片覆盖精修另行单独开版。
  - 证据：`flow/tests.rs`+`flow/route_tests.rs` 11 条单测；`cargo test --workspace --locked`、
    clippy `-D warnings`、fmt、check-size/check-secrets 全通过；离屏 shot 亮/暗与 TD/LR/RL/BT
    自查通过（`tmp/shots/` 本地产物）。**所有者实机目测通过后才关行 Q-151**。
- **Q-145**：流畅性已确认；**后期待办：内存缓存机制效果验证**（TTL/字节上限/辅助缓存释放后实机
  内存回落，未给排期）。
- **Phase-8 进行中**：侧栏分组/主页简单页/资料库概览功能方向已通过；**布局与页面 UI 精修待所有者
  后续另行安排**；只读模式/权限门禁/导出译文限制延后至知识库阶段。
- 无失败门禁。

## 上轮完成了什么（3~5 条）

- Q-151 Slice 0：`DrawItem::Polyline` 圆角/虚线绘制、`DiagramSpec` 新增圆角半径与流程层间距并接入
  typography 两处缩放，typography_tests 补断言。
- Q-151 Slice 1~2：拆 `mermaid/flow/` 目录；实现回边分类/虚节点/barycenter/通道/PAV/多级拉直/
  子图打包、端口形状边界与六类正交圆角路由、标签与箭头；新增 `flow/tests.rs` + `route_tests.rs`
  共 11 条几何单测并修齐 clippy。
- 自检与视觉：全量 `cargo test --workspace --locked`、fmt、clippy、check-size/check-secrets 通过；
  离屏 shot 检查 TD 导出流程、LR 子图+混合形状、回边/自环/平行边、RL/BT 及暗色。
- 文档：更新 spec phase-3 Mermaid 文件/布局段、visual-baseline Mermaid 行、roadmap Q-151 状态、
  CHANGELOG、Q-151 方案状态、本交接卡。

## 下一步（新会话从这里开工）

1. **等所有者实机目测 Q-151**：打开含流程图的文档（如 `排版语法演示.md`）核对亮/暗主题下正交圆角
   观感、标签压线、端口分散、子图框、回边/自环/平行边。有问题按 Q-151 方案 §7 边界情况微调
   （不得改回斜直线/削弱正交性）；通过后：
   - roadmap Q-151 移入已完成区（一句话结论 + 日期）；CHANGELOG 条目状态改已验收；
   - 重写本卡并提交（`git commit`）。
2. 其它悬挂项：Q-142 缩略图实机复验；Q-145 内存缓存效果验证；Phase-8 布局/UI 精修（所有者安排）。
3. 后续分组/权限：知识库阶段一并启权限门禁/只读/导出限制；主页收藏、概览数据源等延后。

## 未决问题

- Q-151 待所有者实机目测验收（流程、子图、回边/自环/平行边等边角按反馈微调）。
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
- **Q-151 Mermaid flow 结构**：`flow/` 文件已接近 600 行上限（`graph_algo.rs`/`route.rs`）；再加
  路由逻辑先拆文件。几何测试在 `flow/tests.rs`（反 `pub(super)` 辅助）+ `flow/route_tests.rs`。
  canonical 坐标 `(cross, primary)`，四方向只经 `Graph::map` 翻转；改路由别在局部乘方向。
  端口边界需保持与 `node.rs::draw_node` 形状一致（六边形 inset `min(16, w*0.18)`）。
  子图框算原始成员包围盒 + `cluster_pad` + 顶部 24，非成员靠 `graph_algo::pack_subgraphs` 分离。
- **Q-146 转场**：`render_over` 调用必须在 `title_bar::root` 的固定定位容器里始终声明、条件放内部
  （P-032）；主区底色只在 `Target::Snapshot` 时画；文档正文不做快照；`view_key` 失配 `cancel_snapshot`。
- **Q-149 任务框**：canvas 圆角边框走 `Path::rounded_rect` + `stroke_path`（P-035），别用外填内盖。
- **Q-148 高亮/粗体**：文档粗体 700 真实 Bold，别改回 600（cpui 合成描边发虚，P-034）；`split_highlights`
  是容器级 Atom 扫描。
- **Q-147 列表**：标记列宽 = `ListSpec.indent`（24z），行必须 `.items_start()`（P-033）；有序长序号
  固定列 + 内部文本 `.absolute().right(6z).top(0)`。
- **离屏快捷键**：`Harness::with(offscreen(...))` 不装 keymap；走 `common::open` 或
  `harness.ctx.set_keymap(aimio_app::default_keymap())`（P-031）。
- **Q-145 缩略**：预取状态挂 `ThumbStore.prefetch`（勿往 600 行的 `app.rs` 加字段）；后台禁 tokio；
  淘汰后不自动重扫。
- **Phase-8 侧栏**：视觉改动复用 `tokens::NAV_*`/`nav_fill`/`nav_icon_slot` 与 `components::nav_action_row`；
  `ui.list` 行高 `theme.row_height`；滚轮槽 `.scrollbar_gutter()`；资料库头左侧 x≤20 折叠。
- **右栏表面**：`App.active_surface()` 优先级 Settings > Home > LibraryOverview > LibraryContent；
  `open_document` 先 `enter_library_content()`；仅 Settings 时 `transition::cancel_all`。
- **配置 v7**：`FORMAT_VERSION = 7`；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
- **体量/分层**：源文件 600 行上限（`graph_algo.rs` 579、`route.rs` 587、`layout.rs` 573、
  `typography.rs` 562、`md_view.rs` 557、`document_theme.rs` 565、`app.rs` 596、`tree.rs` 562）；
  cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- **门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（`layout::translation_refills_translated_text` 并行偶发 5s 超时，
  单跑/复跑通过；`diagrams_images` 并发重时偶发失败）、Git Bash
  `C:\Program Files\Git\bin\bash.exe scripts/check-size` / `scripts/check-secrets`（WSL bash 不可用）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交在门禁全连后主动
  执行，推送/发布/改设置须所有者明确要求。

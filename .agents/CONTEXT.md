# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-151 Mermaid 流程图连线正交圆角化——设计定稿与交接**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；**Q-143 / Q-146 / Q-147 / Q-148 /
  Q-149 / Q-150 已所有者实机验收关行**；**Q-142 缩略图运行时仍待所有者实机复验**。
- **Q-151 Mermaid 流程图连线正交圆角化：设计定稿、待实施**（2026-12-17 本轮只做规划设计，代码未动）：
  - 所有者决定按**完整 Q 任务**做、要求完美完善，但当前会话上下文过长，**另开会话实施**。
  - 交接文档：[docs/design/plans/q-151-mermaid-flow-routing.md](../docs/design/plans/q-151-mermaid-flow-routing.md)
    （§1 目标 / §2 现状审计 / §3 目标几何规格 / §4 拆文件 / §5 四刀实施顺序 / §6 验收与测试清单 /
    §7 风险 / §8 交接说明）。
  - 范围：**只改 flowchart**（连线全部正交折线 + 圆角转弯，对齐 ArcMD 观感）；sequence/class/state/er/pie
    连线不动；公共绘制层加圆角折线 `DrawItem` 供后续复用；`flow.rs`（526 行）拆 `mermaid/flow/`
    目录（`mod/graph/route/node`）；`DiagramSpec` 加 `edge_corner_radius`（默认 8，随 z/scale 缩放）。
  - 图片覆盖精修按所有者安排**另行单独开版**，不在 Q-151 内。
- **Q-150 已验收关行**（2026-12-17）：脚注引用 0.72em 上标偏移普通数字；定义行左侧 36z 标记列
  `编号 ↩…` 与正文首行同行。
- **Q-149 / Q-148 / Q-147 / Q-146** 均已验收关行（详见 roadmap 已完成区与 CHANGELOG）。
- **Q-145**：流畅性已确认；**后期待办：内存缓存机制效果验证**（TTL/字节上限/辅助缓存释放后实机
  内存回落，未给排期）。
- **Phase-8 进行中**：侧栏分组/主页简单页/资料库概览功能方向已通过；**布局与页面 UI 精修待所有者
  后续另行安排**；只读模式/权限门禁/导出译文限制延后至知识库阶段。
- 无失败门禁（`cargo test --workspace --locked` 36 个测试目标全过；`check-size`/`check-secrets` 通过）。

## 上轮完成了什么（3~5 条）

- Q-150：roadmap 关行、CHANGELOG 去待验收、CONTEXT 更新并提交
  `a735831 docs(q-150): mark footnote polish accepted (Q-150)`。
- Q-151 评估：对照 `preview/mermaid/flow.rs`/`graph.rs`/`paint.rs`/`layout.rs` 与 ArcMD
  `internal/mermaid/flowchart.go`（路由/端口/虚节点/PAV）、`svg.go` 圆角路径，判断工作量与风险。
- Q-151 设计规划：新增 `docs/design/plans/q-151-mermaid-flow-routing.md`；roadmap 建 Q-151 行；
  CHANGELOG 记录设计定稿；重写本卡交接。

## 下一步（新会话从这里开工）

1. **先读**：`docs/design/plans/q-151-mermaid-flow-routing.md` §8 与 §2 → 现况源码
   `crates/aimio-app/src/preview/mermaid/{flow.rs,layout.rs,paint.rs,parse/flow.rs,graph.rs}` →
   `crates/aimio-app/src/preview/typography.rs` `DiagramSpec` → 参考 ArcMD `internal/mermaid/flowchart.go`
   （只参考算法/参数，不复制代码）。
2. **按 §5 四刀实施**：
   - Slice 0：`DrawItem::Polyline` + `paint.rs` 圆角/虚线 + `DiagramSpec.edge_corner_radius` + bounds 分支；
   - Slice 1：拆分 `mermaid/flow/`，回边分类、虚节点、barycenter 层序、层间通道（标签/子图标题预留）、
     PAV 交叉轴、子图框；
   - Slice 2：端口分配与形状边界、6 类路径（直连/相邻弯/多级/同层/回边/自环）+ 平行边、标签 anchor
     与底色、箭头端点、`compact`、接入 `Polyline`；
   - Slice 3：补 §6 测试清单，离屏 `shot` 自查 + 亮暗，更新 spec phase-3 路由段/visual-baseline Mermaid 行/
     roadmap 状态/CHANGELOG/CONTEXT，全量门禁；**所有者实机目测通过后才关行 Q-151**。
3. **每刀验证**：`cargo test -p aimio-app --lib preview::mermaid`、`cargo test -p aimio-app --test diagrams_images`；
   源文件 600 行上限（`typography.rs` 已 553，加字段前留意；`flow.rs` 必拆）。
4. 其他悬挂项：Q-145 内存缓存效果验证（后期待办）；Q-142 实机复验；Phase-8 布局/UI 精修（所有者安排）。
5. 后续分组/权限：知识库阶段一并启权限门禁/只读/导出限制；主页收藏、概览数据源等延后。

## 未决问题

- Q-151 实施细节按设计文档口径执行（圆角半径 8、层间距 46/52、PAV 轮数 4 等；若离屏截图与 ArcMD
  有差可按 §7 边界情况微调，但不得改回斜直线/削弱正交性）。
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
- **离屏截图命令**：`cargo run -q -p aimio-app --example shot -- --page document --path "..."`
  `--size 1000x1400 --out tmp/shots/x.png --scroll ...,... --wait-ms 150`；验收用文档由所有者本地
  提供（绝对路径勿写进仓库，`check-secrets` 会拦）。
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
- **体量/分层**：源文件 600 行上限（`typography.rs` 553、`md_view.rs` 557、`document_theme.rs` 565、
  `app.rs` 596、`tree.rs` 562）；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- **门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（`layout::translation_refills_translated_text` 并行偶发 5s 超时，
  单跑/复跑通过；`diagrams_images` 并发重时偶发失败）、Git Bash `scripts/check-size` / `scripts/check-secrets`。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交在门禁全连后主动执行，
  推送/发布/改设置须所有者明确要求。

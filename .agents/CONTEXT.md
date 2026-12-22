# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Q-185 修复审计 28 全部发现（含代码卫生两批次）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- **Q-185 修复完成，待所有者实机验收**（roadmap §1.1 状态格 = ✅ 完成待验收）：审计 28 的 18 条发现
  修复 16 条、勘误 2 条滑窗误报；工作区已全部暂存（74 文件，净 -254 行，含新增测试与 3 个新模块）。
- **本轮修复要点**（明细见 CHANGELOG「审计 28 修复批次」条目与 [research/28 实施注记](../docs/design/research/28-ponytail-audit-2026-12-22.md)）：
  1. Must：列表行缓存帧末写回（每帧全量排序重建消除）；recent 变更统一失效宫格/列表缓存
     （「打开文档→返回」后「最近访问」排序即时更新）；
  2. Should：导航防抖落盘（0.3s，退出路径兜底）、快照带滚动窗口 + 行渲染合并（`row_content`）、
     空目录滚动归零（列表+宫格）、键盘子菜单激活、前纸单遍最小化、移除工作区清两个 map；
  3. Nice：Esc 先收子菜单、窄窗排序箭头、视图/排序值不变不写盘、DST 正确换算（`SystemTimeToTzSpecificLocalTime`）、
     `folder_key` 限制注释；
  4. 代码卫生：死状态纯删 -476 行（孤儿测试副本/inline_html 死模块/死函数/死 getter/5 个死字段/
     测试 helper 统一/callout 解析 3→1）；重复提取净 -238 行（mermaid 成员块/阅读列脚手架/
     浮层条骨架/markdown tests common/parse 上限校验）；`app.rs` 600 外移 `app_init.rs`（448）+
     `sequence.rs` 535→182 拆分（+`sequence_parts.rs`）。
- **勘误（research/28 §13）**：`caret.rs resolve_block` 实测 14 行、`input.rs apply_move` 55 行
  （8 行滑窗误报）；`scene/build.rs`（~500）与 `blocks_table.rs`（~460）真实待拆，连同宫格快照
  滚动偏移、其余 200+ 行函数登记代码卫生后续批次（roadmap §3.1）。
- 新增回归测试 4+2 个：`list_rows_stay_cached_and_recent_sort_refreshes_after_opening_a_document`
  （Must 2 失败即红）、`entering_an_empty_directory_resets_scroll_despite_consumed_reset_flag`、
  `scrolling_down_and_returning_via_breadcrumb_reopens_parent_from_top`、
  `submenu_parent_reaches_keyboard_and_esc_collapses_submenu_first`、
  `submenu_pointer_protocol_keeps_open_over_secondary_panel`（+ 子菜单键盘）。
- Offscreen 测试钩子新增：`gallery_scroll()` / `gallery_rows_cached()`（审计 28 回归断言用）。

## 门禁（本轮三方合流后实跑全绿）

- fmt / clippy `-D warnings`（0）/ 全量测试 86 target 975 通过 0 失败 / check-size 通过
  （briefs 73>30 所有者管、tmp 157>20 两项既有提醒）/ check-secrets 通过（279 文件）。
- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；
  Git Bash：`bash scripts/check-size`、`bash scripts/check-secrets`。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-185**（唯一阻塞）：建议走查——列表滚动流畅度（Must 1）、「最近访问」排序
   打开文档后返回即更新（Must 2）、滚动后导航转场不跳顶、键盘展开「仅此文件夹」子菜单、
   Esc 先收子菜单。验收通过后 roadmap 移入已完成表 + 重建安装版。
2. 其余 backlog 见 roadmap §3（Phase-8 剩余、表格/瀑布流视图、roundtrip 长尾、
   `thumbnail_image_area…` 偶发失败、代码卫生剩余长函数批次等）。
3. 图片类编辑另开版：等所有者单独要求再立项。
4. 收尾门禁顺序执行：fmt → clippy → 全量测试 → check-size → check-secrets → selfcheck。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；纯逻辑归各后端 crate 公开入口，`aimio-app` 只留 UI/适配/编排。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`。
- **Phase-16 口径**：列表与宫格共用数据/点击/菜单/转场；排序与作用域同时生效；「最近访问」=
  应用内打开记录；每文件夹覆盖完整排序规则；视图模式全局记忆。
- **审计 28 补充口径**：recent/folder_accessed 变更必须失效宫格/行缓存（键不含 recent）；
  导航配置写盘一律走防抖（`gallery_access_dirty_at`，退出路径 save_config 兜底）；列表快照与
  实时行共用 `list::row_content`；子菜单父行键盘激活与普通项同口径；Esc 先收子菜单。
- 编辑事务只能产出 Markdown 可表达结构（P-053）；模式切换滚动按内容锚点（P-054）；
  P-058 回焦滚动纪律照旧。
- 不改 `third_party/cpui`、不加新依赖、不升版本号、不推送；Winc(GPL) 只读不抄；文档中文、代码与
  commit message 英文。密钥与个人路径不入仓库（唯一例外 `local/`）。
- 看板强制限制：严禁路线图总览记流水账（roadmap 顶部规则第 6 条）。

## 关键证据 / 注意

- 三方并行批次：主线（gallery/menu 行为修复+测试）、死状态纯删批次（净 -476）、重复提取批次
  （净 -238），均逐项 grep/逐窗对比核实后落地；刻意镜像（document_theme/colors、
  BlockFamily/LayoutFamily、dependency_guard 复制）按审计结论维持现状不改。
- `segmented.rs` 审计与实际相反：真死的是 `icon()/icon_only()/tooltip()`（在用的 `disabled()`
  已移出 allow）——allow 按实际收窄。
- 长函数批次残留：`scene/build.rs` ~500、`typeset/blocks_table.rs` ~460 待拆（文件本身 <600
  不违门禁，是可读性债务）；宫格快照滚动偏移需 `render_grid` 支持负偏移原语，同批评估。
- 单文件 600 上限现状：gallery/mod.rs 444、app.rs 448、sequence.rs 316+parts 327、
  breadcrumb.rs ~180；全仓 check-size 绿。

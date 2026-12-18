# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W3 结构编辑与格式命令通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W3 已通过**（roadmap §1.1）：`aimio-richtext` 逻辑层 + `aimio-app` 解锁编辑页
  已具备首屏编辑、结构编辑（任务/段尾与空段回车/跨块退格/多行粘贴）、格式快捷键与右键菜单、
  链接面板、拖选自动滚动；W4（表格/复杂块源码框与预览/行内公式/目录层）与 W5（视觉/性能/验收）待开工。
- 新组 `crates/aimio-app/src/richtext/`（已登记 02-app-modules / `aimio-app/AGENTS` / 根 AGENTS）：
  - `mod.rs`（`RichEditorState` 会话缓存/渲染入口/链接条/右键菜单挂接）、`bridge.rs`（`is_editing_page`/
    `set_layout`/`toggle_lock`/`ensure_rich_session`/`sync_rich_to_app`）；
  - `display.rs`（`RichDoc` → 展示项：段落/标题/列表/引用/callout/代码/分隔线/只读复杂块 + Marker，
    `Marker::Task` 带列表项 id）、`layout.rs`（折行/样式 spans/布局缓存）、`geometry.rs`（命中/光标/
    选区/复制文本/任务框几何与命中）；
  - `paint.rs`（可见块自绘/选区/标记/代码卡/光标/IME 预编辑）、`input.rs`（输入/IME/撤销/粘贴/剪贴板/
    任务框点击/拖选自动滚动/滚动跟随）、`navigate.rs`（方向/Home/End/双击/三击）、`command.rs`
    （格式快捷键分流/链接 URL 面板/编辑页右键菜单）、`tests.rs`（5 测）、`tests_w3.rs`（8 测 Harness）。
- `aimio-richtext`（W3 扩展）：`edit.rs`（`split_block` 段尾/空段/空文档占位、`set_link`、`paste`）、
  `paste.rs`（硬换行 `Break`/空行分段/代码块换行/拒绝形式）、`history.rs`（跨块 `delete_backward`/
  `delete_forward`、`paste`/`set_link`）、`sync.rs`（顶层空段占位与插入/删除补丁、列表块后换行保留）、
  `model.rs`（`is_blank_paragraph`、`semantic_hash` 忽略空段）；测试 `tests/structure.rs` 6 测，
  `tests/fuzz.rs` 12 类随机操作。
- `Cargo.toml`：根 `[workspace.dependencies]` 已登记 `aimio-richtext`；`aimio-app` 已依赖。
- 快捷键：新增 `Italic`(Ctrl+I)/`Strikethrough`(Ctrl+Shift+D)/`Highlight`(Ctrl+Shift+H) 动作与
  DEFS；编辑页聚焦时分流到富编辑器，源码编辑器走包裹。i18n 新增三格式与 `richtext-link-*` 文案。
- 文档已同步：设计稿 §11 W3 记录 + 状态行；roadmap；CHANGELOG；02-app-modules（294 行内）；
  aimio-richtext README；P-049（cpui 剪贴板只在菜单打开帧读缓存，避免并行 Harness 堆损坏）、
  P-050（列表顶层 source 范围含块后换行，同步保留）。

## W3 实测结果（2026-12-19）

- `aimio-richtext`：roundtrip 10 + edit 14 + structure 6 + fuzz 4 测通过。
- `aimio-app`：lib 370 测（含 `richtext::tests` 5 + `tests_w3` 8 Harness）+ 全部集成测试通过；
  `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- 行为覆盖：任务框点击一步撤销；段尾/空段/标题尾/空文档回车与输入；跨块退格合并与空段删除；
  Ctrl+V 多行粘贴（硬换行/空行分段）与代码块换行；五格式快捷键；右键菜单项与格式应用；链接面板
  应用/Esc 取消；长文档拖选到视口底部自动滚动并扩选。
- 门禁（提交前）：fmt/clippy/test/selfcheck --shots/check-size/check-secrets。

## 下一步（新会话从这里开工）

1. **W4 表格与复杂块**：
   - 表格单元格富编辑（当前表格只读源码文本）+ Tab/Shift+Tab 导航、Enter 下行、行列/对齐右键；
   - 代码块源码框 + 高亮/语言标题；块级公式/Mermaid/HTML 源码框 + 预览；行内公式胶囊；
     frontmatter/脚注/定义保真；图片 alt/url；编辑页目录层按模型标题。
2. **W5**：亮暗视觉对齐、200KB 编辑/滚动性能基准 + 1MB 降级、无障碍、自检矩阵、阶段报告、
   所有者验收与安装版。
3. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 门禁；
   commit 自测合格后主动执行；版本号默认不升。

## 已知边界（W3 顺延，不阻塞 W4 主线）

- 列表续行/缩进/退出、引用/callout 续段、块类型转换（段落/标题/列表/引用/代码转换）、空选区
  pending marks（空选区格式命令当前 no-op）、模型查找替换/全部替换（含全部替换一步撤销）、
  跨块拖选微调仍顺延。
- 空段仅编辑期占位（不写投影，保存重开不留空段）；嵌套段落段尾/空段回车拒绝（列表项内空段
  无投影表示）；跨块退格合并仅顶层段落/标题，嵌套列表项/表格跨块返回拒绝（no-op）。
- 解锁编辑页复杂块仍只读（W4）；编辑页目录层隐藏（W4）。
- 右键菜单剪贴板只在菜单将打开那帧读一次并缓存（P-049）；上下文菜单 `Paste` 仅在系统剪贴板
  非空时可用。
- 布局缓存每帧仍遍历全部展示项与缓存（只重排改动块）；W5 200KB 基准调优/阈值。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask selfcheck --shots`
- `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

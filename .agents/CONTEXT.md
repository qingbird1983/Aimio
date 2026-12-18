# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W2 锁/编辑两态与首屏编辑通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W2 已通过**（roadmap §1.1）：`aimio-richtext` 逻辑层完备 + `aimio-app` 锁/两态与
  所见即所得首屏编辑可用；W3 结构编辑与格式命令待开工。
- 新组 `crates/aimio-app/src/richtext/`（已登记 02-app-modules / `aimio-app/AGENTS` / 根 AGENTS）：
  - `mod.rs`（`RichEditorState` 会话缓存/渲染入口）、`bridge.rs`（`is_editing_page`/`set_layout`/
    `toggle_lock`/`ensure_rich_session`/`sync_rich_to_app`）；
  - `display.rs`（`RichDoc` → 展示项：段落/标题/列表/引用/callout/代码/分隔线/只读复杂块 + Marker）、
    `layout.rs`（折行/样式 spans/布局缓存 `CachedLayout`）、`geometry.rs`（命中/光标/选区/复制文本）；
  - `paint.rs`（可见块自绘/选区/标记/代码卡/光标/IME 预编辑）、`input.rs`（输入/IME/撤销/剪贴板/
    滚动跟随）、`navigate.rs`（左右上下/Home/End/双击选词/三击选块）、`tests.rs`（5 Harness 测试）。
- `App` 新字段：`page_locked: bool`（默认 true）、`rich_editor: RichEditorState`；`App.is_editing_page()
  = layout == Preview && !page_locked`。顶栏 `layout_segment` 已替换为 `lock_button`；更多菜单顶部新增
  源码/分栏/阅读页或编辑页入口；`translate_group`/`translate_window`/`more_menu`/`shortcuts` 走
  `set_layout` 与编辑页翻译门控；锁住阅读页任务勾选点击忽略（`links.rs`）。
- `Cargo.toml`：根 `[workspace.dependencies]` 已登记 `aimio-richtext`；`aimio-app` 已依赖。
- i18n 新增：`menu-pane-reading`/`menu-pane-editing`（menu.ftl）；`richtext-lock-locked`/
  `richtext-lock-editing`/`richtext-lock-blocked-running`/`richtext-translation-disabled`/
  `richtext-editor-label`/`richtext-parse-failed`（editor.ftl）。
- 文档已同步：设计稿 §3/§11 W2 记录 + 状态行；roadmap；CHANGELOG；02-app-modules（richtext 组，
  294 行）；aimio-app/AGENTS；根 AGENTS；aimio-richtext README；P-048。

## W2 实测结果（2026-12-19）

- `richtext::tests` 5 测通过（Harness）：锁按钮/两态/翻译门控/源码回锁/列宽几何；打字/End 合并撤销/
  重做/保存写盘 + 邻块字节保留；IME 预编辑像素差分/提交独立步/双击选词复制剪切撤销；外部改写重导入
  清历史/锁住回态/清文档释放；基础块渲染/只读表格/编辑后邻块保留。
- `cargo test -p aimio-app --locked`：362 lib + 全部集成测试通过（旧 `links` 任务勾选测试改为锁住
  阅读页忽略点击）。
- 视觉自查（`examples/shot` 离屏，`tmp/shots/` 未入库）：亮/暗解锁编辑页、锁住阅读页、更多菜单布局
  三项；列宽与预览对齐、锁按钮图标/位置正常、代码卡/列表/任务/引用/分隔线/只读表格可读。
- 门禁（提交前）：fmt/clippy/test/selfcheck --shots/check-size/check-secrets。

## 下一步（新会话从这里开工）

1. **W3 结构编辑与格式命令**：
   - `aimio-richtext` 扩规则：段尾/空段 Enter 拆分与跨块退格合并（依赖 W3 虚拟空段/剪枝规则）、列表
     续行/缩进/退出、引用/callout 续段、任务勾选（`toggle_task` 已存在，编辑页任务框点击命中接上）、
     块类型转换（段落/标题/列表/引用/代码）、多行粘贴（段内硬换行/空行分段）。
   - `aimio-app/src/richtext`：Enter/Backspace/Tab 等结构键；任务框点击；加粗/斜体/删除线/高亮/行内
     代码/链接格式命令（快捷键 + 右键菜单，复用/适配 W1 `toggle_format`；空选区 pending marks 可选）；
     跨块拖选自动滚动；双击/三击已具备。
   - 编辑页查找替换（模型可见文本匹配、全部替换一步撤销；复用既有查找条 UI 或在 richtext 内新条）；
     源码/分栏改后回编辑页同步重导入（已有 `synced_text` 检测，补 Harness 测试）。
   - Harness 行为矩阵 + `aimio-richtext` 规则单测；`check-size` 注意单文件 ≤600。
2. **W4**：表格单元格富编辑 + Tab/Enter/行列/对齐；代码块源码框 + 高亮/语言；块公式/Mermaid/HTML
   源码框 + 预览；行内公式胶囊；frontmatter/脚注/定义保真；图片 alt/url；编辑页目录层按模型标题。
3. **W5**：亮暗视觉对齐、200KB 编辑/滚动性能基准 + 1MB 降级、无障碍、自检矩阵、阶段报告、所有者验收。
4. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 门禁；
   commit 自测合格后主动执行；版本号默认不升。

## W3 开工注意（W2 遗留边界）

- 解锁编辑页复杂块（Table/MathBlock/HtmlBlock/Frontmatter/FootnoteDefinition/Definition/Raw）目前只读
  源码文本（`DisplayKind::Raw`），不可点击编辑；W4 接源码框 + 预览。
- Enter 仅在段落/标题**中间**拆分成功（W1 `split_at_caret` 边界），段尾/空段 Enter 目前 no-op；退格在
  块首不跨块合并；多行粘贴只在代码块成功；Tab 仅代码块插入 4 空格；任务框仅绘制不可点击。
- 编辑页翻译门控：禁用按钮/菜单项/快捷键并强制 `translation_on=false`；`app.message` 被 toast 每帧
  `take`，测试不要断言它（P-048）；crate 内 Harness 单测需手动 `harness.ctx.set_keymap(crate::default_keymap())`。
- 布局缓存每帧仍遍历全部展示项与缓存（只重排改动块）；W5 200KB 基准调优/阈值。
- 折叠/拖选自动滚动尚未实现（W0 原型有，正式组 W3 补）。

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

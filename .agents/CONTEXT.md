# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-012 文件夹侧栏 + 多文档切换**；看板 Q-001 ~ Q-012 全绿，Q-015 未开始）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-011 ✅**（详见 roadmap 看板各行）。
- **Q-012 ✅ 文件夹侧栏 + 多文档切换**（方案见 [phase-2](../docs/design/plans/phase-2-workspace-and-settings.md)）：
  新增 `workspace.rs`（257 行纯逻辑 + 9 项单测）/ `sidebar.rs`（332 行）/ `document.rs`（135 行），
  并把 `app.rs` 671 → 428 行（拆出 `title_bar.rs` 161 行 / `panes.rs` 122 行）；`loommd-config` 加
  `workspaces` / `recent`（上限 50）/ `startup` + 4 个方法（13 项测试）；`boot.rs` 绑
  `Ctrl+Shift+O` / `Ctrl+]`；`loommd-i18n` 补 5 条文案。
  **真机实测（release + computer-use）全部通过**：① 树结构（多级 / 目录在前 / 只收 `.md` / 跳过隐藏与噪音 /
  空目录不列出）② 点文件即切，三种视图内容正确 ③ 脏切换三分支（取消→留在原文档且仍脏、树高亮拉回；
  不保存→磁盘未改写 28 字节；保存→落盘 30 字节）④ `Ctrl+Z` 不撤回到上一篇；缓存按新路径加载
  ⑤ 翻译中切换→自动中断且已译段落盘（修复后 `long.zh.cache.json` 27 条、`sample.zh.cache.json` 未生成）
  ⑥ 5 万文件目录启动 395ms 内 UI 可交互，展开 500 个子目录 FRAME 1.7ms / P95 1.9ms / DROP 0%
  ⑦ 侧栏固定 280、< 760px 自动隐藏、`Ctrl+]` 可切换 ⑧ 单测 9 项 ⑨ 门禁三连 + check-size + check-secrets 绿。
  视觉等级按 standards/10 记 L1（**待所有者目测**）。
- **Q-015（GUI 设置页六分区）未开始**——方案已在 phase-2 §2/§3/§7 备好（组件选型已按 gpui-kit 源码核实）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 开工先按流程落文档：phase-2 方案（范围裁决 / 组件选型 / 状态模型 / 视觉参数 / 风险）→ 看板建 Q-012 / Q-015
  两行 + 决策日志 → 再写码。
- 按 standards/04 §4 拆 `app.rs`（check-size 报 671 > 600 后拆出 `title_bar.rs` / `panes.rs`）。
- **实测暴露并修掉 4 个缺陷**（详见 P-010）：① 翻译中切换时上一篇已译段落从未落盘（收尾认 session，
  而缓存已被换成新文档的）→ 改为换缓存前先 `save_cache()`；② gpui 双重租借 panic（listener 里再
  `entity.read`）→ `confirm_unsaved` 改为调用方传 locale / name；③ 取消切换后树高亮不回到当前文档；
  ④ 标题与 `recent` 的路径分隔符混排 / 重复。
- 收尾：修订方案 §4/§5/§6/§7/§8/§9 与看板 Q-012 行（侧栏宽度固定 280、拖拽记 backlog）、
  CHANGELOG 一条、沉淀 P-010、清理 `tmp/big` / `tmp/huge` 与配置里的临时工作区。

## 下一步（按优先级，注明阻塞项）

1. **Q-015 GUI 设置页**（无阻塞，方案已备）：六分区（通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于）。
   已核实的坑：`Settings` 值受控（`set_value` 里自己写回 + `notify`）、无 segmented 字段、无内置关于页、
   `resettable(false)` 可关 Reset All、搜索框不可关闭；API key 遮罩用 `InputState::masked(true)` +
   `Input::mask_toggle()`（Q-012 期间已按源码确认可用）；`set_value` 只有 `&mut App` → 用
   `WeakEntity<App>::update` 写回；改 provider 后要重建 provider，失败保留旧的并在状态栏给原因。
   文档库分区要提供「移除文件夹」（当前侧栏只有添加入口）。
2. **所有者目测**（非阻塞）：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 的视觉与交互均记 L1 待目测；
   顺带确认 Q-002 遗留的外层三栏分割线手感。
3. **backlog 候选**（无阻塞，按所有者优先级）：编辑后长帧 P95 44~80ms（先做对照实验定位 Editor 高亮
   vs TextView 重排版）、解析性能 138ms、侧栏宽度拖拽、关窗时落盘进行中的翻译。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 关窗路径不落盘进行中的翻译（切换路径已修）——backlog，触发条件见 roadmap §3。
- 侧栏宽度不可拖拽（固定 280）——backlog。
- 移除已添加文件夹无入口——归 Q-015 文档库分区。
- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位——backlog。
- 逐段对照下表格译文套引用前缀后格式退化——backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）；`markdown` 1.0.0 panic 以 `catch_unwind` 兜底。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-010（本轮新增）**：① **带 session / generation 的后台任务，作废与落盘要分离**——作废只影响后续写入，
  已产生的成果必须自己先存（切换文档时 `save_cache()` 要在换缓存**之前**）。② 持有 `&mut App` 的 listener 里
  不能 `entity.read(cx)` / `entity.update(cx, …)`（gpui 双重租借 panic），要状态就让调用方传参。
  ③ gpui-kit `Tree` 自己管选中样式（`ListItem.selected` 不生效），任何"取消"路径都要手动把高亮拉回当前文档
  （`cx.defer` 闭包只接受 1 参，延迟调用用 `cx.spawn`）。④ 路径一律经 `workspace::native()` 归一后再比较 / 存储 / 展示。
  ⑤ `EditorState::set_value` 清空撤销栈且不发 Change 事件——换文档用它。
- **P-009**：改 README 前先按代码核实每条说法；README 只写"当前可用能力"，进度 / 看板 / 待决策不进；
  不带参数启动会停在空态窗口；Edit 匹配含 `④` / 全角标点的长表格行偶发 0 匹配——换更短唯一锚点。
- **P-008**：① gpui-fps HUD 的 **MAX 是启动期累计值**，不能当帧耗判定（空闲时全 0，要先触发渲染才有读数）；
  ② `TextViewState::set_text` 对 >4KB 走后台解析；③ 后台结果必须带序号；④ 隐藏的 TextView 不刷新。
- **P-007**：落盘取编辑器当前值（防抖会让 `source` 落后 200ms）；脏判定按内容比对；
  `on_window_should_close` 返回 `false` 拦关闭，确认后用 `window.remove_window()`；
  `AlertDialog` 自定义 footer 后默认按钮与 `on_ok` 都不生效；快捷键三段式；多行 Editor 不归一化 CRLF；
  computer-use 的 a11y `element_index` 每次快照都变、点击后必须重新 `get_window_state`。
- **P-006**：DeepSeek `base_url` 用 `https://api.deepseek.com`（不加 `/v1`）；模型 `deepseek-flash` / `deepseek-v4-pro`；
  思考模式默认开启，翻译发 `thinking: {"type": "disabled"}`；提示词验收边界：整句漏译算缺陷、单词保留算合理。
- **P-005**：主题用 `Theme::change(mode, None, cx)`；界面读 token 不写死色值；单文件接近 600 行就拆；
  **bench 报 FAIL 是真实信号，不要改预算让它变绿**。
- **P-004 / P-003 / P-002 / P-001**：见各文件（observe 噪声与进度对账 / 防抖与性能结论写法 / 字节偏移与表格范围 /
  release 编译与 gpui-kit trait 显式引入）。
- 旧实例占用 `target/release/loommd.exe` 会让 release 链接失败——重编前先关掉运行中的 loommd 进程；
  sccache 报 `failed to spawn Command` 时用 `RUSTC_WRAPPER= cargo build --release` 绕过。
- `cargo xtask` alias 固定 release；gpui-fps HUD 锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖；不引入 tokio；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。

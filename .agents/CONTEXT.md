# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**Q-055 全局通知改用 gpui-kit 通知组件**）

## 当前状态（对照 roadmap 看板）

- **Q-055 ✅ 2026-12-08**：保存等瞬时消息、解析中、翻译失败、配置读取错误，
  以及模型页 / 翻译页的测试连接结果，统一走 gpui-kit 通知组件；位置底部居中，
  滑动进出场与多条层叠由组件自带；测试连接不再在设置页占行。
- Q-051 / Q-052 ✅（右键菜单 + 文件操作，所有者验收通过）。
- Q-040~Q-044 ✅（飞书文档主题、frontmatter、代码高亮、公式、Mermaid、目录浮层）。
- Q-039 ✅ 待所有者手验免费源真实翻译；Q-038 🔄 余项（模型别名、按模型连通性）；
  Q-031 ✅ 另存为 / 导出到的系统落盘待手验。
- Q-045~Q-050 ✅；Q-054 ✅（安装包 v0.1.0）。
- git：main 已推送到 `origin`（GitHub `qingbird1983/Aimio`，HTTPS）。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-055）

- **`notice.rs` 重写**：`NoticeState`（通知列表、常驻条目句柄、待发队列、内容快照、
  自动消失任务）+ 自由函数 `tick` / `layer`；`App` 只留一个 `notice` 字段，
  `app.rs` 因此压回 590 行（硬上限 600）。
- **`tick`**：待发的一次性通知先入列；`units_ready` / `message` / `failures` /
  `config_error` 转成常驻条目，按种类固定 id 推送（内容变化才重推），状态消失时
  通过保存的 `Entity<Notification>` 调 `dismiss` 走退场动画；瞬时消息 6 秒后清空。
- **`layer`**：通知列表包一层 `absolute().inset_0()` 再挂进根 div——不包会被主区
  挤成零高，列表渲染了但根本看不见（本轮踩过）。
- **`boot.rs`**：`theme.notification.placement = Anchor::BottomCenter`、
  `margins.bottom = 16`。
- **测试连接改通知**：`ProviderEditor::test_connection`（模型编辑弹窗）经
  `WeakEntity<App>` 调 `App::notify_success/error`；`App` 的 `test_free_source` /
  `test_current_model` / `test_provider` 同样；删除 `EngineTest` 枚举、
  `ProviderEditor.test_result` 与翻译页行内结果行。
- **待发队列**：`App::notify_success/notify_error` 只入 `notice.pending` + `cx.notify`，
  `tick` 在渲染时统一推入，所以异步回调和没有 `Window` 的实体也能发通知。

## 验收证据（分级，不混用）

- **passed（门禁）**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；
  `cargo test --workspace --locked`；`check-size`（app.rs 590 ≤ 600）；`check-secrets`。
- **passed（真机截图，2026-12-08）**：文档保存后通知在窗口底部居中（成功图标、
  可关闭）；设置 › 翻译 › 测试连接免费源成功后同位置显示「测试通过：你好，世界。」；
  页面内不再有测试结果行。
- **not run**：暗色主题下的通知观感；多条同时出现的层叠截图（组件 `ToastStack`
  自带 sonner 层叠，本轮只验证了单条）；macOS / Linux。
- **flaky（已知）**：`cargo test --workspace` 偶尔让 `save::tests::atomic_write_*`
  失败，单测 / 重跑即过（并发测试共享临时目录），与本轮无关。

## 下一步

1. 手验遗留：Q-031（另存为 / 导出到落盘）、Q-039（免费源真实翻译）。
2. 可选：给通知加 `title`（失败原因较长时）、暗色与多条层叠截图。
3. 发布线：窗口图标接线、LICENSE、README 与打包（仓库已公开，见 backlog）。

## 坑与注意

- **通知层必须 absolute**：`NotificationList` 自身是 `size_full` 的 flex 子项，
  直接作为根 div 的 child 会被主区挤成零高（列表有内容但不可见）；必须包
  `div().absolute().inset_0()`。
- **项目用的是 base Root**：`gpui_kit::open_window` 包的是 `gpui_base::Root`，
  `gpui-component` 的 `WindowState` 通知 API 不会自动挂载；通知列表由 `App`
  自己持有并渲染，不要指望 `root.push_notification`。
- **常驻通知的关闭**：`NotificationList::close` 是 `pub(crate)`，外部不可用；
  推送后从 `list.notifications()` 取新实体存下来，消失时调实体的 `dismiss`。
- **一次性通知不需要 `Window`**：走 `App::notify_success/notify_error` 队列；
  不要在异步回调里直接构造 `NotificationList::push`。
- **右键与「…」只差锚点**：新增入口只写 `menu_ui.menu`，项集合只在 `menu_items`。
- **行内子按钮收不到点击**（gpui）：侧栏「…」用行尾 44px 区域判定、宫格卡用角部
  24px 区域判定（`on_mouse_down` + `stop_propagation`），再以 300ms 抑制同一次 click。
- **gpui `Context` 没有 `stop_propagation`**：元素事件用普通闭包或 `cx.listener`。
- **改名 / 移动必须走 `rewrite_path_prefix`**：`Document.name` 也是路径字符串。
- **目录是页边浮层，不占正文布局**；滚动跟随靠轮询（TextView 无滚动事件）。
- **窗口最小 480×480**：顶栏收缩顺序：面包屑 → 布局组 → 翻译；展开左栏会扩窗。
- **快捷键唯一来源**：`shortcuts.rs` 的 `DEFS`；设置页录制时先空转所有动作 handler。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM），不用 600/700；视觉任务先读
  `docs/design/ui/visual-baseline.md`。
- **构建**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`（P-024）；
  `bash scripts/check-size` / `check-secrets` 在本机要用 Git Bash
  （`C:\Program Files\Git\bin\bash.exe`）。
- **发行包**：`cargo build --release -p aimio` 后跑 Inno Setup 6 的 `ISCC.exe installer\aimio.iss`，
  产物 `dist/aimio-<版本>-setup.exe`（dist/ 不入库）。

# P-065 cpui 多窗口 = 单 App 对象；文档子窗口需每窗独立 App 会话并按窗口分派生命周期

## 背景

编辑页 Ctrl/点击本地 Markdown 链接要求在 cpui 新窗口打开目标文档、不影响当前窗口编辑状态。cpui 所有窗口共用同一个 `App` 对象（`App::ui` 每窗口调用一次，`ui.window()` 区分），但 `App` 是整窗单会话结构（文档/编辑/侧栏/翻译全在周字段），直接把新窗口指向同一 `App` 会显示主窗口状态。

## 采用做法（审计 36 Must 2 修订后口径）

- **唯一注册表归根 `App`**：`DocWindows { sessions: HashMap<Window, Box<App>>, queue: DocWindowQueue }`；`queue = Arc<Mutex<{next_id, pending}>>` 是跨会话共享队列，所有会话（含子会话）的 Ctrl+点击只写队列，根 `App` 帧末统一 `drain` 分配全局唯一 id（`Window::named(("doc", id))`）开窗并挂会话。**子会话绝不自建窗口/不自持 `DocWindows` 计数器**：否则嵌套打开会生成同键窗口，`open_window` 同键只置前、窗口改显另一会话且关窗检查错会话脏状态。
- **分派不得重入 trait `App::ui`**：`App::ui` 按 `ui.window()` 命中会话后调 `App::ui_inner(ui)`（内部渲染入口，不查表）；若再调 `cpui::App::ui(child, ui)` 会走同一 trait 方法二次查表并递归。子会话自身 trait `ui` 也直接调 `ui_inner`。
- **子会话构造必须显式隔离**：`App::new(None, mock, config.clone(), None, None, provider.clone())` → `config_file = None`（不写配置/最近打开）、`startup_done = true`（跳过启动维护/规范化/IPC/未配置提示）；`open_document(path)` **前**注入根共享队列与 `ui.waker()`（否则早于首帧的读盘线程捕获 `None`，慢盘停在骨架）；`layout = Preview`、`pending_anchor = anchor`、`offscreen_unlock = true`（复用 `poll_offscreen_unlock` → Loaded 后 `toggle_lock()` 进编辑页；**不要**在 Loading/Failed 直接解锁建编辑会话）。
- **生命周期按窗口分派**：`close_requested(window)` 按根注册表查该窗口真实会话 → `handle_close_request`（脏时 `unsaved_dialog` 确认后 `ui.request_close()` 只关当前窗口）；`App::update` 全局唯一，先 `doc_windows.retain(app.windows())` 回收已关窗口会话，再保留「`windows()` 空 → `app.quit()`」。
- **位图层与外部打开也按窗口**：`App::paint_window` 记录当前渲染窗口，`paint_layer::plans_for` 取对应会话的 `transition.paint_plans`；主窗口关闭后单实例 IPC 用 `incoming_route` 选存活子窗口并 `focus_window(route)`，不再静默塞进不可见根会话。
- **链接分类归后端**：`aimio_workspace::links::open_target(raw, Option<&Path>) -> OpenTarget` 纯逻辑；`LocalFile` 仅允许文档目录内（canonicalize 前缀校验）且安全扩展名白名单（pdf/图片/纯文本等），可执行/脚本/快捷方式与逃逸路径拒绝（审计 36 Must 6）；app `hits::open_link_at` 只做分派（Url → 浏览器白名单；Anchor → 当前窗；Document → 队列；LocalFile → `open_in_default_app`；Ignored 静默）。

## 边界 / 刻意不做

- 子会话不写配置/最近打开、不同步主窗口后续设置变更；同一文件重复 Ctrl+点击开多个窗口（无去重）。
- 阅读页普通点击本地 Markdown 保持同窗口导航；本轮只改编辑页 Ctrl+点击。
- `App::paint` 回调不携带窗口信息，转场快照的取用靠 `paint_window` 显式记录；新增位图层消费方必须沿用该字段而非默认根 App。
- 外部打开路由只在当前存活窗口里选；若所有窗口都已关，由 `update` 的退出路径处理。

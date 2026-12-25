# P-065 cpui 多窗口 = 单 App 对象；文档子窗口需每窗独立 App 会话并按窗口分派生命周期

## 背景

编辑页 Ctrl/点击本地 Markdown 链接要求在 cpui 新窗口打开目标文档、不影响当前窗口编辑状态。cpui 所有窗口共用同一个 `App` 对象（`App::ui` 每窗口调用一次，`ui.window()` 区分），但 `App` 是整窗单会话结构（文档/编辑/侧栏/翻译全在周字段），直接把新窗口指向同一 `App` 会显示主窗口状态。

## 采用做法

- **每窗一份独立 `App` 作为子会话**：`doc_windows::DocWindows { pending, sessions: HashMap<Window, Box<App>> }`；`App::ui` 首按 `ui.window()` 查 `sessions`，命中即 `cpui::App::ui(child, ui)` 并 return；主窗口照旧走原 body，帧末 `drain` 兑现 `pending`（`ui.open_window(Window::named(("doc", id)), options)` + insert 子会话）。
- **子会话构造必须显式隔离**：`App::new(None, mock, config.clone(), None, None, provider.clone())` → `config_file = None`（子窗口保存配置/最近打开自动 no-op，避免与主窗口并发覆盖 `config.json`）、`startup_done = true`（跳过启动维护线程/配置规范化/未配置提示/IPC；子窗口不走 `single_instance::poll_incoming`）、`open_document(path)` 后 `layout = Preview`、`pending_anchor = anchor`、`offscreen_unlock = true`（复用 `poll_offscreen_unlock` → 解析就绪后 `toggle_lock()` 解锁进编辑页）。**不要**在 `Document::Loading` 时直接 `page_locked = false`：审计 35·8 的骨架期建编辑会话会把落地全文覆盖掉用户内容。
- **生命周期按窗口分派**：
  - `close_requested(window)`：非 MAIN 且命中子会话 → `handle_close_request(child)`；子窗口有脏时 `unsaved_dialog` 确认后走既有 `ui.request_close()`（只关当前构建窗口），再回调 `close_requested(window)` 放行。
  - `App::update` 是全局唯一的（不对每个窗口各调一次）：加 `doc_windows.retain(app.windows())` 回收已关窗口会话；保留「`windows()` 空 → `app.quit()`」。
  - 主窗口帧内 `open_window` 在本帧后由 runner 创建窗口，`update` 只在启动/waker/关窗后运行，不会在帧中误回收刚插入的会话。
- **链接分类归后端**：`aimio_workspace::links::open_target(raw, Option<&Path>) -> OpenTarget` 纯逻辑（单测），app `hits::open_link_at` 只做执行分派（Url → 浏览器白名单；Anchor → 当前窗跳转；Document → 新窗口队列；LocalFile → `open_in_default_app`；Ignored 静默）。本地文件打开用 `ShellExecuteW("open")` FFI（不经 shell；macOS `open` / Linux `xdg-open`），不新增依赖。

## 边界 / 刻意不做

- `App::paint` 回调不携带窗口信息，`custom_area` 的转场快照只服务主窗（子窗口导航转场不画快照，不影响文档渲染）。将来子窗口要用 `paint` 层须先按窗口分派。
- 主窗口关闭后仍有子窗口时，单实例 IPC 转交与 `focus_window(MAIN)` 仍落主 App（不可见）——保留现状，不重开主窗口。
- 子会话不写配置/最近打开、不同步主窗口后续设置变更；同一文件重复 Ctrl+点击开多个窗口（无去重）。
- 阅读页普通点击本地 Markdown 保持同窗口导航；本轮只改编辑页 Ctrl+点击。

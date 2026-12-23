# ADR-0012：系统文件对话框改由应用层 `rfd` 提供

> **已被 ADR-0022 取代（2026-12-23）：文件对话框回到 cpui 官方 `FileDialog`，删除 `rfd`。**

- 状态：已被 ADR-0022 取代
- 日期：2026-12-18
- 关联：[Q-161 方案 §4](../plans/q-161-cpui-official-alignment.md) ·
  [research/22 §3.2](../research/22-cpui-official-alignment.md) · [ADR-0007](ADR-0007-cpui-dependency-for-remote.md) ·
  [standards/02 附录 A](../standards/02-coding.md) · `third_party/cpui/AIMIO-MD-SNAPSHOT.md`

## 背景

1. 应用当前通过 cpui 内置的 `Ui::show_file_dialog` / `FileDialog` 打开“打开文件 / 另存为 / 导出到 / 选择文件夹”。
   其 Windows 实现是旧式 `GetOpenFileNameW` / `SHBrowseForFolderW`；我们曾给 `third_party/cpui` 的
   `platform/windows/file_dialog.rs` 打补丁，把选文件夹换成 `IFileDialog`（依赖额外 `windows` crate）。
2. 对照 Winc / plinth：两者均不在内置框架层选文件，而是在应用层直接调用 `rfd`（Windows 上是现代
   `IFileOpenDialog` / `IFileSaveDialog` COM 对话框，含选文件夹）。Winc 为 GPL-3.0，仅只读思路、禁止复制代码；
   plinth 为 Apache-2.0，可参考做法（线程内调用 `rfd`、`set_parent` 传主窗口、结果回传事件循环）。
3. `rfd` 在 Windows 上同步阻塞对话框线程并自行初始化/反初始化 COM（`src/backend/win_cid/utils.rs::init_com`），
   应用可在独立 `std::thread` 中调用，符合本仓禁 tokio 的并发模型；`FileDialog` 实现了 `Send`。

## 决策

引入应用层系统文件对话框模块，替换 cpui 内置文件对话框，并删除对应快照补丁：

1. **依赖**：`crates/aimio-app/Cargo.toml` 增加 Windows 目标依赖
   `rfd = { version = "0.15", default-features = false }`（锁定 0.15.4，与 Winc/plinth 同线；
   不启用 xdg-portal 等 Linux 默认特性）。按 standards/02 附录 A 登记并更新 `THIRD-PARTY-NOTICES.md`、`Cargo.lock`。
2. **模块**：新增 `crates/aimio-app/src/shell/dialogs.rs`（`shell/` 职责含文件对话框），状态挂 `App.dialogs`：
   - `Dialogs::open(ui, action, request)`：同一时刻只允许一个在途对话框；在 UI 线程构造 `rfd::FileDialog`
     （本地化标题、Markdown 过滤器、另存默认文件名、`set_parent(ui)`），起 `std::thread` 同步调用
     `pick_file` / `pick_folder` / `save_file`，经 `mpsc` 回传 `(动作, Option<PathBuf>)` 并用 `ui.waker()` 唤醒。
     取不到窗口句柄时 `rfd` 忽略 parent（不阻断）。
   - `Dialogs::take` 每帧在 `shell/prompts.rs::collect_results` 收割一次，沿用原动作路由：
     `open-file → open_document`、`add-folder → add_workspace`、`save-as → save_as`、`export-to → export_now`；
     取消/断连只清状态。
   - 调用点改走 `app.dialogs.open(...)`：`workspace/document.rs`、`files/save.rs`、`translate/translate_export.rs`、
     `shell/shortcuts.rs`、`workspace/sidebar/tree.rs`（含空态行）；键与动作语义不变。
3. **测试缝**：`boot::offscreen` 构造的 App 启用 mock 对话框（不调 `rfd`、不开真实 OS 窗），记录当前请求并暴露
   公开测试钩子（`Offscreen::dialog_request` / `Offscreen::choose_file_dialog`）；结果仍经同一 `mpsc` 通道与
   `collect_results` 收割，保持行为链路可测。`--mock-translator` 不影响对话框（仅 `offscreen` 启用 mock）。
4. **删除补丁**：`third_party/cpui/crates/cpui/src/platform/windows/file_dialog.rs` 恢复上游 0.4.0 原样
   （保留上游 `selected()` 修复），不再维护 `IFileDialog` 补丁；cpui 自带 `FileDialog` API 保留未删（未引用）。

## 备选与否决理由

- **继续用 cpui 内置 `FileDialog` + 本地 `IFileDialog` 补丁**：继续偏离上游快照，选文件夹依赖额外 `windows` 补丁，
  Windows 仍用旧式文件框；与 Winc/plinth 先例相反。否决。
- **应用层自己写 Win32 COM 文件对话框**：代码量/Windows 线程归属与前台上限细节远超需求；Winc 的规避方案是 GPL 代码
  只能读思路，plinth 直接采用 `rfd` 更省。否决。
- **`rfd` 异步 API**：需要异步运行时（tokio/async-std），违反本仓禁 tokio 的并发模型。否决。
- **保留旧 `ui.show_file_dialog` 作测试 mock**：生产/测试两套路径，且仍携带旧式文件框逻辑。否决。

## 后果

- 选文件/选文件夹升级为 Windows 现代 COM 对话框；快照少一个平台补丁文件（`platform/windows/file_dialog.rs` 归零）。
- 新增一个直接依赖 `rfd 0.15.4`（MIT）及其传递依赖，需随发布维护许可证记录；`Cargo.lock` 更新。
- 对话框在后台线程中模态运行（`IFileDialog::Show(owner)` 自动禁用主窗口），主 UI 不冻结；结果回传有
  `ui.waker()` 保证及时重绘。打开/取消脏草稿不自动写盘，行为同前。
- 已知限制：真实系统对话框无法在离屏 Harness 中验证，mock 只覆盖请求登记与结果路由；
  真实 Windows 弹出/父窗口/取消需实机走查（Q-161 W2 验收项）。

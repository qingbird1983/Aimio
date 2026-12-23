# ADR-0022：系统文件对话框回到 cpui 官方 `FileDialog`

- 状态：生效
- 日期：2026-12-23
- 关联：[ADR-0012](ADR-0012-file-dialogs-via-rfd.md)（取代） ·
  [research/32](../research/32-cpui-official-syntax-audit.md) · [research/22 §3.2](../research/22-cpui-official-alignment.md)

## 背景

1. ADR-0012 曾让应用层直接依赖 `rfd` 以获得 Windows 现代 COM 文件对话框，避开 cpui 0.4 的
   传统 `GetOpenFileNameW` / `SHBrowseForFolderW` 实现。
2. 2026-12-23 所有者确认 R1~R6 全面重构的决策：**严格对齐 cpui 官方默认实现**，不再保留自造视觉
   组件或应用层例外；界面观感与现有实现的少许偏差可接受（[research/32 §8](../research/32-cpui-official-syntax-audit.md)）。
3. 文件对话框因此回到官方 `ui.show_file_dialog(key, FileDialog)` +
   `ui.file_dialog_outcome(key)`，并删除 `rfd` 依赖。

## 决定

1. **删除 `rfd`**：`crates/aimio-app/Cargo.toml` 移除 Windows 目标下的 `rfd` 依赖及 `Cargo.lock`
   中的传递依赖。
2. **改用官方非阻塞 API**：`shell/dialogs.rs` 的 `Dialogs` 只保存在途动作 `active: Option<FileAction>`：
   - `Dialogs::open(ui, action, request)` 构造 `FileDialog::{open_file, open_folder, save_file}`
     （标题、Markdown 过滤、保存默认文件名），调用 `ui.show_file_dialog(action.key(), dialog)`；
     同一时刻只允许一个在途对话框。
   - `Dialogs::take(ui)` 每帧由 `prompts::collect_results(app, ui)` 收割：读取
     `ui.file_dialog_outcome(action.key())`，`Chosen` 取首条路径、`Cancelled` / `Unavailable` 清在途状态。
   - 调用点签名与路由逻辑不变（打开文件 / 添加文件夹 / 另存为 / 导出到 / 无工作区新建）。
3. **测试钩子保留**：`boot::offscreen` 启用 mock；`Offscreen::dialog_request` 返回在途 key，
   `Offscreen::choose_file_dialog` 注入选择结果，下一帧 `collect_results` 收割并走同一路由。

## 备选与舍弃

- **保留 `rfd` 作为例外**：与“按官方默认实现”的总决策冲突，增加一套平台线程/COM 代码与依赖。
- **应用层自写 Win32 COM 对话框**：更复杂且偏离官方默认，不采用。

## 后果

- 依赖更少；文件对话框完全由 cpui 平台层提供，跨平台行为随框架。
- Windows 上为官方传统文件对话框，观感较 `rfd` 旧；这是已确认接受的偏差。
- 真实系统对话框仍需在实机人工验证（Harness 只覆盖 mock 路由）；`Cancelled` / `Unavailable`
  统一按取消处理（保持旧行为）。

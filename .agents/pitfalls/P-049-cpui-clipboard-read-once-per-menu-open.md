# P-049-cpui 剪贴板文本只在菜单打开帧读一次并缓存

## 现象

2026-12-19 Phase-10 W3 新增 Harness 单测后，`cargo test -p aimio-app --lib` 并行运行时进程
以 `STATUS_HEAP_CORRUPTION`（0xc0000374）退出；`--test-threads=1/2/4` 全过，单跑全过。
崩溃发生在多个线程同时跑 `richtext::tests_w3` 时，无 Rust panic。

## 根因

编辑页右键菜单最初每帧无条件调用 `ui.clipboard_text()` 判断 Paste 是否可用——每个测试帧都
经 cpui Windows 平台层读系统剪贴板；多线程并行读剪贴板触发平台/依赖侧堆损坏。单线程无竞争
故稳定通过。

## 修复

- `MenuSystem::is_open_on(&Response)` 暴露菜单是否已打开；`richtext::command::context_menu`
  只在 **菜单将打开的那一帧**（`!is_open && canvas.secondary_clicked()`）读一次
  `ui.clipboard_text()`，缓存进 `RichEditorState.menu_clipboard`；菜单打开后续帧复用缓存，
  选择项/关闭后清空。非菜单帧不触碰系统剪贴板。
- 不要在每帧 `App::ui` 路径里无条件读/写系统剪贴板（含 editor 菜单的新增代码）。

## 预防

- 右键菜单的 Paste 可用态用“打开帧快照 + 缓存”，不要每帧查剪贴板。
- 若再次出现并行测试 `STATUS_HEAP_CORRUPTION`，先排查每帧系统 API（剪贴板等）跨线程调用，
  用 `--test-threads=8` 与单线程对照定位。
- **2026-12-28 Q-223 补**：只降频仍不够——并行测试多个线程同时开右键菜单（各读一次剪贴板）
  仍会偶发 `0xc0000374`（64 线程 ×30 轮复现 4 次）。应用层所有系统剪贴板读取统一走
  `ui::clipboard_text`（进程内 Mutex 串行；仅菜单打开/粘贴事件帧调用，开销可忽略），
  不要直接写 `ui.clipboard_text()`；修复后 64 线程 ×30 轮 0 崩溃。

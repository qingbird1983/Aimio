# P-044 应用层文件对话框（rfd）迁移的测试缝与 mock 开关

## 现象

2026-12-18 在 `test/cpui-0.4-upgrade` 执行 Q-161 W2（cpui `show_file_dialog` → 应用层 `rfd`）时遇到：

1. 原集成测试用 `harness.app` 访问 App，但 `common::open` 返回 `Harness<impl cpui::App>`，无法调用
   新增的应用层测试钩子；cpui 的 `output.file_dialog` / `ctx.input.file_dialog` 也不再触发。
2. `App.mock` 同时表示 `--mock-translator`（真实运行也允许），若把“不弹真实文件框”挂在 `mock` 上，
   会用错开关。
3. `rfd` 需要同时拿到父窗口和 display handle 才能 `set_parent`；`rfd 0.15.4` 与 cpui 0.4.0 都锁
   `raw-window-handle 0.6`，直接传 `&*ui` 可用，但 `rfd` 仅需在 Windows 目标依赖、`default-features = false`
   （Cargo.lock 仍会记 macOS 平台项 `block2`/`objc2-app-kit`，不参与 Windows 构建）。
4. 同时删掉未使用内置控件（Tabs/Collapsible/Breadcrumb/Tree/Table）本地样式补丁后，离屏图虽正常，
   但官方默认会把表格表头等文字恢复为 `muted_foreground`，与旧图有可见差异，必须重新出图目测并在交付里说明。

## 根因

- 测试依赖透传了 cpui 的 mock 通道，应用层接入新依赖后需自建“可注入结果”的边界；`impl Trait` 返回类型
  把钩子藏住了。
- `mock` 字段语义是翻译器开关，不是离屏/系统能力开关；离屏构造与真实 `--mock-translator` 是两个入口。

## 修复（已落地）

- `lib.rs` 增加 `pub struct Offscreen(App)` 包装并转发 `cpui::App::{ui,paint,close_requested}`，暴露
  `dialog_request()` / `choose_file_dialog()`；`boot::offscreen` 构造后显式 `app.dialogs.enable_mock()`。
- `shell/dialogs.rs` 采用“UI 线程构造 `rfd::FileDialog` + `set_parent(&*ui)`，后台 `std::thread` 弹窗，
  `mpsc` 回传 + `ui.waker()`，每帧 `collect_results` 收割”的模式；同时仅允许一个在途对话框。
- `common::open` 改为具体返回 `Harness<aimio_app::Offscreen>`；两条原 test 改走公开钩子并保留原语义。

## 预防

- 以后从 cpui 内置能力迁到应用层（文件对话框、托盘、菜单等）时：mock 开关必须挂在“离屏/测试构造”上，
  不复用业务语义的 `mock`；测试钩子通过具体公开包装类型暴露，不藏在 `impl App` 后。
- 依赖引入按 ADR-0012 + `standards/02` 附录 A + `THIRD-PARTY-NOTICES` 同步；删快照补丁后重跑
  `cargo xtask selfcheck --shots` 并目测离屏图，差异在 CHANGELOG/交接中写明。

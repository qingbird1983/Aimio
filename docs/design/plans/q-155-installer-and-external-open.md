# 方案：Q-155 首个可安装版本、`.md` 文件关联与外部单文件打开语义

- 状态：已验收（所有者实机安装验收通过，2026-12-18：安装、关联、外部打开收起侧栏全部通过）
- 日期：2026-12-18
- 关联：[roadmap §1.1](../roadmap/00-roadmap.md) · [standards/02 附录 A](../standards/02-coding.md) · cpui 官方文档 `docs/zh-CN/distribution.md`（路径见 `local/paths.md`） · 原版 Aimio `installer/aimio.iss`、`crates/aimio-app/src/app.rs`（`launch_file` 口径，路径见 `local/paths.md`）
- 何时读：构建/安装/卸载 Windows 安装包、改文件关联或外部单文件打开行为时。

## 1. 目标

1. **首个可安装版本**：产出 Inno Setup 6 安装包 `dist/aimio-md-0.1.0-setup.exe`，
   安装到 `{autopf}\Aimio-MD`，含开始菜单快捷方式与可选桌面快捷方式，卸载清理注册表关联。
2. **图标**：以 `briefs/aimio-logo-ink.svg` 的图标图形为唯一来源（去掉下方 `Aimio` 英文词标，
   裁成以图标为中心的方形画布），生成
   `crates/aimio-app/assets/brand/aimio-md.svg`（裁剪后的矢量源）、
   `aimio-md.ico`（多尺寸应用/安装包图标）与 `aimio-md.png`（cpui 窗口图标）；
   exe 版本资源由 `aimio-md/build.rs` 嵌入 `.ico`。
3. **本机 `.md` 文件关联**：安装后资源管理器右键 `.md` 可在「打开方式」选择 Aimio-MD，
   或经「属性 → 打开方式 → 更改 / 默认应用」设为 `.md` 默认程序；不强制抢占系统默认。
4. **外部打开单文档语义（修复）**：只有从外部（双击 / 文件关联 / 右键 Aimio-MD 打开 /
   命令行带文件 / 已运行实例收到转交文件）打开单个文档时，若配置
   `opened_file_hides_sidebar` 开启，则收起侧栏；应用内从侧栏、宫格、主页最近打开、
   文件对话框打开文档**不**收起侧栏。
5. **外部单文档不进入资料库**：不把其父目录加入工作区/资料库，只通过现有
   `remember_document` 进入 `config.recent`（主页「最近打开」）。
6. **已有实例时文件关联可用**：第二个实例把命令行路径经 Windows 命名管道转交给
   已运行实例后退出，由主实例按外部打开语义处理（不是弹「已在运行」挡回）。

不做：不强制改 Windows 10/11 默认程序（系统禁止静默抢占，只注册 ProgID / OpenWith /
Capabilities 供用户选择）；不接应用内更新 UI（保持 backlog）；不引入 cargo-packager
（本机已有 Inno Setup 6，沿用原 Aimio 安装器方案与 `aimio-update` 的静默安装假设）。

## 2. 打包与图标（参考 cpui 分发文档）

- 沿用 cpui 0.3 分发文档的发布口径：`[profile.release]` 已配置 `lto = "fat"` /
  `codegen-units = 1` / `strip = true`；本仓保留 `panic = "unwind"`（`aimio-md` 依赖
  `catch_unwind` 保护解析 panic）；`aimio-md/src/main.rs` 已有 release
  `windows_subsystem = "windows"`；窗口图标走 `Options::icon(Bitmap::from_png(..))`，
  应用图标 `.ico` 由 `build.rs` 嵌入 exe 资源与安装器 `SetupIconFile`。
- 用 cpui 文档的 `Options::app_id` 设置 `Aimio-MD`（Windows `AppUserModelID`），
  让任务栏识别应用身份与图标。
- 官方文档推荐 cargo-packager（NSIS/WiX）；本机未安装该工具，而原工程已有成熟的
  Inno Setup 6 脚本、本项目 `aimio-update` 的回退假设也是 Inno 静默升级；因此采用
  Inno Setup 6（`installer/aimio-md.iss`），随仓库附中文语言文件。
- 安装包资产：exe、`LICENSE`、`THIRD-PARTY-NOTICES.md`。
- 许可声明：安装目录附带 `THIRD-PARTY-NOTICES.md`，与 cpui 文档「发布之前」一致。

## 3. 文件关联（Windows 注册表，参考原版 aimio.iss）

`[Setup] ChangesAssociations=yes`，`[Registry]` 写入：
- `Software\Classes\Aimio-MD.md`（描述、默认图标、`shell\open\command` = `"{app}\aimio-md.exe" "%1"`）
- `Software\Classes\.md\OpenWithProgids` 增加 `Aimio-MD.md`
- `Software\Classes\Applications\aimio-md.exe`（FriendlyAppName、open command、SupportedTypes `.md`）
- `Software\Aimio-MD\Capabilities` + `Software\RegisteredApplications`（默认应用设置页可见）
- 全部值带 `uninsdeletekey` / `uninsdeletevalue`，卸载时清理。

## 4. 外部单文件打开语义与单实例转交

- 删除 `App::switch_to` 里无条件收起侧栏（根因：应用内任何切换都触发）。
- 新增 `App::open_external_file(path)`：按配置收起侧栏后走 `open_document`；不添加工作区，
  `remember_document` 只写 `recent`。首帧 `apply_startup` 的文件路径分支调用它。
- 应用内所有 `open_document` 调用方（侧栏、宫格、主页最近打开、文件对话框等）行为不变，
  不收侧栏。
- 单实例：`single_instance.rs` 增加 Windows 命名管道 `\\.\pipe\Aimio-MD-single-instance`。
  主实例在 `run()` 取得互斥后启动监听线程（`PIPE_REJECT_REMOTE_CLIENTS`，只接受本机连接），
  `App::ui` 每帧 `poll_incoming` 收割路径并用 `waker` 唤醒；第二实例带路径时先绝对化再
  `send_to_running`（短暂重试覆盖主实例启动窗口），成功即退出；无路径仍提示已在运行。
- 收到路径：文件 → `open_external_file`；文件夹 → `add_workspace`。
- 文案：`settings-open-hides-sidebar-desc` 改为说明「从外部打开单个文档（双击 / 文件关联）时
  自动收起侧栏」，中英文同步；不改设置在配置里的字段名。

## 5. 验收

- 单测：外部单文件打开收起侧栏、记 recent、不加工作区；应用内打开文档不收侧栏；
  命名管道收发路径（含中文）能到监听端。
- 门禁：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`。
- 产物检查：`cargo build --release -p aimio` 后 `ISCC.exe installer\aimio-md.iss`
  生成 `dist/aimio-md-0.1.0-setup.exe`，检查 exe 图标/版本资源。
- 所有者本机真实安装测试：安装后双击 `任意目录\doc.md`、右键 `.md` → 打开方式 →
  Aimio-MD、已运行时再次双击另一篇 md；确认侧栏按设置收起、应用内打开不收、外部文档
  只在主页最近打开出现、卸载后注册表关联清理。

## 6. 实施结果（2026-12-18）

- 产物 `dist/aimio-md-0.1.0-setup.exe`（6.32 MB，Inno Setup 6 编译成功）；exe
  ProductName/FileDescription=`Aimio-MD`，ProductVersion/FileVersion=`0.1.0`；抽取 exe
  图标确认只有图标图形、无 `Aimio` 英文词标。
- 自动化门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（首次 layout 1 条既有 flaky 重跑通过，复跑全绿）、
  Git Bash `check-size` / `check-secrets` 通过。
- 未执行：安装器真实安装（需 UAC），留待所有者本机安装验收。
- 验收结果（2026-12-18）：所有者本机真实安装验收全部通过——安装、`.md` 关联、
  外部打开收起侧栏均通过（「完美」）。

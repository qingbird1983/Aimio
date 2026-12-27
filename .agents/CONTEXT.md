# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-221 正名 Aimio / 关于页应用内更新 / CI + v0.1.0 测试版发布** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 顺序取下一项——Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；首次推送 GitHub `qingbird1983/Aimio`；发布 tag `v0.1.0`（测试版 prerelease）。
- **本轮 Q-221（2026-12-27）**：
  1. 应用身份正名 Aimio：产物 `aimio.exe`（bin `aimio`，build.rs ProductName/FileDescription = Aimio）；窗口标题/主页品牌 `Aimio`；配置/缓存根 `%APPDATA%\Aimio`（XDG `aimio`）；env 前缀 `AIMIO_*`；单实例管道 `Aimio-single-instance`；AppUserModelID `Aimio`；品牌资产 `assets/brand/aimio.{ico,png,svg}`；安装器 `installer/aimio.iss`（沿用原 Aimio AppId `{8E4C1F52-…}`、`{autopf}\Aimio`、ProgID `Aimio.md`，产物 `dist\aimio-{版本}-setup.exe`）。旧 `%APPDATA%\Aimio-MD` 不迁移。
  2. 关于页接线应用内更新：新增 `crates/aimio-app/src/settings/settings_update.rs`（`UpdateUi`/`UpdateState`：Idle/Checking/UpToDate/Available/Downloading/Downloaded/Installing/Failed；后台线程 + mpsc + Waker）；关于页 = 版本/许可证卡 + 「应用更新」卡（启动自动检查开关、检查更新/重试、新版本下载、进度条、安装并重启、dirty 拒绝、安装器启动后保存缓存/配置并 `ui.quit()`）；启动检查仅 release + `auto_check` + 非 mock + 有 `config_file`，延迟 2.5s 静默；`aimio-update` 新增 `default_download_dir()` = `%TEMP%\Aimio-update`。
  3. CI 与发布：`.github/workflows/ci.yml` 改 `windows-latest` 全门禁（fmt / clippy / check / test / check-size / check-secrets）；新增 `.github/workflows/release.yml`（push tag `v*` → release 构建 + Inno 安装包 → `gh release create`；v0.1.0 标题含「测试版」并 `--prerelease`）。
  4. 文档：新增 ADR-0024；README / AGENTS / 架构总览 / 规范 / UI 文档 / roadmap / CHANGELOG 同步。
- 方案/明细：[ADR-0024](../docs/design/adr/ADR-0024-rename-aimio-and-release-channel.md)。

## 本轮自验（2026-12-27，Q-221）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets **1263 passed / 0 failed / 1 ignored**（`tmp\test-openai-rename.log`）。
- `scripts/check-size --quiet` 通过（既有 2 项提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过（381 文件 × 8+2 模式）。
- 新增测试：`settings::settings_update::tests` 4 条（新版本/跳过/失败/manual 静默、字节格式）；既有主页品牌测试改断言 `Aimio`。
- 发布：推送 `git@github.com:qingbird1983/Aimio.git` main；CI 修复绿后推 tag `v0.1.0`，Release 工作流产出 `aimio-0.1.0-setup.exe`（prerelease）。实际结果以 GitHub Actions / Release 页为准。

## 风险 / 待留意

- 旧 `%APPDATA%\Aimio-MD` 不迁移；`%APPDATA%\Aimio` 与原 GPUI Aimio 历史目录同名（若本机有旧配置按现有配置加载逻辑处理）。
- 安装器 AppId 采用原 Aimio 的 GUID；旧 Aimio-MD 安装残留需手工卸载，且旧版注册的 `Aimio-MD.md` 关联不会自动清理。
- 应用内更新依赖 GitHub Release 资产的 `digest`（sha256）：发布后需确认 asset 带 digest，否则下载校验会报 `MissingDigest`。
- CI 并行偶发失败风险仍在（见 roadmap §3.1）；Windows runner 首次全量测试耗时较长。
- `settings/mod.rs` 已拆出 `settings_update.rs`（降低行数）；`ui/motion` 等既有约束不变。
- 悬停气泡/光标等 Q-220 约定不变（见上轮记录与 pitfalls）。

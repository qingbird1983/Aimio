# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-221 正名 Aimio / 关于页应用内更新 / CI + v0.1.0 测试版发布** · 分支 `main`
- 下一轮首项：**Q-205-A 动作注册表统一**（2026-12-27 两轮 grilling 定稿，方案见 [phase-25-action-registry.md](../docs/design/plans/phase-25-action-registry.md)）——新建 `aimio-actions` 真源 + app 同源收口 + 补齐导出/块动作可录制项 + T3 GUI-only 登记表；之后 Q-205-B（CLI `edit`/`export`/`batch`）、Q-206、长函数清理、测试债务。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）已推送 `main`；`v0.1.0` 测试版（prerelease）已发布。
- **本轮 Q-221（2026-12-27）**：
  1. 应用身份正名 Aimio：产物 `aimio.exe`（bin `aimio`，build.rs ProductName/FileDescription = Aimio）；窗口标题/主页品牌 `Aimio`；配置/缓存根 `%APPDATA%\Aimio`（XDG `aimio`）；env 前缀 `AIMIO_*`；单实例管道 `Aimio-single-instance`；AppUserModelID `Aimio`；品牌资产 `assets/brand/aimio.{ico,png,svg}`；安装器 `installer/aimio.iss`（沿用原 Aimio AppId `{8E4C1F52-…}`、`{autopf}\Aimio`、ProgID `Aimio.md`，产物 `dist\aimio-{版本}-setup.exe`）。旧 `%APPDATA%\Aimio-MD` 不迁移。
  2. 关于页接线应用内更新：新增 `crates/aimio-app/src/settings/settings_update.rs`（`UpdateUi`/`UpdateState`：Idle/Checking/UpToDate/Available/Downloading/Downloaded/Installing/Failed；后台线程 + mpsc + Waker）；关于页 = 版本/许可证卡 + 「应用更新」卡（启动自动检查开关、检查更新/重试、新版本下载、进度条、安装并重启、dirty 拒绝、安装器启动后保存缓存/配置并 `ui.quit()`）；启动检查仅 release + `auto_check` + 非 mock + 有 `config_file`，延迟 2.5s 静默；`aimio-update` 新增 `default_download_dir()` = `%TEMP%\Aimio-update`。
  3. CI 与发布：`.github/workflows/ci.yml` 改 `windows-latest` 全门禁（fmt / clippy / check / test / check-size / check-secrets；test 串行 `--test-threads=1`）；新增 `.github/workflows/release.yml`（push tag `v*` → release 构建 + Inno 安装包 → `gh release create`；v0.1.0 标题「Aimio v0.1.0 测试版」并 `--prerelease`）。
  4. 发布实测（2026-12-27）：
     - `main` 最新提交 `8ff4550`（`fix(update): discover releases including prereleases via releases list`）；CI run `52101149956` 全绿（10m1s）。
     - tag `v0.1.0` → `8ff4550`；Release run `52102321788` 成功；Release 页 <https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0>（标题 `Aimio v0.1.0 测试版`，`prerelease=true`，`draft=false`）。
     - 资产 `aimio-0.1.0-setup.exe`：8,414,377 B，digest `sha256:5226d6947b23f8ca34e7d500c09a6f7567f90a7aea73310358a5a97447095480`。
  5. 本轮过程中修复的缺陷（详见 CHANGELOG）：
     - `aimio-update` 更新源从 `/releases/latest` 改 `/releases?per_page=10` 列表并取最高版本（含 prerelease）——原接口排除 prerelease，唯一发布的 v0.1.0 测试版会 404/不可发现；新增列表解析单测。
     - 后台目录加载收割竞态：`harvest_dir_load` 先按 `is_finished` 清 pending 再统一 drain，避免刚送达结果随通道丢弃；每帧 `ui_inner` 主动 `poll_dir_load`。
     - Windows 8.3 短路径别名：`aimio-workspace::workspace_root_for_original` + `gallery::open` 兜底（canonicalize 匹配后仍写回工作区原始路径；深层目录用 canonical 相对层级）。
     - CI 稳定化：单测固定中文 locale；`svg` 光栅缓存测试改用唯一内容；layout 面包屑测试点 `Role::Link` 命中区并推进虚拟时钟；新增 `Offscreen::gallery_debug_state()` 诊断钩子。
  6. 文档：新增 ADR-0024；README / AGENTS / 架构总览 / 规范 / UI 文档 / roadmap / CHANGELOG 同步；`crates/aimio-update/README.md` 同步列表接口。
- 方案/明细：[ADR-0024](../docs/design/adr/ADR-0024-rename-aimio-and-release-channel.md) / [CHANGELOG](../CHANGELOG.md)。

## 本轮自验（2026-12-27，Q-221）

- 本地（短名 `%TEMP%` 模拟 CI 的 Windows 8.3 短路径）：`cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` **1268 passed / 0 failed / 1 ignored**（`tmp/test-short2.log`）；常规 `%TEMP%` 下同样全绿。
- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`scripts/check-size --quiet` 通过（既有 2 项提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过。
- 联网实测：临时 example 调 `aimio_update::fetch_latest`（真实 GitHub API）成功解析 `v0.1.0`（prerelease）+ asset digest，且当前版本判定非更新。
- CI：run `52101149956` 全绿（fmt/lint/check/test/check-size/check-secrets）。
- Release：run `52102321788` 成功（重建后的资产含更新列表接口修复）。

## 风险 / 待留意

- 旧 `%APPDATA%\Aimio-MD` 不迁移；`%APPDATA%\Aimio` 与原 GPUI Aimio 历史目录同名（若本机有旧配置按现有配置加载逻辑处理）。
- 安装器 AppId 采用原 Aimio 的 GUID；旧 Aimio-MD 安装残留需手工卸载，且旧版注册的 `Aimio-MD.md` 关联不会自动清理。
- 测试版渠道：应用内更新现在**包含 prerelease**（取最高版本），正式版发布后若要区分稳定/测试通道需另行设计；`/releases/latest` 对仅 prerelease 的仓库仍 404，应用内不走该接口。
- CI test 串行执行（约 10~16 分钟）；恢复并行前需继续排查共享全局状态/异步加载类测试（本轮已修 locale、SVG 缓存、目录收割竞态）。
- 工作区路径别名只在 `gallery::open` 兜底；`add_workspace`/启动配置仍按输入写法存路径（新增短名工作区通常与短名树一致）；其它入口若出现长短名失配再统一规范。
- `settings/mod.rs` 已拆出 `settings_update.rs`（降低行数）；`ui/motion` 等既有约束不变；Q-220 悬停气泡/光标约定不变。

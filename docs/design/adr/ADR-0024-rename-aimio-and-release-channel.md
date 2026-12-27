# ADR-0024 正名 Aimio 与发布通道

- 状态：生效
- 日期：2026-12-27
- 关联：[ADR-0001](ADR-0001-cpui-replatform.md) · [ADR-0007](ADR-0007-cpui-dependency-for-remote.md) · [roadmap §3 Q-098](../roadmap/00-roadmap.md)

## 背景

原 Aimio（GPUI 版）已停止开发维护。本仓此前以 **Aimio-MD** 作为临时应用名与原版并存；
现所有者要求正名为 **Aimio**（构建产物 / 安装显示名 / 数据目录 / 主页欢迎名称），
接通关于页的应用内更新，推送到 `qingbird1983/Aimio`，跑通 CI 后打 tag 发布 v0.1.0 测试版。

## 决定

1. **应用身份统一为 Aimio**：
   - 可执行入口 `aimio-md/` 产物 `aimio.exe`（bin 名 `aimio`）；窗口标题 / 主页品牌 = `Aimio`。
   - 配置与缓存根：Windows `%APPDATA%\Aimio`，XDG `$XDG_CONFIG_HOME/aimio` / `~/.config/aimio`；
     环境变量前缀 `AIMIO_*`；单实例互斥/管道 `Aimio-single-instance`；`AppUserModelID = Aimio`。
   - 安装器 `installer/aimio.iss` 沿用原 Aimio 身份（AppId、`{autopf}\Aimio`、显示名 Aimio、
     `.md` 关联 ProgID `Aimio.md`、`.ico`），产物 `dist/aimio-{版本}-setup.exe`。
   - 品牌资产 `crates/aimio-app/assets/brand/aimio.{ico,png,svg}`；crate 名保持 `aimio-*` 不变。
   - 旧 `%APPDATA%\Aimio-MD` 不迁移（临时名期间的本地配置）；新目录全新开始。
2. **关于页接通应用内更新**：设置 › 关于展示版本 / 许可证 + 应用更新卡（启动自动检查开关、
   手动检查 / 重试、新版本、下载进度、安装包就绪、立即安装并重启、失败原因）。协议 / 版本比较 /
   下载与 sha256 校验 / 静默启动升级复用 `aimio-update`；app 只做状态机与后台线程 + mpsc + Waker。
   release 构建、开启 `updates.auto_check`、非 mock 且存在配置文件时，启动延迟 2.5s 静默检查；
   手动操作走 toast 反馈；下载目录 `%TEMP%\Aimio-update`。
3. **CI 与发布**：`.github/workflows/ci.yml` 改 `windows-latest`（全门禁五连：fmt / clippy /
   check / test / check-size / check-secrets）；新增 `.github/workflows/release.yml` 在 push tag `v*`
   时构建 release + Inno 安装包并创建 GitHub Release（v0.1.0 标记 prerelease 测试版）。
   更新通道指向 `qingbird1983/Aimio` 的 GitHub Releases（资产命名与 `aimio-update` 约定一致）。

## 后果

- 旧 Aimio-MD 的本地配置 / 缓存不随正名迁移；旧版安装残留需用户自行卸载。
- `%APPDATA%\Aimio` 与原 GPUI Aimio 的历史目录同名：若本机存在旧配置，新应用按既有配置加载/迁移逻辑处理。
- tag 发布由 CI 自动产出安装包；GitHub Release 资产需保留 `digest`（sha256）供应用内更新校验。
- 名称修正涉及测试断言、安装脚本、文档与发布命令（`ISCC.exe installer\aimio.iss`）。

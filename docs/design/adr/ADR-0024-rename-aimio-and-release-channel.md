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
   release 构建、开启 `updates.auto_check`、非 mock 且存在配置文件时，启动延迟 2.5s 自动检查
   （2026-12-28 修订：发现新版本 toast 提示，无更新/失败仍静默）；检测先短超时直连、失败且
   配置代理时回退代理（`fetch_latest_resilient`，避开共享代理出口的 GitHub API 匿名限流 403），
   下载仍按代理配置走代理；手动操作走 toast 反馈；下载目录 `%TEMP%\Aimio-update`。
   更新查询走 GitHub 发布列表接口 `GET /releases?per_page=10`（跳过 draft、含 prerelease、
   按版本号取最高）；不以 `/releases/latest` 为源（后者排除 prerelease，测试版渠道不可发现）。
3. **CI 与发布**：`.github/workflows/ci.yml` 改 `windows-latest`（全门禁五连：fmt / clippy /
   check / test / check-size / check-secrets；test 串行 `--test-threads=1`）；新增
   `.github/workflows/release.yml` 在 push tag `v*` 时构建 release + Inno 安装包并创建 GitHub
   Release（v0.1.0 标记 prerelease 测试版）。更新通道指向 `qingbird1983/Aimio` 的 GitHub Releases
   （资产命名与 `aimio-update` 约定一致）。
   发布实测（2026-12-27）：main CI run `52101149956` 全绿；tag `v0.1.0` 指向 `8ff4550`，Release
   run `52102321788` 产出 <https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0>（标题
   `Aimio v0.1.0 测试版`，`prerelease=true`），资产 `aimio-0.1.0-setup.exe` 8,414,377 B，
   digest `sha256:5226d6947b23f8ca34e7d500c09a6f7567f90a7aea73310358a5a97447095480`。

## 后果

- 旧 Aimio-MD 的本地配置 / 缓存不随正名迁移；旧版安装残留需用户自行卸载。
- `%APPDATA%\Aimio` 与原 GPUI Aimio 的历史目录同名：若本机存在旧配置，新应用按既有配置加载/迁移逻辑处理。
- tag 发布由 CI 自动产出安装包；GitHub Release 资产需保留 `digest`（sha256）供应用内更新校验。
- 名称修正涉及测试断言、安装脚本、文档与发布命令（`ISCC.exe installer\aimio.iss`）。
- 应用内更新把 prerelease 也视为可用新版本（当前为测试版渠道）；正式版发布后如需区分稳定/测试通道再另行设计。
- CI test 串行运行（约 10~16 分钟）；恢复并行前需继续排查共享全局状态与异步加载类测试。
- Windows 8.3 短路径（如 CI `RUNNER~1`）与 canonicalize 长路径的别名由 `gallery::open` 兜底解析回工作区原始路径；旧配置短名工作区与其它入口的别名统一尚未做。

## 修订记录

- 2026-12-28：CI test 已恢复默认并行（Q-223，main CI `52210815813` 验证）；v0.1.1 正式版发布（tag `v0.1.1`）；应用内更新检测改直连优先 + 代理回退（`fetch_latest_resilient`），启动自动检查发现新版本 toast 提示。

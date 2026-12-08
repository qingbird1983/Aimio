# ADR-0012：应用内更新锁定 GitHub Releases 通道与应用内一键升级

- 状态：定稿
- 日期：2026-12-08
- 关联：[ADR-0002](ADR-0002-gpui-kit-ui-stack.md)（禁 tokio、HTTP 单客户端）· [ADR-0011](ADR-0011-release-gated-remote-ci.md)（发版流程）· roadmap Q-062 / Q-063 · installer/aimio.iss
- 取代：无

## 背景

v0.1.0 已通过 GitHub Release 分发 Inno Setup 安装包，但应用内没有任何更新机制，用户升级只能自行到 Release 页手动下载。roadmap Backlog「应用内更新」待立项。约束：应用层禁 tokio、HTTP 只允许 ureq 一个客户端（ADR-0002）；standards/01 §2 网络边界原定「只在 aimio-translate」；安装包是 Inno Setup（AppId 固定，同 GUID 覆盖重装即完成升级）；当前无代码签名；发布为里程碑制 semver tag `vX.Y.Z`。

## 决策

1. **更新源唯一为 GitHub Releases API** `https://api.github.com/repos/qingbird1983/Aimio/releases/latest`（自动排除 draft/prerelease）；tag `vX.Y.Z` 是版本真源，不自建更新服务器与清单文件。
2. **安装资产命名约定 `aimio-{version}-setup.exe`**：客户端按此模式在 assets 中定位下载目标；`installer/aimio.iss` 版本号改为 `GetVersionComponents()` 从 exe 读取前三段（Major.Minor.Revision）拼出 semver，消除硬编码同步。
3. **升级方式 = 应用内下载 + Inno 静默覆盖安装**：下载到临时目录并按 GitHub assets 的 `digest`（sha256）校验，用户确认后 spawn `aimio-{ver}-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /RESTARTAPPLICATIONS /NORESTART` 并退出应用；iss 显式 `CloseApplications=yes`，并在 `[Run]` 增设 `nowait runasoriginaluser skipifnotsilent` 确保应用先退出后静默升级完成仍以原用户权限自动重启。UAC 提权由 Inno 外壳（`asInvoker`）内部提权触发（`PrivilegesRequired=admin`）。
4. **启动自动检查默认开启**：可关（设置→关于开关）、debug 构建不自动查、检查失败完全静默；发现新版且未被用户跳过时弹对话框（立即更新 / 跳过此版本 / 下次再说，`skip_version` 持久化记忆）；「设置→关于」始终有手动检查按钮与行内结果展示。
5. **网络边界修订**：新增零 UI crate `crates/aimio-update`（协议 / 比较 / 下载 / 启动安装器），网络 crate 从「只在 aimio-translate」扩为「aimio-translate 与 aimio-update 各管其域」；依赖仅 ureq / serde_json / sha2（均在 workspace 准入清单内），版本比较手写实现不引 semver crate。

## 理由

- GitHub Releases 已是唯一分发渠道：`/latest` 免自建服务、免清单维护，tag 即版本真源。
- Inno 同 AppId 覆盖装是现成且经过验证的升级通道，避免自更新二进制替换（写自身文件、差异补丁）的复杂度与风险。
- 无签名现状下以「HTTPS 传输 + sha256 digest 校验 + 用户确认 + UAC」四层补偿完整性；伪装劫持需同时突破 GitHub HTTPS 与 digest。
- 版本比较手写：tag 格式受控（`vX.Y.Z` 三段整数），约 30 行即可，不值得为此过 standards/02 附录 A 新依赖准入。
- 备选否决：① 仅检测 + 跳转浏览器（体验断裂，用户重复手动流程）；② 自建更新服务/清单（多一套要维护的在线资产）；③ Tauri 式 updater 库（无适配 gpui 生态的成熟件，引入庞大依赖树）。

## 后果

- 检查频率受 GitHub 未认证限流约束（60 次/时/IP）——启动一次 + 手动触发远低于限额。
- setup.exe 无代码签名：浏览器手动下载仍有 SmartScreen 提示（既有现状不变）；应用内下载走 digest 校验缓解传输篡改。若后续引入代码签名证书，仅需在发布流程加签，通道协议不变。
- 应用内升级要求当前安装版场景（Program Files + Inno）；便携/绿色形态若未来出现，需按 `PrivilegesRequiredOverridesAllowed` 或另议通道。
- macOS/Linux 打包（Backlog）落地时复用查询与比较，下载资产按平台另行命名匹配。

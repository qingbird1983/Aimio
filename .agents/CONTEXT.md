# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**Q-064：修复启动自动检查更新不弹窗 + 新增全局网络代理**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **已发布版本**：`v0.1.1`（2026-12-09，tag `v0.1.1` → `b3f7991`，安装包 `aimio-0.1.1-setup.exe`）——
  所有者已实测完成「关于页手动检查 → 下载 → 校验 → UAC → 静默升级 → 自动重启」整条升级闭环；
  手验暴露了启动自动检查不弹窗缺陷并提出全局代理需求，本轮 Q-064 已修复并落地。
- **当前里程碑（`v0.2.0` / Unreleased）**：Q-064 已完成并本地提交，尚未推送 / 发版；
  现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、**Q-064 启动自动弹窗与走代理下载实测**
  （需安装本轮构建并在存在更高远端版本或开启代理时验证）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **修复启动自动检查不弹窗（Q-064）**：
  - 根因：`gpui_kit::open_window` 的窗口根视图是 `gpui_kit::base::Root` 而非 `App`，原 `update.rs`
    的 `window.window_handle().downcast::<Self>()` 恒返回 `None` 导致提前返回；
  - 修复：保留 `AnyWindowHandle`，异步检查完成后先用 `WeakEntity<App>::update` 更新状态机，
    发现未被跳过的新版再经 `window_handle.update(cx, |_, window, cx| this.update(cx, ...))` 弹窗；
    且开启自动代理时若尚未探测完会顺手探测再查 `/latest`。
- **全局网络代理（零新增第三方 crate，Q-064）**：
  - 根 `Cargo.toml` 为现有 `ureq 3.5` 开启 `socks-proxy` feature（空依赖，支持 HTTP/HTTPS/SOCKS4/SOCKS5）；
  - `aimio-config/src/proxy.rs`：新增 `ProxySettings { enabled, mode, address }`（容器级 `serde(default)`
    向后兼容，未升 FORMAT_VERSION）与 `normalize_proxy_address`（纯端口号 `7890` → `http://127.0.0.1:7890`）；
  - `aimio-update/src/proxy.rs`：`detect_local_proxy()` 按「Windows 系统代理（纯 `advapi32::RegGetValueW` FFI，
    支持单地址与分号多协议串）→ 环境变量 → 常见本地代理端口并行 SOCKS5/HTTP 协议探测」识别代理并报告来源；
  - `aimio-translate` 全链路接入代理（`OpenAiCompatible::with_proxy`、`build_free`、`fetch_catalog`），
    并由单测验证 `localhost`/`127.0.0.1`/`[::1]` 本地模型端点自动绕过代理直连 Ollama；
  - `aimio-app/src/settings_proxy.rs`：设置页「通用」新增「网络代理」分组（开关 / 自动识别与重新检测 /
    手动端口与实时规范化校验），全仓所有网络入口（更新检查与下载、翻译、测试连接、模型列表与目录拉取）统一走
    `App::effective_proxy()`；补齐 19 条中英文 i18n 文案。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  263 项全绿（较上轮 +8：地址规范化 2、配置持久化 1、Windows 代理串解析 1、本地 SOCKS5/HTTP 探测 2、
  Windows `RegGetValueW` FFI 实测 1、本地端点绕过代理 1）；`bash scripts/check-size` 与 `check-secrets` 通过；
  本机实测 `RegGetValueW` 零异常读出 Windows 系统代理 `127.0.0.1:7897`。
- **not run（待所有者手验 / 发版）**：真实 release 安装版启动 2.5 秒后自动弹更新对话框、设置 › 通用开启代理自动识别并走代理高速下载新版安装包、本地 Ollama 与远程翻译分别直连/走代理的真实联网表现。

## 下一步

1. 若所有者希望马上在真机验证「启动自动弹窗 + 走代理下载」，可按需再构建打包测试或发布 `v0.1.2`（需所有者明确指令再推送/发布）。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **`gpui_kit::open_window` 窗口根实体是 `Root`，不是 `App`**：异步回窗内操作严禁
  `window.window_handle().downcast::<App>()`（必返回 `None`）；必须保留 `AnyWindowHandle`，
  在 `handle.update(cx, |_, window, cx| ...)` 内再通过 `WeakEntity<App>::update` 访问 `App`。
- **`ureq 3.5` 默认 `Config::default()` 会自动吃进程环境变量代理**：当用户关闭代理或目标为本机地址时，
  必须显式调用 `.proxy(None)` 确保真直连；`socks-proxy` feature 零新 crate 依赖。
- **Win32 `HKEY_CURRENT_USER` 常量在 64 位下需符号扩展**：应写 `0x8000_0001_u32 as i32 as isize`，不可直接 `as isize`。
- **Inno 静默升级后自动重启**：应用调用 `run_installer` 后立即 `cx.quit()`，UAC 耗时期间旧进程已退完，
  必须靠 `[Run]` 的 `nowait runasoriginaluser skipifnotsilent` 按原用户权限重启。
- **ISPP 版本函数**：用 `GetVersionComponents(ExePath, A, B, C, D)` 拼三段 semver（返回值经变量转接判空）。
- **单源文件硬卡 600 行**：`app.rs`（596）、`more_menu.rs`（596）、`menu.rs`（596）、`gallery_card.rs`（599）均贴近红线，
  新功能必须拆伙伴模块。
- **release 构建**：用 `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` 控制内存峰值。

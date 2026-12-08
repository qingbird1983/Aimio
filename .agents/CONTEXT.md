# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**应用内自动更新（Q-062 / Q-063）——启动检查 + 更新对话框 + 一键升级闭环**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **本轮交付：应用内自动更新**（roadmap Backlog「应用内更新」立项落地）：
  - 新 crate `crates/aimio-update/`（GitHub Releases `/latest` 查询、手写 semver 比较、安装包
    流式下载 + sha256 digest 校验 + 取消、Inno 静默升级启动）——零新第三方依赖（ureq/serde_json/sha2 均已在树）；
  - 配置 `Config.updates: UpdateSettings { auto_check, skip_version }`（serde default 补齐，未升 FORMAT_VERSION）；
  - UI：`aimio-app/src/update.rs`（状态机 + 启动检查钩子 + 更新对话框 + 下载进度轮询）、
    `settings_about.rs`（自 `settings_pages.rs` 迁出 about 页并挂「应用更新」卡片）；
  - 发布联动：`installer/aimio.iss` 版本号改为 `GetVersionComponents` 自动读 exe（发版免手动同步），
    显式 `CloseApplications=yes` / `RestartApplications=yes`。
  - 文档先行已闭环：**ADR-0012**（更新通道锁 GitHub Releases、资产命名 `aimio-{ver}-setup.exe`、
    信任模型 HTTPS+digest+UAC）+ roadmap Q-062/Q-063 立项 + 决策日志一条（启动自动检查默认开与
    models.dev「仅手动拉取」不冲突）+ **standards/01 §2 网络边界修订**（更新网络收口 aimio-update）+
    根 AGENTS.md 仓库地图登记 aimio-update 行。
- **v0.1.0 已发布**：tag `v0.1.0` → `ac5d44b`；远端 CI 策略见 `ADR-0011`（发版前 `gh workflow run`）。
- 看板：`v0.2.0`/Unreleased 已完成 Q-059~Q-061 + Q-062/Q-063；现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- 遗留手验：Q-031（另存为落盘）、Q-039（免费源限流）、**Q-063 升级闭环真实手验**（见 roadmap §1.1，需所有者参与 UAC）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布仍须明确要求。

## 本轮完成了什么

- **Q-062**：aimio-update crate（14 项离线单测：版本比较 / 资产匹配 / JSON 解析 / pump 取消与哈希）+
  `UpdateSettings` 配置字段（2 项迁移测试）+ iss 自动版本（三段 semver，经 `GetVersionComponents`——
  `GetVersionNumbersString` 返回四段、`GetVersionNumbers` 仅 2 个 out 参数，两个坑实测踩过已绕开）。
- **Q-063**：启动自动检查（release 且开启时延迟 2.5s、debug/mock 跳过、失败静默）→ 发现未跳过的新版经
  `WindowHandle::downcast::<App>()` 回窗内弹对话框（`open_dialog` 内容闭包 `Fn(Dialog, &mut Window, &mut App)`
  每帧重渲，强 Entity 捕获读状态）→ 下载（`Arc<AtomicU64>` 进度 + 150ms 轮询）→ 安装（dirty 拦截 +
  `flush_before_close` + `cx.quit()`）；关于页卡片含开关 / 手动检查 / 进度 / 重试；i18n 27 条（zh/en）。
- **文件拆分**：`settings_pages.rs` 530→466 行（about 迁出）；`update.rs` 639→521 行（卡片迁至
  settings_about.rs）；`aimio-config/tests/config.rs` 619→~590 行（updates 测试独立 tests/updates.rs）。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 零警告；
  `cargo test --workspace --locked` 255 项全绿（较上轮 +19）；`bash scripts/check-size` 与
  `check-secrets` 通过；`cargo build --release -p aimio` + Inno 6.7.3 打包成功，
  产物 `dist\aimio-0.1.0-setup.exe`（iss 自动读取版本实测工作）。
- **not run（需所有者 / 真实环境）**：Q-063 升级闭环真实手验（降版本构建→安装→发现新版→下载→UAC→
  静默升级→自动重启）；跳过版本 / 断网静默 / 关开关零请求；`/latest` 真实联网请求。

## 下一步

1. **Q-063 真实手验**（步骤见 roadmap §1.1 遗留清单）：由所有者降版本构建 + 安装实测；UAC 弹窗需人工点确认。
2. **推送决策**：本地提交后是否推 `origin/main` 由所有者定（推送仍须明确要求）。
3. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于 v0.1.0（所有者确认后修订）。
4. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **ISPP 版本函数**：`GetVersionNumbersString` 返回**四段**（0.1.0.0）；`GetVersionNumbers` 只有 2 个 out；
  三段 semver 用 `GetVersionComponents(ExePath, A, B, C, D)`（宏返回值经变量转接再 `#if VerOK == ""` 判空，
  直接 `#if !GetVersionComponents(...)` 会报 "Wrong unary operator"）。
- **gpui 强/弱 Entity.update 返回值不同**：`WeakEntity::update` 返回 `Result`（配 `.ok()`），
  `Entity::update` 返回 `()`——对话框按钮回调里对强 Entity 加 `.ok()` 编译报错。
- **异步回 UI 拿 window**：`cx.spawn` 回调里 `this.update(cx, …)` 的 Context 无 window；
  弹对话框用 `window.window_handle().downcast::<App>()` 后 `handle.update(cx, |this, window, cx| …)`
  （`AppContext for AsyncApp` 已实现）。对话框内容闭包签名 `Fn(Dialog, &mut Window, &mut App)`，
  读状态靠捕获 `Entity<App>` + `read(cx)`。
- **gpui Progress::value 是 0–100 百分比**（不是 0–1 比例）。
- **原子写必须唯一临时名**；防抖任务关窗必全刷（`save.rs::flush_before_close`）——本轮 `install_update`
  已在退出前调用，新加防抖写盘记得同步加入。
- **单源文件硬卡 600 行**：`more_menu.rs`（596）与 `app.rs`（~605）贴近红线，补功能优先拆伙伴模块。
- **heredoc 追加到 UTF-8 源文件不可靠**（本轮 zh/en 文案追加静默失败，Python 显式读写才稳）；
  测试别扫系统临时目录（进程私有子目录）；发布顺序见 ADR-0011。

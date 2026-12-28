# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-230 验收通过 + v0.1.2 发布完成（含发布日志机制上线）** · 分支 `main`
- 下一轮首项：按惯例开工清点债务（roadmap backlog §3.1：17 个 200~299 函数清理、PDF 格式独立评估等；无未决验收项）。**发布日志惯例已机制化**：每次发布打 tag 前写 `.github/release-notes/{tag}.md`（新增项/修复项/优化项分节，按实际取舍），`release.yml` 存在该文件时自动用作 Release body；所有者 2026-12-29 明确要求，v0.1.2 起生效。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **v0.1.2 已发布（2026-12-29）**：Q-230 验收通过后所有者要求推送、CI 绿后打 tag。版本 0.1.1→0.1.2（`Cargo.toml`/`Cargo.lock`/exe 资源，`env!("CARGO_PKG_VERSION")` 自动跟随）；提交 `f0b392f`（版本号 + 发布日志机制 + v0.1.2 notes）；main CI run `52350886481` 全绿；tag `v0.1.2` 触发 release run `52353449424` 成功：[Aimio v0.1.2](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)（正式版，body 为手写发布日志），资产 `aimio-0.1.2-setup.exe` 8,481,585 B，`sha256:e441e526…3c541`；本地安装版 `dist\aimio-0.1.2-setup.exe` 8,501,318 B（FileVersion 0.1.2）。
- **发布日志机制**：`release.yml` 发布步骤优先用 `.github/release-notes/{tag}.md` 作 body（`--notes-file`），不存在回落 `--generate-notes`；v0.1.2 notes 按新增（Phase-27/28、Q-226、CLI 新能力）/修复（EXIF、update 403 与直连超时、缩略内存预算、缩放基准、in-place、链接目标、横滚贴底）/优化（stat 节流、护栏测试）分节。
- 已完成项：Q-230（审计 40 全 12 条，2026-12-29 验收）、Phase-28、Q-226、Phase-27、Q-224、Q-223、Q-222 等（细节见 CHANGELOG）。

## 自验（2026-12-29，v0.1.2 发布轮，证据分级）

- **passed**：本地门禁 `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`（117 targets，**1385 passed / 0 failed / 1 ignored**，版本号变更零影响）；`scripts/check-size` / `scripts/check-secrets`；release 构建 + 本地 ISCC 安装版（FileVersion 0.1.2 核实）；main CI run `52350886481` 全绿；Release run `52353449424` 成功，Release 页 body 与资产 digest 已核实。
- **skipped**：无。
- **failed**：直连 `git push` 与部分 `gh` 查询（GitHub 连接 reset/EOF）——**改经本机代理 `127.0.0.1:7897` 后全部成功**（`git -c http.proxy=… push`、gh 前 `export HTTPS_PROXY=…`；7890/10809/1080/8888 无监听）。
- **not run**：无。

## 风险 / 待留意

- 发布链路依赖代理 7897 可用；若失效按当轮环境重新探测本地代理端口（不进仓库）。
- Q-230 三项行为变化已随 v0.1.2 发布并经所有者验收封存：默认档装饰间距 +6.25%（有意修正）、EXIF 竖拍转正、应用内格式相对链接走子窗口（代码类脚本降险只读查看）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- check-size 常驻提醒：briefs(82>30)、tmp(521>20)、活文档账本（briefs/tmp 该清时开对齐会话）。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

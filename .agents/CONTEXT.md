# 会话交接接口

- 更新：2026-12-29 · 会话主题：**审计 40 落盘 + Q-230 修复轮实现完成（待所有者验收）** · 分支 `main`
- 下一轮首项：**Q-230 所有者验收**（重点实机走查：默认档排版观感应与 Phase-27 设计稿一致——表格块距/callout/Mermaid 卡距恢复现状大小；手机竖拍 JPEG 在查看器/缩略图应正立；图片目录滚动内存有界）。验收通过后按惯例主动重建安装版（版本 0.1.1 不升）并封存；push / 发布 / 建分支须所有者明确要求。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布。
- **审计 40 已落盘（2026-12-29，提交 `3bfe3ea`）**：[research/40](docs/design/research/40-ponytail-audit-2026-12-29.md)，基线 `1336e4f..177d9f2`（24 提交，Q-222 修复轮/Q-223/Q-224/v0.1.1/Phase-27/Q-226/Phase-28 之后）；4 路并行子代理 + 逐条亲核；Must 1 / Should 5 / Nice 6 共 12 条；39 号 20 条复核 19 闭环 1 部分闭环（残留 = 本轮发现 5）。门禁实测全绿（1357 passed 基线）。
- **Q-230 修复轮实现完成（2026-12-29，待验收）**：12 条全部落地——
  - Must 1 图片缩略预算（`ImageThumbs::enforce_bounds` 128 条/64MB + 在途 ≤8 + 每帧 stat 1s 节流，Nice 12 同文件）；
  - Should 2 typeset 缩放基准统一（`Typography::z()` 一处定义，18 处 `/16.0` + 4 处 `/14.0` 重定标；**默认档视觉恢复 Phase-27 承诺现状**——比 Phase-28 安装版装饰间距大约 6.25%，属有意修正）；
  - Should 3 update 无代理直连超时恢复 15s/30s（短超时仅在有代理可回退时用）；
  - Should 4 EXIF orientation（新增 `media/image/orientation.rs` 手写解析，2/3/4/6/8 转正；Pillow 生成 fixture 在 `crates/aimio-app/tests/fixtures/{plain,exif6}.jpg`；5/7 transpose 不支持留档）；
  - Should 5 CLI in-place 加 `state.changed` 判定（零 op 不再改写不保真原文）；
  - Should 6 / Nice 9/10 护栏测试（漂移锁 / rows warnings + next-path --base / bridge 拖拽闸，新门面钩子 `engage_block_drag`/`release_block_drag`）；
  - Should 11 链接目标升级（应用内格式走子窗口；**行为变化**：bat/cmd/ps1/js 链接从「不响应/交系统」降险为只读查看器显示；PDF 等仍交系统）；
  - Nice 7/8 CLI `--paragraph-spacing`（layout/scene + schema）与 `batch --summary`。
- 已完成项：Phase-28、Q-226、Phase-27、Q-224、Q-223、Q-222、Q-206、Q-205-A/B 等（细节见 CHANGELOG）。

## 自验（2026-12-29，Q-230 实现收尾，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`（117 targets，**1385 passed / 0 failed / 1 ignored**，基线 1357 → 1385，+28 新测试）；`scripts/check-size`（3 项既有提醒；EXIF 端到端外移 `md_base/exif_tests.rs` 后单文件 ≤600 行）；`scripts/check-secrets`（396 文件）；`xtask selfcheck --shots`（含默认档视觉目测）。
- **skipped**：无。
- **failed**：无。
- **not run**：实机验收（待所有者）、安装版重建（验收后按惯例执行）、`git push`（须所有者明确要求）。

## 风险 / 待留意

- **行为变化三项（验收时留意）**：① 默认档装饰间距恢复现状（与上一安装版相比约 +6.25%，是对 Phase-27 实现偏差的修正）；② EXIF 竖拍照片转正显示；③ 应用内格式相对链接改走子窗口 + 代码类脚本链接降险为只读查看。
- typeset `z()` 是装饰常量唯一基准（`render/typography.rs`），新增 typeset 几何禁止再写死除数（发现 2 的复发防线是 `z_base_matches_reading_default...` 断言）。
- `ImageThumbs` 预算常量在 `gallery/thumb/image.rs`（MAX_ENTRIES=128 / MAX_TOTAL_BYTES=64MB / MAX_IN_FLIGHT=8）；若嫌图片缩略逐出太紧可调常量。
- EXIF 5/7（transpose 类）不支持——真实设备几乎不产生，遇到时按 `apply_orientation` 的 `_` 分支原样显示；如需支持再立 backlog。
- check-size 常驻提醒：briefs(82>30)、tmp(520>20，含本轮 `tmp/q230-exif/` 与 `tmp/shots/`)、活文档（156>150）。
- 既有教训：P-072（拆函数同步算体量——本轮 EXIF 测试外移即此）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

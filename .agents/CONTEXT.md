# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Phase-28 多格式内容查看验收通过、安装版重建并封存** · 分支 `main`
- 下一轮首项：**按所有者指示选下一方向**（当前无进行中任务；roadmap §3.1 仅余「PDF 内容查看」候选，需先立项评估系统渲染器与依赖）。Phase-28 细节见 `docs/design/specs/phase-28/report.md` 与 roadmap §1.1/§4。
  本轮改动仅本地提交，**未推送**；push / 发布 / 建分支须所有者明确要求。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布。
- **Phase-28 多格式内容查看已验收封存（2026-12-29）**：Q-227 格式模型与多格式浏览面 / Q-228 文本·代码只读查看器 / Q-229 图片只读查看器全部落地；所有者实机走查 A1~A12 通过；安装版已重建（`dist\aimio-0.1.1-setup.exe` 8,497,720 B，2026-12-29 00:07:43；`target\release\aimio.exe` 22,766,592 B，00:07:32；3m55s + ISCC 4.229s；仅本地，未推送）。
  - 口径提醒：新增格式默认不勾（只默认 `.md`），设置 › 显示为按钮 + 弹窗按文档类/代码类/图片类勾选；未开放格式（bmp/ico/avif/tiff/heic、mdx、音视频、压缩包）不在表内；非 Markdown 一律只读查看器（`Document::Viewer` + `workspace/viewer/`），不编辑/保存/翻译/双栏，只读门控集中 `is_read_only_viewer()`/`is_text_viewer()`；图片查看器初始单档 2560 长边解码（无二次重解码），滚轮/按键/拖动用整窗原始输入判定。
- 已完成项：Phase-27、Q-226、Q-224、Q-223、Q-222、Q-206、Q-205-A/B 等（细节见 CHANGELOG）；v0.1.1 已发布。

## 自验（2026-12-29，Phase-28 验收收尾，证据分级）

- **passed**：Phase-28 实现轮已通过 fmt / clippy `-D warnings` / 全量测试（117 targets，1357 passed，0 failed，1 ignored）/ check-size / check-secrets / govern verify；本轮文档同步后复跑 `scripts/check-size`、`scripts/check-secrets`、`govern.py verify`（结果见提交说明/终答）；release 构建与 ISCC 安装包成功。
- **skipped**：无（所有者实机验收已通过）。
- **failed**：无。
- **not run**：`git push` / 发布（须所有者明确要求）。

## 风险 / 待留意

- 图片查看器高倍放大清晰度受 2560 单档与核心 SVG 光栅上限（2× 固有尺寸/单边 4096/8M 像素）约束；后续若需要二次高清重解码或多图切换再立 backlog。
- 图片查看器滚轮/按键/拖动用整窗原始输入判定；若以后在查看器页叠加输入浮层须重核输入归属与门控。
- 文本查看器 a11y 名称沿用「Markdown 源码编辑器」；仅读不改。
- check-size 常驻提醒：briefs(82>30)、tmp(>20，另有本轮截图 `tmp/phase28-shots/`)、活文档（156>150，含本阶段 report.md）。
- 既有教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

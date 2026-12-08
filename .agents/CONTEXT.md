# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**v0.1.0 全仓代码审查与修复意见文档沉淀**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**（2026-12-08 已从 T1 升级完成）。
- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（远端 CI run 48047595056 全绿），
  GitHub Release `https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0`（资产 `aimio-0.1.0-setup.exe`）。
- **远端 CI 策略（`ADR-0011`）**：平时向 `main` 的小推送不触发远端 CI；仅发布版本前通过 `gh workflow run ci.yml --ref main`（或 `release/**` / PR）运行远端 CI，全绿后再打 tag 发版。
- **代码审查报告已定稿**：`docs/design/research/01-v0.1.0-code-audit.md`（基于 `afd36bb`），识别 13 项必须修复、7 项应该修复与 8 项次要瑕疵，给出 3 批分阶段修复路线（总精简空间约 -230 行代码、-0 依赖）。
- **看板状态（`docs/design/roadmap/00-roadmap.md`）**：v0.1.0 任务已折叠进 §1.2；§1.1 当前里程碑（`v0.2.0` / Unreleased）待领下一批任务（新单从 Q-059 或 Phase 起）；现存 25 条 Backlog、12 条轻量决策、9 条活跃风险。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源限流表现与真实模型长文翻译质量）。
- git：提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **v0.1.0 全仓代码审查（`ponytail-audit`）**：深读核心 crate 与应用层（`aimio-config` / `aimio-md` / `aimio-translate` / `aimio-app` / `xtask` / `installer`），跑通工作区测试基线（211 项单测 + 2 项 doctest 全绿），定位 20 项主要问题与 8 项次要问题（最高优：停止翻译后被窗口翻译立刻重启、免费源切换 `"free:"` 前缀不匹配永远失败、HTML `<img>` 解析遇 `<img ... / >` 死循环、Google 长文切分遇非 ASCII 空白 panic、多窗口固定 `.aimio-tmp` 并发损坏配置、清缓存误删 `models-dev.json`、空流式译文入缓存）。
- **沉淀审查报告与修复意见**：写入 `docs/design/research/01-v0.1.0-code-audit.md` 并在 `docs/design/README.md` 登记入口；无 Rust 代码变更。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo test --workspace --locked`（211 项单测 + 2 项 doctest 全绿）；`bash scripts/check-size` 与 `bash scripts/check-secrets` 全过；`01-v0.1.0-code-audit.md` 行数在 300 行账本限额内。
- **not run**：未运行 GUI 真实窗口交互、真实联网请求、`cargo build --release` 与 Inno Setup 打包。

## 下一步

1. **优先止血修复**：按 `docs/design/research/01-v0.1.0-code-audit.md` §5 在 `00-roadmap.md` 开 Q-059+ 任务，优先修复第 1 批高危项（`#01`–`#08`），再推进第 2 批文件/交互闭环与第 3 批长文档性能及瘦身（按 `standards/07` 先补复现测试）。
2. **文档债提醒**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 内容滞后于 v0.1.0（需所有者确认后修订）。
3. **手验遗留**：Q-031（另存为 / 导出到落盘）、Q-039（免费源限流与真实模型长文翻译）。
4. **清理债务**：`briefs/` 与 `tmp/` 文件数超软上限，待沉淀后清理；历史自动加入的工作区待所有者确认；首次 `standards/09` 例行复查在 T2 后第一个实现阶段收尾执行。

## 坑与注意

- **看板防膨胀纪律**：状态列绝不写实测毫秒数、文件清单或命令输出；里程碑发版后将当批任务折叠进 §1.2；已收 Backlog 直接移出。
- **ADR 立项先过门槛**：小决策继续记 roadmap §4 轻量决策日志，不滥立 ADR；推翻旧 ADR 须写新 ADR 并标注取代关系。
- **测试别扫系统临时目录**：断言"没有残留文件"必须先在 `temp_dir()` 下建进程私有子目录，只扫该目录。
- **CI 失败先看 `gh run view <id> --log-failed`**：`test result: FAILED` 和 `panicked at` 才是真失败点。
- **发布顺序（ADR-0011）**：push main → `gh workflow run ci.yml --ref main` → 远端 CI 全绿 → 打 annotated tag → push tag → `gh release create`。
- **目录跳转与滚动**：目录跳转用 `block_ranges.partition_point` 映射到预览 `ListState` + `smooth_scroll`，不用 `reveal_range`；悬浮卡片高度必须显式给；打开/收起按钮必须同心。
- **通知层必须 absolute**：包 `div().absolute().inset_0()`，项目用 base `Root`。
- **文件参数 ≠ 工作区**：启动参数或文件对话框打开单个文件时只打开，绝不 `add_workspace`。
- **配置兼容性**：`Config` 新增字段必须 `#[serde(default)]` 并同步 `from_v1` / `LegacyConfig`。
- **改名 / 移动必须走 `rewrite_path_prefix`**：同步当前文档、`Document.name`、recent、expanded、宫格栈与子文档缓存。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM）；视觉任务先读 `docs/design/ui/visual-baseline.md`。
- **构建与脚本**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`；`check-size` / `check-secrets` 在本机用 Git Bash。
- **发行包**：停 `aimio.exe` → `cargo build --release -p aimio` → `ISCC.exe installer\aimio.iss` → 核对 `dist/` 产物（不入库）。

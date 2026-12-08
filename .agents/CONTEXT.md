# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**路线图看板 `00-roadmap.md` 核对更新与去流水账整理**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**（2026-12-08 已从 T1 升级完成）。
- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（远端 CI run 48047595056 全绿），
  GitHub Release `https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0`（资产 `aimio-0.1.0-setup.exe`）。
- **看板状态（`docs/design/roadmap/00-roadmap.md`）**：
  - 已启用「里程碑折叠制」防流水账：v0.1.0 的 Q-001~Q-058 已按能力域折叠进 §1.2 里程碑摘要（8 行）；§1.1 当前里程碑（`v0.2.0` / Unreleased）待领下一批任务（新单从 Q-059 或 Phase 起）。
  - §3 Backlog 已核对清零 15 项已实现条目并修正 3 项半过时条目，现存 25 条真实待办/顺延项（含 Q-038 目录联动收尾项）。
  - §4 轻量决策日志与 `ADR-0001`~`ADR-0010` 去重并清掉已推翻历史过程，保留 12 条现行轻量决策；§5 风险簿仅保留 9 条真实活跃风险。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源限流表现与真实模型长文翻译质量）。
- git：提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（`00-roadmap.md` 核对与防膨胀）

- **看板去流水账（§1）**：将原 58 行 / 45 KB 含详细实测流水的 Q-001~Q-058 折叠为 v0.1.0 里程碑摘要（8 行 + 设计文档与 CHANGELOG 指针），立下「里程碑发布后折叠归档、状态列只写结论与去向」的规则；Q-038 主体已随 v0.1.0 交付，其 §10.2 未完收尾项转入 Backlog。
- **Backlog 逐项核对（§3）**：清除 15 项已实现项（含数学公式 Q-042、Mermaid Q-043、目录导航 Q-032/044/057、代码高亮 Q-041、表格译文直出 Q-030、侧栏拖宽 Q-022、文件对话框 Q-031、品牌图标窗口/打包接线 Q-054 等 9 条原误标待办/部分收项，及 6 条原标已收未清理项）；修正 Toast/进度条、宫格/列表视图、README 同步等 3 条过时描述；补录 `phase-5/7/8` 及 Q-018 遗留项，分类整理为 25 条现役待办。
- **决策日志与风险簿瘦身（§4 / §5）**：移除已进 ADR 或已被推翻的历史返工流水（含旧 `reveal_range` 与毛玻璃四次返工过程）及已消除风险，全文从 297 行 / 101 KB 精炼至 124 行 / 16.6 KB。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`bash scripts/check-size` 与 `bash scripts/check-secrets` 全过；`00-roadmap.md` 行数 124/300、30 处相对链接核验零断链。
- **not run**：本次无 Rust 代码变更，未重跑 `cargo test` / `cargo build --release`。

## 下一步

1. **文档债提醒**：`docs/design/ui/pages.md` 同样滞后（仅记到 Q-032，缺目录页边面板/模型页/翻译页/右键菜单等，且若干已验收项仍标 L1），可视需要开一轮同步；`README.md` 内容也滞后于 v0.1.0（需所有者确认后修订）。
2. **手验遗留**：Q-031（另存为 / 导出到落盘）、Q-039（免费源限流与真实模型长文翻译）。
3. **清理债务**：`briefs/` 与 `tmp/` 文件数超软上限，待沉淀后清理；历史自动加入的工作区待所有者确认。
4. **下一里程碑**：从 `00-roadmap.md §3` 认领下一批任务（架构级或新依赖走 Phase 轨，常规走 Q-059+）；首次 `standards/09` 例行复查在 T2 后第一个实现阶段收尾执行。

## 坑与注意

- **看板防膨胀纪律**：状态列绝不写实测毫秒数、文件清单或命令输出；里程碑发版（打 tag）后将当批任务整体折叠进 §1.2；已收 Backlog 直接移出而非标「已收」留表；已进 ADR 或被推翻的决策不留在 §4。
- **ADR 立项先过门槛**：小决策继续记 roadmap §4 轻量决策日志，不滥立 ADR；推翻旧 ADR 须写新 ADR 并标注取代关系。
- **测试别扫系统临时目录**：断言"没有残留文件"必须先在 `temp_dir()` 下建进程私有子目录，只扫该目录；否则 Windows 上并行测试 `.aimio-tmp` 会让 CI 随机红。
- **CI 失败先看 `gh run view <id> --log-failed`**：`test result: FAILED` 和 `panicked at` 才是真失败点。
- **发布顺序**：push main → CI 全绿 → 打 annotated tag → push tag → `gh release create`。
- **目录跳转与滚动**：目录跳转用 `block_ranges.partition_point` 映射到预览 `ListState` + `smooth_scroll`（`scroll_by`），不用 `reveal_range`；悬浮卡片高度必须显式给；打开/收起按钮必须同心。
- **通知层必须 absolute**：包 `div().absolute().inset_0()`，项目用 base `Root`。
- **文件参数 ≠ 工作区**：启动参数是文件时只打开，绝不 `add_workspace`。
- **配置兼容性**：`Config` 新增字段必须 `#[serde(default)]` 并同步 `from_v1` / `LegacyConfig`。
- **改名 / 移动必须走 `rewrite_path_prefix`**：同步当前文档、`Document.name`、recent、expanded、宫格栈与缓存。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM）；视觉任务先读 `docs/design/ui/visual-baseline.md`。
- **构建与脚本**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`；`check-size` / `check-secrets` 在本机用 Git Bash。
- **发行包**：停 `aimio.exe` → `cargo build --release -p aimio` → `ISCC.exe installer\aimio.iss` → 核对 `dist/` 产物（不入库）。

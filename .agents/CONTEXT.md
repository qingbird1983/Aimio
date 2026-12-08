# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**治理体系升级 T1 → T2 标准级**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**（已于 2026-12-08 从 T1 升级完成，触发信号：多 crate 结构 + `v0.1.0` 正式发布 + `docs/` 25 篇）。
- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（远端 CI run 48047595056 全绿），
  GitHub Release `https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0`（资产 `aimio-0.1.0-setup.exe`）。
- 看板 Q-001~Q-058 已全部补齐「类型」列，§2 升级为 **Phase / Q 双轨**；历史难逆转决策已归并迁移为 `ADR-0001`~`ADR-0010`。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源真实翻译）、Q-038 余项（模型别名、按模型连通性）。
- git：提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（T1 → T2 升级）

- **规范全文与执行器**：替换 `standards/02`（保留 Rust 门禁表与附录 A 依赖准入表）、`standards/04`（保留 `target/` ≤ 20GB 与 `sccache` ≤ 8GiB 缓存治理）、`.github/workflows/ci.yml` 与 `scripts/check-size`（活文档软上限 150、账本不计上限、保留 `! -path "*/vendor/*"` 与 `docs/design/adr/` 扫描）。
- **新增 T2 规范与区域**：新增 `standards/{00-governance-index,05,06,07,08,09}.md`（保留「产品流程先行」立规）、删除 `00-lite-governance.md`；新增 `docs/README.md`、`docs/AGENTS.md`、`docs/glossary.md`、`docs/architecture/_TEMPLATE.md`、`docs/design/{adr,specs,research}/` 及 `plans/_phase-template.md`。
- **ADR 迁移与入口合并**：迁移 `ADR-0001`~`ADR-0010` 并建全 `docs/design/adr/README.md` INDEX；合并根 `AGENTS.md`（补仓库地图、区域路由、新增 `crates/aimio-app/AGENTS.md`）、`00-roadmap.md`（加类型列、双轨流程、决策日志 `→ADR-NNNN` 追溯、修 4 处 `plans/` 相对路径）与 `README.md`「更多文档」分区表；清理 `.upgrade-tmp/` 并登记 `CHANGELOG.md`。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`bash scripts/check-size`（活文档 31/150、ADR 账本 10 篇）、`bash scripts/check-secrets`（3206 文件）、`docs/design/standards/` 恰好 00~10 连续 11 篇且无 `00-lite-governance.md` 残留、全仓零旧引用；`govern.py verify` 确认残留 0 / 占位符 0 / 本次改动断链 0（verify 另对 gitignore 的 `tmp/` `data:image` 与 `phase-6` 反引号内 `](…)` 语法示例误报 3 处）。
- **not run**：本次无 Rust 代码变更，未重跑 `cargo test` / `cargo build --release` 与安装包制作。

## 下一步

1. T2 日常提醒：**ADR 立项先过四门槛**（难逆转 / 跨阶段 / 资源安全 / 否决备选，见 `adr/README.md`），架构级或新依赖任务走 **Phase 轨**，常规任务走 **Q 轨**；首次 `standards/09` 例行复查在 T2 后的第一个实现阶段收尾执行。
2. 手验遗留：Q-031（另存为 / 导出到落盘）、Q-039（免费源真实翻译）。
3. 清理债务：`briefs/` 89 文件与 `tmp/` 168 文件超软上限，待沉淀后清理；历史自动加入的工作区待所有者确认；README「使用」段仍含部分旧交互表述（backlog），待所有者确认或下轮里程碑修订。
4. 下一里程碑按 roadmap backlog 领任务或启动 re-grilling（`govern.py grill`）。

## 坑与注意

- **ADR 立项先过门槛**：小决策继续记 roadmap §4 决策日志，不滥立 ADR；推翻旧 ADR 须写新 ADR 并标注取代关系。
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

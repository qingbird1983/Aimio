# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**v0.1.0 全仓代码审查缺陷三批全量修复 Q-059 ~ Q-061**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**（2026-12-08 已从 T1 升级完成）。
- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（远端 CI run 48047595056 全绿），
  GitHub Release `https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0`（资产 `aimio-0.1.0-setup.exe`）。
- **远端 CI 策略（`ADR-0011`）**：平时向 `main` 的小推送不触发远端 CI；仅发布版本前通过 `gh workflow run ci.yml --ref main`（或 `release/**` / PR）运行远端 CI，全绿后再打 tag 发版。
- **审查缺陷全量闭环**：`docs/design/research/01-v0.1.0-code-audit.md` 记录的全部 13 项必须修复、7 项应该修复与 8 项次要瑕疵已通过 `Q-059`（`abcfe88`）、`Q-060`（`221b0e4`）、`Q-061`（`522a1df`）全部修复并入本地主线（未推送）。
- **看板状态（`docs/design/roadmap/00-roadmap.md`）**：`v0.2.0` / Unreleased 已完成 Q-059、Q-060、Q-061 三单；现存 25 条 Backlog、12 条轻量决策、9 条活跃风险。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源限流表现与真实模型长文翻译质量）、以及本轮 Q-059~Q-061 的桌面 GUI 交互手验（停止翻译、免费源切换、宫格重命名、快捷键切译文、本地 Ollama 连接）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **Q-059（第 1 批高危止血 `#01`–`#08`，commit `abcfe88`）**：停止翻译防 `pump_window_translation` 立刻重启并清理换文档残留取消态；去 `"free:"` 前缀修通免费源切换；修复 `parse_img_tag` 孤立 `/` 死循环；修复 Google 长文按多字节空白切分 panic；在 `aimio-config::write_atomic` 与 `aimio-translate` 统一进程唯一临时名并消除重复；清译文缓存跳过 `models-dev.json`；大模型 SSE 空正文报 `ProviderError::Protocol` 不入缓存；大纲滚动顶行索引收界防越界。
- **Q-060（第 2 批文件与交互闭环 `#09`–`#14`、`#19` + `M1`/`M3`/`M4`/`M6`，commit `221b0e4`）**：拆出 `file_ops_fs.rs` 实现目录改名/移动/删除同步子文档缓存（纯路径不白读 JSON）及 Windows 仅改大小写第二步失败回滚；`flush_before_close` 一并刷 `settings_save_task`；快捷键与「更多」菜单切译文统一走 `toggle_translation`；宫格 `rescan_workspaces` 失效缓存且 `RebuildKey` 纳入 `scan_generation` 与当前目录、保留带点文件夹名；「打开文件 / 另存为」不再把目录写入工作区；合并单工作区移除逻辑；高级设置校验出错自动展开、`AIMIO_MODEL` 进 `cache_scope`、非法快捷键配置统一回退默认绑定。
- **Q-061（第 3 批长文档性能、免费源保护与瘦身 `#15`–`#18`、`#20` + `M2`/`M5`/`M7`/`M8`，commit `522a1df`）**：大纲条目加入 `OutlineList` 缓存且关闭态不重建、原文模式直出原文标题；新增 `render_blocks_for_key` 实现 150ms 流式刷新仅重渲命中块；窗口与定向翻译按 `unit.key()` 去重；修复免费源保护器 `<...>` / `$10...$99` 误吞与 `split_long` 回退字数重置；清理零调用死代码与 `MarkdownImagePlugin` 死分支，拆出 `translate_export.rs` 守住 600 行单文件线；接通 `ProviderProfile::effective_api_key`（`key_env` 生效）与本地端点（`localhost`/`127.0.0.1`）免 API Key，并补齐公式 SVG 缓存上限/Windows 中文字体回退、设置页唯一元素 ID 及 Frontmatter 内容哈希状态键。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、`cargo clippy --workspace --all-targets -- -D warnings` 全零警告；`cargo test --workspace --locked` 共 236 项单测 + 2 项 doctest 全绿（较基线 211 项净增 25 项复现与回归测试）；`bash scripts/check-size` 与 `bash scripts/check-secrets` 全过（含新增文件单文件 ≤ 600 行）。
- **not run**：未运行 GUI 真实窗口手工交互（停止翻译、设置页切换免费源、宫格改名刷新、`Ctrl+T` 切译文、本地 Ollama 实连）、真实联网请求、`cargo build --release` 与 Inno Setup 打包。

## 下一步

1. **GUI 手工抽验 & 推送决策**：由所有者或下轮启动桌面窗口对 Q-059~Q-061 关键交互做一次快速冒烟（`cargo run -- tmp/samples/sample.md --mock-translator` 等），确认是否推送本地提交至 `origin/main`。
2. **文档债提醒**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 内容滞后于 v0.1.0（需所有者确认后修订）。
3. **手验遗留**：Q-031（另存为 / 导出到落盘）、Q-039（免费源限流与真实模型长文翻译）。
4. **清理债务**：`briefs/`（89>30）与 `tmp/`（168>20）文件数超软上限，待沉淀后清理；历史自动加入的工作区待所有者确认；首次 `standards/09` 例行复查在下一个 Phase 阶段收尾执行。

## 坑与注意

- **看板防膨胀纪律**：状态列绝不写实测毫秒数、文件清单或命令输出；里程碑发版后将当批任务折叠进 §1.2；已收 Backlog 直接移出。
- **原子写必须唯一临时名**：全仓统一用 `aimio_config::write_atomic`（`aimio-translate` 内部共用 `cache::write_atomic`），临时名 `.{file}.{pid}.{seq}.aimio-tmp`，禁止固定 `.aimio-tmp` 互踩。
- **防抖任务关窗必全刷**：新增防抖写盘 `Option<Task>` 时同步加入 `save.rs::flush_before_close`，用按位或 `|` 避免短路漏 `take()`。
- **停止翻译与窗口化续译**：取消令牌置位后 `pump_window_translation` 不得自动续译；换文档 `switch_to` / `clear_document` 取消旧任务后须立即替换为新 `CancelToken`，防止污染新文档。
- **单源文件硬卡 600 行**：补单测或加功能前留心大文件行数（`more_menu.rs` 当前 596 行接近红线），超限优先按职责拆分至伙伴模块。
- **测试别扫系统临时目录**：断言"没有残留文件"必须先在 `temp_dir()` 下建进程私有子目录，只扫该目录。
- **文件参数 ≠ 工作区**：启动参数、打开文件对话框或另存为只打开/写文件，绝不自动 `add_workspace`。
- **发布顺序（ADR-0011）**：push main → `gh workflow run ci.yml --ref main` → 远端 CI 全绿 → 打 annotated tag → push tag → `gh release create`。
- **构建与脚本**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`；`check-size` / `check-secrets` 在本机用 Git Bash。

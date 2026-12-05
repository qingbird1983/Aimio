# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-023 审查修复批次**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017、Q-019 ~ Q-023 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-018 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见视觉重做 §4）。
- Q-023（审查修复批次）代码与门禁已收口，**真机三项待所有者验证**：
  stall 段超时进失败列表、设置页滑块一次手势只写一次盘、关窗重开译文缓存仍在。
- 视觉等级：无新增视觉项（Q-023 全是行为与数据修复）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **两轮独立审查交叉核对**出完整报告（`tmp/review-2026-12-05-full.md`，tmp 不入库）：
  第一轮门禁实跑 + 核心数据流精读（本会话早前），第二轮 UI 层全扫互补；高危 3 / 中危 6 / 低危 12。
- **Q-023 修复落地**（全部高危 + 中危 5 + 低危 7；4 项记 backlog 不修）：
  - 原子写 ×4（保存 / 导出 / 配置 / 缓存：同目录临时文件 → fsync → rename；每 crate 一份小函数，
    不为 12 行跨 crate 共享改依赖边界）。
  - 坏 `config.json` 改名 `.json.bad` 保留，改名失败则本会话禁写盘（`load_config_from`，可测）。
  - ureq 三超时：连接 15s / 首字节 60s / 单块读 120s（`Agent::config_builder()`，SSE 流式不误杀慢生成）。
  - 关窗 flush：`on_window_should_close` 拦截处先 `flush_before_close`（缓存 + 侧栏宽度防抖）再判脏。
  - 缓存作用域：真实键 = `{模型/prompt-v版本}\u{1}{内容哈希}`；mock 独立 scope——**顺带修掉 mock 演示译文
    污染真实缓存**（审查时漏掉、实现 scope 时发现的现存 bug）。旧 scope 条目保留（换回旧模型仍命中）。
  - 暂不可达工作区 / recent 保留不删（只按字符串去重）；可达 recent 按解析键去重（Windows 大小写归一）。
  - 设置页：滑块 `Release` 落盘、provider 输入 300ms 防抖（`settings_save_task`）；
    环境变量覆盖时提示（新文案 `SettingsProviderEnvOverride`，`env_overrides()` 在 translate crate）。
  - `visible_rows` 计入 `collapsing`（侧栏收起动效修复，4 个单测锁行为）。
  - L 批：死文案 5 条删除、`--help`、CI 补 `cargo check` 与 `check-secrets`、`icon` 去重（sidebar 用
    title_bar 的）、NVIDIA 空目录删除 + gitignore、roadmap:204「超时已消除」修订为如实记录。
- 文档：看板 Q-023 行 + 决策日志 4 行 + backlog 4 条新增 / 1 条收口 + CHANGELOG。

## 验收证据（分级，不混用）

- **passed（门禁五连）**：fmt、clippy `-D warnings`、test 125 个全过（新增 22 个）、check-size（0 提醒——
  拆分解决超标：`visible_rows`→workspace.rs、`cache_scope`→document.rs、`flush_before_close`→save.rs）、
  check-secrets。
- **not run（真机三项）**：stall / 滑块写盘次数 / 关窗缓存——留所有者验证；stall 复现可用假慢服务器。
- 坑：**P-021**（`Entity::update` 返回 `T`、`WeakEntity::update` 才返回 `Result`——升级过再 update
  不用 `.ok()`）。

## 下一步（按优先级，注明阻塞项）

1. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在视觉重做 §4；缩略图按 0.28 线性重排。
2. **所有者真机验证 Q-023 三项**（无阻塞，可顺带做）。
3. **可选**：按文档记忆宽度（backlog）、缓存上限 / 流式进度 / DPAPI / 导出确认（Q-023 新记 backlog 四条）。

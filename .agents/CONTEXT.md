# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-152/Q-142/Q-145/Q-153 全部验收通过并关行 + Q-153 实施收口**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片**已所有者实机验收**。
- **所有者 2026-12-17 实机验收全部通过**，看板待验收区只剩 Phase-8 一行（剩余为未完工作，非验收项）：
  - **Q-152 审计 18 全 20 项修复** ✅（深文档不崩 / 删除 dirty 警示 / 外部修改保存提示 / 更新目录
    不再静默失败 / 宫格流畅度逐项过）。
  - **Q-142 缩略图运行时** ✅ 实机复验通过；**Q-145 宫格预取与缓存释放** ✅（内存缓存效果验证后待办
    挪 backlog 顺延）；**Q-153 highlight 死代码清理（审计 13 Lean 顺延收口）** ✅ 净删 1013 行、
    行为不变；每包 README 补齐收口。
- 无失败门禁。最近两轮提交：`50c6a21`（Q-153 refactor+README）、本轮 docs 验收记录。

## 本轮完成了什么（3~5 条）

- 所有者验收通过后关行：Q-152 / Q-145 / Q-142 从「进行中/待验收」挪「已完成/已验收」表；
  Q-153 状态补「所有者验收通过」；Phase-8 行改为「核心切片已验收，剩余精修/50k 实测/阶段报告待安排」。
- Q-145 的「内存缓存管理机制效果验证」挪入 backlog §3.1（⏳ 顺延：怀疑内存占用或下次宫格大改时做）。
- CHANGELOG 8 处「待所有者实机验收」状态词更新为已验收。
- （同会话前半）Q-153 实施：highlight 死代码逐特性核对删除（整文件 `lexer/log.rs`、`LineState`
  三变体、8 恒死字段、10 无读者字段、9 死枚举变体，摘 `#![allow(dead_code)]`）；补
  `crates/aimio-app/README.md` 与 `aimio-md/README.md`。

## 下一步（新会话从这里开工）

1. 债务清点：backlog / CONTEXT 未决 / 上轮移交，挑可推进项（或等所有者指派）。当前 backlog 无
   可独立推进的存量债（其余条目均需所有者决策/设计稿/ADR/发布条件）。
2. **Phase-8 剩余**（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 悬挂项：Q-145 后待办内存缓存验证（backlog 顺延）；图片覆盖精修单独开版（所有者另行安排）；
   Phase-1 §10 卸载式清理（阻塞：安装/发布阶段补验）。
4. 审计 18 备忘有意保留项：`==` 未配对 O(N²)（判可不修）；API key 明文（DPAPI 留待产品决策）。

## 未决问题

- Phase-8 剩余精修清单待所有者安排；图片覆盖精修待开版。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **自测入口**：行为/UI 改动先看 standards/07 §6 义务与 §7 配方；`cargo xtask selfcheck [--perf] [--shots]`
  一键收口；新离屏页登记 `tests/common::PAGES` 自动进亮暗冒烟。
- **Q-153 新坑（highlight 词法器）**：
  - `Language` 字段与四枚举（`Variables`/`Heredocs`/`RawStrings`/`Markup`）只保留 16 张语言表实际
    启用档位——**从 plinth-syntax 上游同步时别把删掉的变体/字段加回来**。
  - `LineState` compact 编码 `0x80..=0xFF` 段已空置（原 LongString/LongComment），新变体从
    `0x0800_0000` 起取号，别复用单字节段。
  - `TokenKind::{Inserted,Deleted,Warning,Text}` 是「词法不产出、配色穷尽匹配需要」的保留档（带
    `#[allow(dead_code)]` 注释），别删；表字段裁剪后 data.rs/code.rs 靠 `..BASE`/`..CODE` 继承，
    加字段先确认「表谁写、词法器谁读」，两处皆无就不加。
- **Q-152 新坑（仍有效）**：
  - `aimio-md` 树深上限 256（`node.rs::MAX_TREE_DEPTH`）：超深子树折叠为 `Other` 叶子，**别给折叠
    叶子恢复递归**——递归 drop 也受它约束。
  - 宽容枚举统一在 `aimio-config/src/lenient.rs`（`lenient_enum!` 宏 + `lenient_u8`）：新偏好枚举
    用宏，别写回 derive Deserialize。
  - 选区翻译 payload `(usize, String, Result)` 快照语义，别名在 `editor_commands.rs`；`app.rs` 600 行
    贴线，加字段前先挪类型/挤注释。
  - catalog 探测走 `app.catalog_rx`（`settings_probe::spawn_on(Slot::Catalog)`）；宫格退避
    `gallery_idle_rebuilds`（无变化 ×2 封顶 16s）；保存 mtime 外部修改检测（`loaded_mtime`）。
- **离屏截图命令**：`cargo run -q -p aimio-app --example shot -- --page preview|document --path "..."`
  `--size 1000x1500 --out tmp/shots/x.png --wait-ms 300`；验收用文档由所有者本地提供（绝对路径勿写进
  仓库，`check-secrets` 会拦）。
- **cpui 隐式 ID（P-032）**：`local_mut`、滚动容器、canvas 状态全按隐式 ID 存；根布局的条件兄弟元素
  会改后续 ID。占位容器/浮层要始终声明（条件放内部）；换文档须显式 `set_scroll_offset(0)`
  （`preview_scroll_reset`）。
- **Q-151 Mermaid flow 结构**：`flow/` 目录（graph.rs 544 / graph_algo.rs 551 / route.rs 588 等）已近
  600 行上限，再加逻辑先拆文件。canonical 坐标 `(cross, primary)`，四方向只经 `Graph::map` 翻转；
  端口边界需与 `node.rs::draw_node` 形状一致。
- **离屏快捷键**：`Harness::with(offscreen(...))` 不装 keymap；走 `common::open` 或
  `harness.ctx.set_keymap(aimio_app::default_keymap())`（P-031）。`Setup::new()` 默认 motion=false，
  测侧栏动画/收集合须 `.motion(true)` 并 `advance` 足够帧。
- **配置 v7**：`FORMAT_VERSION = 7`；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`
  （Fluent 多行值续行必须缩进）。
- **体量/分层**：源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- **门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（并行偶发 flaky：`layout::translation_refills_translated_text`
  5s 超时、`diagrams_images` 并发重、`gallery::thumb::prefetch` cold 断言——单跑/复跑通过即放行）、
  Git Bash `C:\Program Files\Git\bin\bash.exe scripts/check-size` / `scripts/check-secrets`（WSL bash
  不可用）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交在门禁全连后主动
  执行，推送/发布/改设置须所有者明确要求。

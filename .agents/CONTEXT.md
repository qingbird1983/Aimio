# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-153 审计 13 Lean 顺延收口：highlight 死代码核对删除 + 每包 README 补齐**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；Phase-8 核心切片已落地（布局/UI 精修待所有者安排）。
- **本轮完成 Q-153**（审计 13·Lean 顺延项）：逐特性核对 16 张语言表与词法器引用，highlight 模块
  净删 1013 行（+36），摘除 `#![allow(dead_code)]` 后 clippy -D warnings 零告警；workspace 37
  target 测试全绿、高亮断言不变。治理小件：补 `aimio-app/README.md` 与顶层 `aimio-md/README.md`，
  backlog「每包 README 补齐」条目移出。
- **上轮 Q-152**（审计 18 全 20 项修复，提交 a81095e）仍处「AI 自检 passed，**待所有者实机验收**」
  （验收清单见 roadmap Q-152 行：深文档不崩 / 删除 dirty 警示 / 外部修改保存提示 / 更新目录不再静默
  失败 / 宫格流畅度）。
- 无失败门禁。fmt / clippy -D warnings / test 37 target / check-size / check-secrets 全通过
  （check-size 2 项提醒 = briefs 超软上限、tmp 文件多，均为 3.5 已登记的既有项）。

## 上轮完成了什么（3~5 条）

- 建行 Q-153 并实施：整文件死链 `lexer/log.rs`（450 行，唯一出口挂恒死 `log_lines` 分支）；
  `diff_line` + `LineState::{LongString,LongComment,Percent}` 三变体连 compact 编码段；strings.rs
  四函数（percent/long 开合）；恒死字段 8 个 + 无读者字段 10 个（含表赋值 27 处）；死枚举变体 9 个
  及 match 臂；`symbol`/`concat_keywords`/`BRACKETS`/`MERMAID`/`languages()`；`variable()` 去掉
  `in_string` 参数。is_word/is_name 随 log.rs 删除自然合一（保留 `is_name`）。
- 有意保留并注释：`TokenKind::{Inserted,Deleted,Warning}`（`document_theme` 穷尽配色需要）与
  `Text` 同款 `#[allow(dead_code)]`；`resolve_fence("mermaid")` 行为不变（MERMAID 本就不在 ALL）。
- README 两份 + CHANGELOG（Added/Changed 各一条）+ roadmap Q-153 关行 + backlog 两条移出 + 本卡。

## 下一步（新会话从这里开工）

1. 债务清点：backlog / CONTEXT 未决 / 上轮移交，挑可推进项（或等所有者指派）。
2. **Q-152 实机验收**（所有者）：按 roadmap 行清单过一遍；验收通过后关行 + 提交验收记录。
3. **Q-153 为纯删除+文档，无需实机验收**（行为不变已由全量测试背书）；所有者如需可目测高亮外观。
4. 悬挂项：Q-142 缩略图实机复验；Q-145 内存缓存效果验证；Phase-8 布局/UI 精修（所有者安排）；
   图片覆盖精修单独开版（所有者另行安排）。

## 未决问题

- Q-152 待所有者实机验收；Q-142 复验；Q-145 内存缓存验证；Phase-8 精修清单待所有者安排。
- 审计 18 备忘未修项（有意保留）：`==` 未配对 O(N²) 配对扫描（报告判可不修）；API key 仍明文存储
  （文案已明示，DPAPI 加密留待产品决策）。
- 审计 13 的 Lean 顺延项已随 Q-153 收口；其余 backlog 项均需所有者决策/设计稿/ADR 才能动。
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
  - `Language` 字段与四个枚举（`Variables`/`Heredocs`/`RawStrings`/`Markup`）只保留 16 张语言表
    实际启用的档位——**从 plinth-syntax 上游同步时别把删掉的变体/字段加回来**（会重新引入死代码）。
  - `LineState` 的 compact 编码段位：`0x80..=0xFF` 已空置（原 LongString/LongComment），新增变体
    从高位段（`0x0800_0000` 起）取号，别复用单字节段。
  - `TokenKind::{Inserted,Deleted,Warning,Text}` 是「词法子集不产出、配色穷尽匹配需要」的保留档，
    带 `#[allow(dead_code)]` 注释，别删。
  - 表字段裁剪后 `lang/data.rs` 与 `lang/code.rs` 用 `..BASE`/`..CODE` 继承默认值；加字段先想
    「16 张表谁用它、词法器谁读它」，两处都没有就不加。
- **Q-152 新坑（仍有效）**：
  - `aimio-md` 树深上限 256（`node.rs::MAX_TREE_DEPTH`）：超深子树折叠为 `Other` 叶子，**别给折叠
    叶子恢复递归**——递归 drop 也受它约束。
  - 宽容枚举统一在 `aimio-config/src/lenient.rs`（`lenient_enum!` 宏 + `lenient_u8`）：新偏好枚举
    用宏，别写回 derive Deserialize。
  - 选区翻译 payload `(usize, String, Result)` 快照语义，别名在 `editor_commands.rs`；`app.rs` 600 行
    贴线，加字段前先挪类型/挤注释。
  - catalog 探测走 `app.catalog_rx`（`settings_probe::spawn_on(Slot::Catalog)`）；宫格退避
    `gallery_idle_rebuilds`（无变化 ×2 封顶 16s）。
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

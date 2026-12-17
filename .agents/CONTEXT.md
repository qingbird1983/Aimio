# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**全仓审计 18 + Q-152 全部 20 项修复（AI 自检 passed，待所有者实机验收）**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成；Phase-8 核心切片已落地（布局/UI 精修待所有者安排）。
- **本轮两段工作**：
  1. **审计 18**（`research/18-ponytail-audit-2026-12-17.md`）：四路并行深审 + 上轮（16 号）修复抽验 8 点
     全部真实落地；20 条编号发现 + 6 条备忘。Must fix 3 条：解析器深嵌套栈溢出杀进程、删除无 dirty
     检查、保存无外部修改检测。
  2. **Q-152 修复**：20 项 + 备忘全修（按 crate 分批：aimio-md → translate → config/update → app），
     新增回归测试 12 条。**门禁全绿**：workspace 测试 37 target / fmt / clippy -D warnings /
     check-size / check-secrets 全通过。**待所有者实机验收**（验收清单见 roadmap Q-152 行）。
- **修复要点（实机验收重点）**：
  - 深嵌套文档（>256 层 blockquote/列表）打开不崩（折叠为 Other 叶子，`aimio-md/src/lenient`…见
    `node.rs::MAX_TREE_DEPTH`）；删除 dirty 文档确认框有丢失警示；Ctrl+S 前比对 mtime（外部修改
    拒绝覆盖）；「更新目录」与「测试连接」互不覆盖（独立 `catalog_rx`）；宫格稳态刷新退避
    1s→16s；断网 UNC 启动首帧不再卡（跳过 canonicalize）。
- 无失败门禁。

## 上轮完成了什么（3~5 条）

- 审计 18 报告落盘 `research/18` 并登记 `docs/design/README.md`（提交 5ecef38）。
- Must fix：`node.rs` 树深上限 + 2MiB 小栈守护测试；`perform_delete` dirty 警示（纯函数谓词 +
  `.ftl` 双语言）；`save()` mtime 外部修改检测（`loaded_mtime` 基线 + save/save_as 刷新）。
- Should fix：SSE `finish_reason` break；legacy 缓存清除两分支共用删除；配置宽容枚举
  （`aimio-config/src/lenient.rs` 新模块，9 个枚举 + 2 个 u8 字段）；坏缓存图片解码失败即删；
  probe/catalog 通道分流；SOCKS5 认证字节；Failed 文档重载；宫格退避；UNC 首帧跳过；
  Google 失败带进度；`MAX_TEXT_BYTES` 900 预算；LLM 64KiB 预检。
- Lean/备忘：死代码五处删除、`status_error` 合一、`..Self::default()`、https 强制、host 边界
  匹配、API key 明文提示、关窗 `message_box` 兜底、node.rs 注释修正、setext 大纲 alt。
- 文档：CHANGELOG Fixed 条目、roadmap Q-152 行、本交接卡。

## 下一步（新会话从这里开工）

1. 债务清点：backlog / CONTEXT 未决 / 上轮移交，挑可推进项（或等所有者指派）。
2. **Q-152 实机验收**（所有者）：按 roadmap 行清单过一遍；验收通过后关行 + 提交验收记录。
3. 悬挂项：Q-142 缩略图实机复验；Q-145 内存缓存效果验证；Phase-8 布局/UI 精修（所有者安排）。
4. 图片覆盖精修单独开版（所有者另行安排）。

## 未决问题

- Q-152 待所有者实机验收；Q-142 复验；Q-145 内存缓存验证；Phase-8 精修清单待所有者安排。
- 审计 18 备忘未修项（有意保留）：`==` 未配对 O(N²) 配对扫描（报告判可不修，当前规模可接受）；
  API key 仍明文存储（文案已明示，DPAPI 加密留待产品决策）。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **自测入口**：行为/UI 改动先看 standards/07 §6 义务与 §7 配方；`cargo xtask selfcheck [--perf] [--shots]`
  一键收口；新离屏页登记 `tests/common::PAGES` 自动进亮暗冒烟。
- **Q-152 新坑**：
  - `aimio-md` 树深上限 256（`node.rs::MAX_TREE_DEPTH`）：超深子树折叠为 `Other` 叶子（渲染侧有
    通配臂、翻译侧当原文），**别给折叠叶子恢复递归**——递归 drop 也受它约束。
  - 宽容枚举统一在 `aimio-config/src/lenient.rs`（`lenient_enum!` 宏 + `lenient_u8`）：新偏好枚举
    用宏，别写回 derive Deserialize（未知值会再炸整份配置）。
  - 选区翻译 payload 已改 `(usize, String, Result)`（快照语义），别名定义在 `editor_commands.rs`
    （app.rs 600 行贴线，字段注释合并挤行）。
  - catalog 探测走 `app.catalog_rx`（`settings_probe::spawn_on(Slot::Catalog)`）；`catalog_loading`
    只归 catalog 通道复位。
  - 宫格退避：`gallery_idle_rebuilds`（无变化 ×2 封顶 16s），基准随 `gallery_rebuild_rx` tuple 携带。
  - `app.rs` 600 行贴线：加字段前先想办法挪类型/注释挤行（本轮已挪 `UnsavedProceed`→document.rs、
    `SelectionPayload`→editor_commands.rs、别名内联）。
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
  （Fluent 多行值续行必须缩进，本轮踩过）。
- **体量/分层**：源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- **门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（`layout::translation_refills_translated_text` 并行偶发 5s 超时，
  单跑/复跑通过；`diagrams_images` 并发重时偶发失败）、Git Bash
  `C:\Program Files\Git\bin\bash.exe scripts/check-size` / `scripts/check-secrets`（WSL bash 不可用）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交在门禁全连后主动
  执行，推送/发布/改设置须所有者明确要求。

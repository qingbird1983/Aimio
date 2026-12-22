# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Phase-14 规划：P1 后端域下沉 `aimio-workspace`（方案/设计稿草稿）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送。
- **Phase-14 已按所有者确认的方向立项并定稿（P1 完整批次）**：方案
  `docs/design/plans/phase-14-workspace-backend.md` 与设计稿
  `docs/design/specs/phase-14/00-workspace-backend.md` 已定稿（2026-12-22 按默认定稿），
  roadmap §1.1 进行中已建行；M1 开工中。
- **Phase-13 统一基座上的编辑页体验回归已全部完成并所有者验收通过**：Q-172、M1a/Q-173、
  M1b/Q-174、M1c/Q-175、M2a/Q-176、M2b/Q-177、M3/Q-179 及 M4 收尾（阶段报告
  `docs/design/specs/phase-13/report.md`、结构守卫、pitfalls、路线图重整理）均已验收。
- **安装版已重建**（2026-12-22，所有者验收后）：`dist/aimio-md-0.1.0-setup.exe`
  （7,146,972 B，0.1.0 未升，对应 `c50a10e`；`target/release/aimio-md.exe` ProductVersion/
  FileVersion = 0.1.0）。
- **图片类编辑暂全部跳过**（所有者口径）：本地/网络、Markdown 独占/行内、HTML `<img>`/
  `<picture>` 与表格内图片在编辑页保持原图片渲染、不退化源码框、不开放编辑；Q-178 暂缓另开版，
  等所有者单独要求。
- **路线图总览已重整理**（`docs/design/roadmap/00-roadmap.md`）：
  - 进行中仅留 Phase-8 剩余；Phase-12/Phase-13 移入已完成表并压缩成一句结论 + 链接；已完成表
    去长描述；backlog 清理已实现项（属性块编辑重设计、编辑页高级能力恢复移出；图片类编辑仅留
    「另开版顺延」；ADR-0016 P1~P4 后端域下沉补入 §3.1 未实现）。
  - 看板规则新增第 6 条**强制限制：严禁路线图总览记流水账**（同步 standards/06 §4）：状态格只许
    一句话目标 + 状态结论 + 链接；禁止文件/函数/数值/测试条数/哈希/逐项复盘；细节只进
    CHANGELOG、设计稿、阶段报告、CONTEXT、git。
- **本轮 M4 收尾完成项**：
  - 结构守卫（`crates/aimio-app/tests/structure_guard.rs`，509 行）：app `richtext/` 全域禁止
    自造 `detect_block_rule`/`apply_block_rule`/`highlight_source`/`highlight_line`/
    `looks_structured_markdown`/`paste_markdown`/`selection_markdown`；断言 `blocks::render_hits`
    先于 `context_menu::render`。
  - 阶段报告 `docs/design/specs/phase-13/report.md`（交付概览、A1~A7、门禁/提交/性能实测、体量
    与规范复查、UI 走查、已知风险、下阶段影响、文档清单）。
  - Pitfalls 新增：`P-055`（编辑页属性块桥接基座四类陷阱：代理滚动容器/面板抢焦点/空叶锚点/
    frontmatter 折叠）、`P-056`（大代码块编辑帧耗先拆段计时+增量高亮+快路径）、`P-057`（路线图
    总览禁流水账强制限制）。
  - 收尾门禁结果见下（重跑后以日志为准；`selfcheck --perf --shots` 全 PASS）。

## 下一步（按优先级，注明阻塞项）

1. **Phase-14 已定稿，进入实施**（所有者 2026-12-22 按默认定稿：完整 P1、workspace 直接依赖
   `aimio-translate` 缓存 API、默认不重建安装版、M1 一提交 / M2 六子域分提交 / M3 收尾一提交）：
   - 方案 `plans/phase-14-workspace-backend.md` + 设计稿 `specs/phase-14/00-workspace-backend.md`；
   - 顺序：M1 crate 骨架 + 零 UI 骨架迁移 → M2 filter/links/outline/document/save/files 拆缝下沉
     → M3 结构守卫/文档/报告/验收。
2. **其余候选（Phase-14 之外另排期）**：
   - Phase-8 剩余（W4：布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）；
   - ADR-0016 其余批次 P2 `aimio-editor` / P3 translate·config·update / P4 gallery·platform（roadmap §3.1）；
   - roundtrip 长尾 / 1MB 编辑性能 / i18n CI 消费检查等 backlog 单独立项。
3. **图片类编辑另开版**：等所有者给出单独实现要求再立项；不要按旧 Q-178 草案直接开工。
4. 其余 backlog 见 roadmap §3；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。
5. 若后续改动需重建安装版：`cargo build --release -p aimio --locked` → ISCC →
   `dist\aimio-md-0.1.0-setup.exe`（ISCC 路径见 `local/paths.md`）；默认不升版本号。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，
  与预览一比一；严禁编辑器自造排版/绘制/场景/几何；属性块编辑态只由 `editing`/`UiState` 与
  源投影/命中区表达。
- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排；规则/高亮/剪贴板解析
  一律核心。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）；IME 预编辑进基座排版（P-054）。
- **对象锚点/命中口径**：行内对象锚点由 L1 `InlineSource::Anchor` 传到 `Item` 再进 `Scene.hits`；
  编辑页交互只消费 `Scene.hits`/核心 query 与模型事务，不自算几何。
- **三套入口统一命令层**：工具栏/右键/斜杠只经 `richtext/command.rs` 与模型事务。
- **图片类编辑**暂全部跳过、另开版按所有者单独要求实现；不改 `third_party/cpui`、不加新依赖、
  不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- **看板强制限制**：严禁路线图总览记流水账（roadmap 顶部规则第 6 条 + standards/06 §4）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（Git Bash：`C:\Program Files\Git\bin\bash.exe`）；
  `$env:CARGO_NET_OFFLINE='true'; cargo xtask selfcheck --perf --shots`。
- 测试基线：app lib 358；核心集成 `m3_editing_flow` 2、`m2_containers` 3、`m2_code_table` 3 等；
  `render::highlight` 单测 13（含 incremental 1）。
- 单文件 600 上限：layout.rs 584、code.rs 457、inline.rs 371、inline_query.rs 375、
  highlight/mod.rs 510、incremental.rs 162、structure_guard.rs 509、tests_m3.rs 305。
- 性能基线（`selfcheck --perf`）：`wysiwyg_200k` open 143ms / steady p95 2.1 / scroll 4.9 /
  type 7.2ms；`wysiwyg_code` type p95 13.4ms（优化前 30.48）；1MB heavy open 2.2s / scroll 27ms；
  gallery p95 1.9ms。
- 提交：Q-172 `011ce4b`；Q-173 `9b49d94`；Q-174 `0d8e1c3`；Q-175 `0188a95`；Q-176 `8d4dc93`；
  Q-177 `37f7bf6` + `abacd8d`；Q-179 `fd99185`；M4 收尾 `c50a10e`；安装版收尾记录提交见 git log
  最新（未推送）。
- `w5_table_lightbox` 曾与并行自检冲突偶发失败，收尾门禁顺序执行。

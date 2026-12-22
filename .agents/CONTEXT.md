# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Phase-15 后端域下沉 P2~P4 验收通过（ADR-0016 收口）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- **Phase-15 已验收通过（2026-12-22 所有者验收）**：ADR-0016 剩余批次全部落地——
  - P2 新 crate `crates/aimio-editor`（源码模型/布局/高亮/查找、命令计划、源码框纯计算、富文本查找状态）；
  - P3 扩展 `crates/aimio-translate`（`window`/`export`/`session`/`probe`/`parse` 公开入口）；
  - P4 新 crate `crates/aimio-gallery`（卡片模型/目录装配/前纸、缩略预算与任务规划、缩放规格）与
    `crates/aimio-platform`（单实例互斥/命名管道 IPC/路径转发、唤醒端口注入，零外部依赖）。
  - App 只留 UI 适配/渲染会话/事件循环/`MessageBoxW`/路径落工作区；结构守卫新增
    `crates/aimio-app/tests/phase15_structure_guard.rs`（app 结构守卫合计 7 条）。
  - 阶段报告 `docs/design/specs/phase-15/report.md`；roadmap 已移入已完成表。
- 按默认**未重建安装版**；如所有者要求可按惯例构建；现有安装版 `dist/aimio-md-0.1.0-setup.exe`
  对应 `c50a10e`（0.1.0 未升）。
- Phase-14 已验收归档；Phase-13 已验收；图片类编辑暂全部跳过（所有者口径）。

## 上一轮完成了什么（3~5 条）

1. P2 `aimio-editor`：迁移编辑器模型/布局/高亮/查找/命令计划/源码框/富文本查找；App 接线与
   `preview/highlight` 收窄；42 lib + 2 依赖守卫；提交 `c6ab256`。
2. P3 扩展 `aimio-translate`：窗口/导出/会话线程/探测/解析五模块；App 翻译/设置探测接线；102 lib +
   既有集成测试全绿；提交 `b241e89`。
3. P4 `aimio-gallery` + `aimio-platform`：卡片装配/预算规划/缩放规格与单实例 IPC/互斥；App 接线；
   gallery 6 lib + platform 2 lib，各 2 依赖守卫；提交 `8a954dd`。
4. 结构守卫与文档同步：`phase15_structure_guard.rs` 新增 1 条（app 共 7 条）；Phase-15 方案/设计稿/报告、
   crate README、架构 02、根 AGENTS、app AGENTS、standards/01、03 清单、roadmap、CHANGELOG；
   收尾提交 `64fcaf2`，验收收尾见 git log 最新。
5. 门禁全绿：fmt、clippy `-D warnings`、全 workspace 测试（72 运行二进制 + 12 doctest，0 失败）、
   check-size（仅既有 briefs/tmp 2 WARN）、check-secrets、`cargo xtask selfcheck --perf --shots`（PASS）；
   所有者 2026-12-22 实机验收通过。

## 下一步（按优先级，注明阻塞项）

1. **等所有者安排下一阶段**（Phase-15 已归档，roadmap 进行中仅 Phase-8 剩余）：
   - Phase-8 剩余（W4：布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）；
   - 宫格缩略缓存状态机/预取线程去 App 字段（`ThumbStore`/`PrefetchState`，roadmap §3.2）；
   - roundtrip 长尾 / 1MB 编辑性能 / i18n CI 消费检查等 backlog 单独立项。
2. **图片类编辑另开版**：等所有者给出单独实现要求再立项；不要按旧 Q-178 草案直接开工。
3. 其余 backlog 见 roadmap §3；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。
4. 若后续改动需重建安装版：`cargo build --release -p aimio --locked` → ISCC →
   `dist\aimio-md-0.1.0-setup.exe`（ISCC 路径见 `local/paths.md`）；默认不升版本号。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排；纯逻辑归各后端 crate 公开入口
  （`aimio-workspace` / `aimio-editor` / `aimio-gallery` / `aimio-platform` / `aimio-translate` 等）。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一。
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
- 测试基线：全量 72 个运行二进制 + 12 个 doctest 全绿（0 失败）；`aimio-editor` 42 lib + 2 守卫；
  `aimio-gallery` 6 lib + 2 守卫；`aimio-platform` 2 lib + 2 守卫；`aimio-translate` 102 lib + 1/14/7
  集成 + 1 doctest；app lib 291；app 结构守卫 7（`structure_guard` 6 + `phase15_structure_guard` 1）。
- 性能（selfcheck --perf）：`wysiwyg_code` type p95 12.49ms；宫格 p95 1.5ms（预算 16.7）；1MB 编辑页
  PASS；9 页离屏图 PASS。
- 单文件 600 上限：源码无新增超限；`aimio-editor/model.rs` 599、`aimio-translate/view.rs` 556；
  `structure_guard.rs` 589 + `phase15_structure_guard.rs` 122（tests 目录，不计入 src 检查）。
- 依赖：`aimio-translate` 新增直接依赖 `aimio-markdown`；`aimio-gallery` 依赖 `aimio-workspace`/`aimio-i18n`；
  `aimio-platform` 仅 std + Win32 `kernel32` FFI；各逻辑 crate 零 `cpui`/`aimio-app`。
- 既有提醒：`briefs/` 由所有者管；`tmp/` 150 个本地产物待按需清理。
- 收尾门禁顺序执行（避免并行自检互相干扰）。

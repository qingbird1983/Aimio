# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Q-177 验收收尾；Q-179/M3 交互细节与回归实现完成待验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172、M1a/Q-173、M1b/Q-174、M1c/Q-175、M2a/Q-176、M2b/Q-177 均已所有者验收通过**。
  安装版 `dist/aimio-md-0.1.0-setup.exe` 仍对应 Q-176（7,138,566 B，`8d4dc93`）；Q-177 验收后
  所有者要求暂不重建安装版（本轮 M3 也暂不重建）。
- **图片类编辑暂全部跳过**（所有者口径）：本地/网络、Markdown 独占/行内、HTML `<img>`/
  `<picture>` 与表格内图片在编辑页保持原图片渲染、不退化源码框、不开放编辑；Q-178 暂缓、
  另开版按所有者单独要求实现（设计稿 §3.4 仅草案参考）。
- **M3 交互细节与回归（Q-179）实现完成，待所有者验收**：
  - 回归测试：新增 app `richtext/tests_m3.rs` 3 条（块输入规则 `# `/`> `/`- `/`1. `/`- [ ] `/
    全角 + 空格、围栏+Enter 代码块、非首段 `---`+Enter 分隔线与两步撤销；跨叶加粗/撤销、空选区
    pending 包裹、带格式复制 Markdown；结构化 Markdown/纯文本/公式与 HTML 源码框粘贴一步撤销）。
    悬停胶囊/无障碍名/复制反馈超时复核由 M2a/M2b 测试覆盖。
  - 修复：**空段落编辑态锚点行**——Enter 新拆空段无模型 span 被 `normalize_caret` 拉回文首；
    `typeset::blocks::layout_empty_paragraph`（从 layout.rs 移出，编辑态 `inline::empty_anchor_line`
    零宽锚点行、高度=正文行高；阅读态不变），`layout.rs` 回落 ≤600。核心回归
    `tests/m3_editing_flow.rs` 2 条。
  - 性能：`xtask selfcheck --perf` 原先 `wysiwyg_code` type p95 30.48ms >16.7ms；优化：
    `render/highlight/incremental.rs` 行级增量高亮（HighlightCache 最近结果基线，单测与全量
    等价）、`inline::layout_code_line` 单行快路径（分片宽度一次测量回传、metrics 一次）、
    `code.rs` 行号度量提循环外+按位数缓存、快路径直接生成文本项/叶子（免 `items`/`push_inline`
    二次 shaping 与 span 克隆）、容器预分配、`inline_query::items_into`；实测 `wysiwyg_code`
    type p95 12.89ms（PASS）、open 26.3ms、`wysiwyg_200k` type 8.51ms。
  - 踩坑：空段下 Enter 原被拉回文首是 `normalize_caret` 无 span 回落 `initial_pos`；
    `split_block_in_work` 段首 Enter 是「上方插空段」（审计 27·16）不是 bug；测试 `---` 规则
    需在真实新段输入而非全选替换（全选删空段会 prune 并合并到前段）。
- 测试基线：app lib 358；核心 `tests/m3_editing_flow.rs` 2 条；`render::highlight` 单测 13 条。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-179/M3**：块输入规则（`# `、`> `、`- `、`1. `、`- [ ] `、围栏+Enter、
   `---`+Enter）、跨叶格式、结构化/纯文本/源码框粘贴、Enter 新段后直接输入（光标留在新段）、
   大代码块输入流畅。按要求**暂不重建安装版**（等所有者另行通知）。
2. **M4 收尾（Q-180 待建行）**：结构守卫补 M3/性能路径约束、全门禁（含
   `cargo xtask selfcheck --perf --shots`）、`02-app-modules`/报告、阶段报告
   （docs/design/specs/phase-13/report.md）、所有者走查后按通知重建安装版。
3. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并、P1
   `aimio-workspace`、P2 `aimio-editor`（Phase-13 之后）；fuzz 探测器
   `cargo test -p aimio-richtext --test fuzz -- --ignored`；research 下一份从 `28` 起。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，
  与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。属性块编辑态只允许 `editing`/
  `UiState` 参数与源码框/映射/命中区表达。
- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排，后端域分组入口化（P1~P4 待排期）。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）；IME 预编辑进基座排版（P-054）。
- **显示标记偏移映射**：合成标记 span 用 `ModelMap::Synthetic`；光标边界越过标记、选区终点不越过闭标记。
- **对象锚点/命中口径**：行内对象锚点由 L1 `InlineSource::Anchor` 传到 `Item` 再进 `Scene.hits`；
  编辑页交互只消费 `Scene.hits`/核心 query 与模型事务，不自算几何。
- **三套入口统一命令层**：工具栏/右键/斜杠的格式/转换/插入/剪贴板/链接只经 `richtext/command.rs`
  与模型事务。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- 图片类编辑（本地/网络、独占/行内/HTML 图片、lightbox 交互）暂跳过；不改 `Config` 等外部契约。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（用 Git Bash 执行，系统 `bash.exe` 是 WSL 占位）；
  `$env:CARGO_NET_OFFLINE='true'; cargo xtask selfcheck --perf --shots`。
- 单文件 600 上限须保持：`layout.rs` 584、`code.rs` 457、`inline.rs` 371、`inline_query.rs`
  375、highlight `mod.rs` 510、`incremental.rs` 162、`tests_m3.rs` 305。
- 提交：Q-172 `011ce4b`；Q-173 `9b49d94`；Q-174 `0d8e1c3`；Q-175 `0188a95`；Q-176 `8d4dc93`；
  Q-177 `37f7bf6` + `abacd8d`；Q-179 本轮改动将本地提交（未推送）。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- `w5_table_lightbox` 曾与并行自检冲突偶发失败，收尾门禁顺序执行。

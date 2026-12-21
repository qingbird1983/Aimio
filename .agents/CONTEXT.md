# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-13 开工 · M1a/Q-173（显示标记 + 编辑页查找/替换）完成待验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172（修复完成，待所有者实机验收）**：编辑页两个基础问题
  - IME 预编辑占位：`richtext::render` 聚焦且 `ui.input().preedit` 非空时克隆 `RichEditor` 临时插入组合文本
    （`EditKind::Ime`、同步 `pending_marks`，不写真实文档/历史/投影）交给基座排版；覆盖层只画下划线与 `ime_caret`。
  - 阅读↔编辑滚动锚点：核心 `query::scroll_anchor`/`scroll_offset_for`；`ReadingBase`/`RichEditorState`
    双向传锚点并在目标页首帧换算偏移；`preview_scroll_reset` 恢复到 `preview_scroll` 而非固定 0。
  - 回归：`richtext::tests::regressions` 2 条；经验 [P-054](pitfalls/P-054-editor-preedit-and-mode-scroll-anchor.md)。
- **Phase-13（进行中，所有者已确认开工）**：[方案](docs/design/plans/phase-13-editor-experience-restore.md) /
  [设计稿](docs/design/specs/phase-13/00-editor-experience.md)。M1a = **Q-173（完成，待验收）**：
  - 显示 Markdown 标记：核心新增 `typeset/inline_markup.rs`（标题 `# ` 前缀 + `**`/`*`/`~~`/`==`/反引号/
    链接标记，`ModelMap::Synthetic`，`colors.caption`）；`FlatInline` 增 `link_markup`；`Leaf` 增
    `mark_visibility`/`heading_level`；`inline_query::{offset_for_model,offset_for_model_before,model_at}`
    与 `query::selection_rects` 起终点映射；`query::caret::move_horizontal` 跳过纯标记位置。
    设置 › 外观 › 文档恢复「显示 Markdown 标记」开关（`Config.show_markup` 写盘）；编辑页按配置传
    `MarkVisibility`，阅读/译文/缩略图固定 Hidden。边界：含行内公式的段落走 `math_inline` 专用排版不叠加标记。
  - 编辑页查找/替换：新增 `richtext/find.rs`（`FindEdit` 独立于源码 `App.find`，按 query+revision 重算，
    与模型层 `document::search` 共享口径）；复用 `editor::find_replace::render_find_bar`；高亮在
    `paint_ops` 前按 `query::selection_rects` 画（当前实色 `HIGHLIGHT_CURRENT` + 其余 0.22 透明、视口过滤）；
    跳转用 `query::caret_rect`（估算块回退 `LaidDoc.tops`）且不改模型选区；替换当前独立撤销步/全部一步撤销；
    Esc/关闭回焦编辑画布（`refocus`）。
  - 测试：核心 `tests/m1a_show_markup.rs` 2 条；app `richtext::tests::m1a` 4 条 + 设置开关 1 条；结构守卫
    已允许 `find.rs` 并要求其只用核心 query；全门禁绿（fmt/clippy/test workspace/check-size/check-secrets/
    `xtask selfcheck --shots`）。一次并行跑 `aimio-app --test layout` 的既有宫格转场用例偶发失败，单跑/重跑通过。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-172 + Q-173**：Q-172 试中文输入法组合让位与阅读↔编辑切换不跳位；Q-173 试设置
   「显示 Markdown 标记」开关、编辑页 Ctrl+F/Ctrl+H 查找替换/高亮/跳转/撤销。验收通过后按授权重建安装版
   （`cargo build --release -p aimio --locked` → ISCC，路径见 `local/paths.md` → `dist\aimio-md-0.1.0-setup.exe`）。
2. **继续 Phase-13 M1b**（下一批）：链接面板（`Ctrl+K` 新建/回显/修改/移除/title/引用转内联）与行内公式/
   图片就地编辑浮层（基于基座 `Scene` 命中 + `query` 几何定位，候选、`RichEditor::apply_link`/
   图片事务已有模型入口；先补设计稿 §3 再动代码）。
3. **M1c**：选区浮动工具栏、右键菜单、斜杠 `/` 命令（统一 `richtext/command.rs` 命令层；先按官方指南核对
   cpui overlay/popover 能力）。
4. **M2**：属性块编辑重设计（先写 `specs/phase-13/01-attribute-block-editing.md`：代码块→表格→容器/源块→图片）。
5. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并（须先定折行/一比一方案）、
   P1 `aimio-workspace`、P2 `aimio-editor`（Phase-13 之后）；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；
  严禁编辑器再自造渲染/排版/绘制/场景/几何。
- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排，后端域分组入口化（P1~P4 待排期）。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）：同一文档两种排版缓存（估算/实排）不同，禁止只同步像素偏移。
- **IME 预编辑进基座排版**（P-054）：会改变文本占位的临时显示态走派生文档，不叠画自算文字。
- **显示标记偏移映射**：合成标记 span 用 `ModelMap::Synthetic`；光标边界越过标记、选区终点不越过闭标记；
  必须用同一模型偏移在隐藏/显示两态保持正文文本对应。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；
  `cargo fmt --all -- --check`；`bash scripts/check-size`、`bash scripts/check-secrets`（用 Git Bash 执行，系统
  `bash.exe` 是 WSL 占位）；`CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：Q-173 后全仓约 874 通过；app lib 343（含 `richtext::tests` 6 + `regressions` 2 + `m1a` 4），
  设置 `reading` 新增 1 条；核心新增 `m1a_show_markup` 2 条；fuzz 固定种子 4 + 时间种子 `#[ignore]`。
- `RichEditorState` 现含 `scroll_to`/`pending_anchor`/`anchor`/`find: FindEdit`；`ReadingBase` 新增
  `scroll_anchor`/`pending_anchor` 与 `current_anchor`/`set_pending_anchor`/`take_restore_offset`；
  `md_base::mod` 不重导出 `cpui_font`；`richtext::find` 模块为 M1a 恢复（结构守卫已更新）。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 提交：Q-172 见 `011ce4b`；Q-173/Phase-13 M1a 本轮改动已本地提交（未推送），安装版待验收后重建。

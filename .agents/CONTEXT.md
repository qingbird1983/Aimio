# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Q-175 验收并重建安装版；M2 设计稿 + Q-176/M2a（代码块+表格）实现完成待验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172、M1a/Q-173、M1b/Q-174、M1c/Q-175 均已所有者验收通过**；Q-175 验收后已重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（7,127,530 B，0.1.0 未升，对应 `0188a95`）。
- **M2 属性块编辑设计稿已定稿**：`docs/design/specs/phase-13/01-attribute-block-editing.md`
  （统一基座编辑态表达 + 代码块/表格/容器源块/独占图片四块族，拆 Q-176/M2a、Q-177/M2b、
  Q-178/M2c）。
- **Q-176 / M2a（代码块 + 表格）实现完成，待所有者实机验收**：
  - 核心：`query::caret` 放开全部代码块与表格单元格；`document/table.rs` 增 `TableContext`/
    `table_context`/`table_step_selection`/`TableEnter`/`table_enter_action` 与
    `RichEditor::{table_tab, table_enter}`；代码块/单元格首尾退格删除不跨叶；编辑态空单元格
    `Anchor` 占位行（`inline::empty_anchor_line`，高度 0、阅读态不生成）；`scroll_clip` 平移
    滚动区内 `LaidLine.left`；`Scene::ActionKind::CodeLanguage`（编辑态语言胶囊命中）；
    `inline_query::base_offset_for_model` 支持行内对象（硬换行）之后的位置映射。
  - app：新增 `richtext/blocks.rs`（持久交互态 + 每帧 `UiState`、悬停、复制反馈、复制/折行/
    语言/表格操作按钮经 `Scene.hits` 叠加与路由、横向滚轮驱动 `scroll_x`）；`RichEditorState`
    增交互态与 `last_origin`/`laid`（`focus_reset` 清空）；`mod.rs` 传 `UiState` 并调
    `blocks::render_hits`；`input.rs` 操作按钮点击不落光标、Enter/Tab 接表格
    `table_enter`/`table_tab`；`context_menu.rs` 追加表格行列/对齐项（`TableContext::can` 禁用态，
    `edit_table` 一步撤销）。
  - 注意（本轮踩坑）：
    - 横滚**不要**用叠加 `scroll().flex_row()` 代理容器（会吞掉表格单元格点击）；现用
      `Input.scroll_x` / Shift+滚轮在 `ScrollRegion` 命中内更新 `scroll_x`。
    - 打开顶部条/浮层的按钮（`CodeLanguage`）点击后不能 `ui.focus(canvas)`/`refocus=true`，
      否则抢走面板输入框焦点。
    - 硬换行（`InlineObject::Break`）在布局里是 `Anchor(object 起点)` 的 `\n` 展示；光标在对象后
      （offset+3）需要 `base_offset_for_model` 映射到展示末尾，否则规范化回文首。
    - 表格单元格用 `PlacePath::Cell(row*cols+col)` 全表行主序；空单元格靠编辑态占位行。
  - 测试/守卫：核心 `tests/m2_code_table.rs` 3 条；app `richtext::tests::m2a` 3 条；结构守卫
    新增 M2a 断言；旧 `m4_edit_display`/`richtext::tests` 只读代码块断言已按新口径更新。
    门禁全过（app lib 352；fmt/clippy/test workspace/check-size/check-secrets/
    `xtask selfcheck --shots`）。
  - 边界：Q-177（callout 头面板/正文、frontmatter 展开源码框、HTML/Raw 源码框、脚注正文）
    与 Q-178（独占图片面板）待排；横滚滚动条拖拽留 M3；代码块右键「复制代码」仍无胶囊反馈。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-176/M2a**：试代码块（点击编辑、Enter 缩进续行、Tab/Shift+Tab 多行缩进、
   语言胶囊开语言条、悬停复制反馈/折行切换、首尾退格不跨块）；表格（点击单元格含空单元格
   编辑、Tab/Shift+Tab 选格、上下同列、Enter 下一行/末行加行、Shift+Enter 硬换行、首格退格
   不跨格、右键行列/对齐、悬停复制 TSV、宽表横向滚轮/Shift+滚轮后仍可点单元格）。验收通过后
   重建安装版（`cargo build --release -p aimio --locked` → ISCC，路径见 `local/paths.md` →
   `dist\aimio-md-0.1.0-setup.exe`）并记录。
2. **Q-177 / M2b**（设计见 01 设计稿 §3.3）：callout 头面板（`ActionKind::CalloutEdit`）+
   正文编辑；frontmatter 展开源码框；HTML/Raw 源码框；脚注正文；`input_source` 扩展。
3. **Q-178 / M2c**（设计见 01 设计稿 §3.4）：独占图片预览态点击 → 顶部面板（URL/alt/title/
   引用图标识），核心新增 `set_image_block` 与 `HitPayload::ImageLightbox.block`。
4. **M3 细节与回归**：悬停操作胶囊补齐、滚动条拖拽、lightbox、输入规则/剪贴板回归、
   200KB/1MB perf、亮暗截图对照。
5. **M4 收尾**：结构守卫、全门禁、阶段报告、安装版构建与所有者验收。
6. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并、P1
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

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（用 Git Bash 执行，系统 `bash.exe` 是 WSL 占位）；
  `CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：M2a 后 app lib 352；核心新增 `m2_code_table` 3 条。
- 本轮 `tests_m2a.rs` 约 453 行、`context_menu.rs` 506、`input.rs` 526、`mod.rs` 530；
  `history/mod.rs` 移出删除方法后回落 600 内；单文件 600 上限须保持。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 提交：Q-172 `011ce4b`；Q-173/M1a `9b49d94`；Q-174/M1b `0d8e1c3`；Q-175/M1c `0188a95`；
  Q-176/M2a 本轮改动将本地提交（未推送），安装版待 Q-176 验收后重建。
- `w5_table_lightbox` 测试曾与并行自检冲突失败一次，单独/顺序全量通过（非回归）。

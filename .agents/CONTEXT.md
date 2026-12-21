# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-13 M1b/Q-174 完成待验收；Q-172/Q-173 已验收并重建安装版** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172 + M1a/Q-173 已所有者验收通过**（2026-12-21），并已按授权重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（7,053,596 B，0.1.0 未升；对应 `9b49d94` 状态）。
- **Q-174 / Phase-13 M1b 实现完成，待所有者实机验收**（设计见 [设计稿 §3](docs/design/specs/phase-13/00-editor-experience.md)）：
  - 核心行内对象锚点/命中：`semantic::LayoutBlock.object_anchor`（源自行内对象的图片块）；
    `typeset` 的 `Item::Math`/`Item::Image`/`Item::A11yImage` 增 `anchor: Option<DocPos>`
    （公式取 `Span.model` 的 `ModelMap::Anchor`，段落图片流取 `InlineSource::Anchor`；块公式/
    HTML 展开/表格/独占 `BlockKind::Image` 为 `None`）；`scene::build` 新增
    `HitPayload::InlineObject { pos }`、`ImageLightbox` 增 `anchor`；新命中 `a11y: None`
    （阅读覆盖层仍按非交互节点声明图片/公式角色）。
  - 核心链接上下文：新增 `document/link.rs::{link_context, LinkContext, LinkContextMode}`（非空
    单叶选区新建、光标处已有链接回显、引用链接回显 `ref_target`、跨叶/代码块/空白/含对象拒绝）。
  - app：新增 `richtext/links.rs`（`Ctrl+K` 顶部链接条：文字/URL/标题 + 应用/移除/取消，校验失败
    toast 保持，写入 `RichEditor::apply_link` 一步撤销，引用填 URL 转内联）与
    `richtext/inline_edit.rs`（图片/引用图顶部三字段条、公式锚定浮层：命中区下方/上方翻转 +
    TeX 输入 + `preview::math` 实时预览复用 `md_base::LayoutCache::layout_math` + Esc/外点取消）；
    `RichEditorState` 增 `link_edit`/`image_edit`/`math_edit`；点击对象经 `Scene.hits` 锚点打开，
    对象选区 Enter 等价进入；`md_base::LayoutCache::layout_math` 为浮层预览复用基座公式缓存；
    面板打开期间 `input::handle_input` 不处理画布输入。
  - 测试/守卫：核心 `tests/m1b_inline_hits.rs` 3 条；app `richtext::tests::m1b` 3 条；结构守卫
    断言 `links.rs`/`inline_edit.rs` 只用核心 `link_context`、`Scene.hits` 与模型事务；全门禁绿
    （fmt/clippy/test workspace[app lib 346]/check-size/check-secrets/`xtask selfcheck --shots`）。
  - 边界：独占 `BlockKind::Image` 块编辑属 M2，不在本轮；HTML 展开/表格内图片无模型锚点；
    右键菜单/选区工具栏/斜杠属 M1c。
- Q-172/Q-173 记录：Q-172 见 `011ce4b`（IME 预编辑临时文档占位 + 滚动内容锚点，P-054）；
  Q-173 见 `9b49d94`（M1a 显示标记 + 查找替换；`typeset/inline_markup.rs`、`richtext/find.rs`、
  `tests/m1a_show_markup.rs`、`tests_m1a.rs`）。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-174/M1b**：试 `Ctrl+K` 新建/编辑/移除链接与引用转内联、公式/图片/引用图
   点击与对象选区 Enter 编辑浮层、Esc 取消与撤销；验收通过后重建安装版（`cargo build --release
   -p aimio --locked` → ISCC，路径见 `local/paths.md` → `dist\aimio-md-0.1.0-setup.exe`）并记录。
2. **M1c**：选区浮动工具栏、右键菜单、斜杠 `/` 命令（统一 `richtext/command.rs` 命令层；先按
   官方指南核对 cpui overlay/popover 能力；本轮的 `link_context`/对象面板入口可复用）。
3. **M2**：属性块编辑重设计（先写 `specs/phase-13/01-attribute-block-editing.md`：代码块→表格→
   容器/源块→图片；独占图片块编辑归此）。
4. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并（须先定折行/一比一方案）、
   P1 `aimio-workspace`、P2 `aimio-editor`（Phase-13 之后）；fuzz 探测器
   `cargo test -p aimio-richtext --test fuzz -- --ignored`；research 下一份从 `28` 起。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，
  与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。
- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排，后端域分组入口化（P1~P4 待排期）。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）；IME 预编辑进基座排版（P-054）。
- **显示标记偏移映射**：合成标记 span 用 `ModelMap::Synthetic`；光标边界越过标记、选区终点不越过闭标记。
- **对象锚点/命中口径**：行内对象锚点由 L1 `InlineSource::Anchor` 传到 `Item` 再进 `Scene.hits`；
  编辑页点击对象只消费 `Scene.hits` 的 `HitPayload::InlineObject`/`ImageLightbox.anchor` 与模型事务，
  不自算几何；新增命中不得挂走 `a11y` 索引（阅读覆盖层按未挂 hit 的 `scene.a11y` 声明非交互角色）。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（用 Git Bash 执行，系统 `bash.exe` 是 WSL 占位）；
  `CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：M1b 后 app lib 346（含 `richtext::tests` 6 + `regressions` 2 + `m1a` 4 + `m1b` 3）；
  核心新增 `m1b_inline_hits` 3 条；全仓约 880。
- 本轮 `layout.rs` 紧贴 600 行上限（`layout_image_block` anchor 参数化以压回）；后续加行需先拆模块。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 提交：Q-172 `011ce4b`；Q-173/M1a `9b49d94`；Q-174/M1b 本轮改动已本地提交（未推送），
  安装版待 Q-174 验收后重建。

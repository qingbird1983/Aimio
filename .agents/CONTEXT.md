# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Phase-13 M1c/Q-175 完成待验收；Q-174/M1b 已验收并重建安装版** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172、M1a/Q-173、M1b/Q-174 均已所有者验收通过**（2026-12-21）；Q-174 验收后已重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（7,085,526 B，0.1.0 未升，对应 `0d8e1c3`）。
- **Q-175 / Phase-13 M1c 实现完成，待所有者实机验收**（设计见 [设计稿 §4](docs/design/specs/phase-13/00-editor-experience.md)）：
  - 核心查询：`document/activity.rs`（`SelectionActivity`/`selection_activity` 按 `editable_leaves`
    统计选区可见正文 run 的五项格式+链接激活态）；`document/convert/availability.rs`
    （`can_convert_target`/`can_insert_block` 下沉原 app 菜单可用性规则）；测试
    `tests/m1c_menu_state.rs` 2 条。
  - app：`richtext/selection_toolbar.rs`（`query::selection_rects` 定位首/末行、上方不足翻下方、
    列/滚动视口 clamp、`selection_activity` 激活态、非聚焦按钮保焦点/选区、Esc 收起、源码框隐藏、
    转换下拉）；`richtext/popup_list.rs`（转换下拉/斜杠共用列表）；`richtext/command_choices.rs`
    （核心可用性 + i18n/图标/快捷键）；`richtext/context_menu.rs`（`ui::menu_system::context`：
    撤销/重做/剪贴板/全选/五项格式/链接与移除/转换·插入分组/只读代码块的语言条+复制/行内对象编辑；
    `ui::menu_system` 恢复 `is_open_on`/`custom_item`）；`richtext/lang_bar.rs`（代码语言顶部条经
    `set_code_language`）；`richtext/slash_menu.rs`（顶层文本 `/` 触发、17 候选中英/拼音/id 过滤、
    ↑↓/Enter/Tab/Esc/点击、核心 `caret_rect` 定位、清理与转换/插入一步撤销）；`command::{run_insert}`、
    `links::{caret_in_link, remove_link}`、`inline_edit::object_at`；`input.rs` 右键落点/斜杠触发与
    键拦截/Esc 先收工具栏；`mod.rs` 状态与渲染接线。
  - 注意：右键打开持续面板/浮层（链接/代码语言/公式/图片编辑）时**不要**设 `refocus=true`，否则
    下一帧会把焦点从面板输入框抢回画布（本轮已修）。
  - 测试/守卫：app `richtext::tests::m1c` 3 条；结构守卫新增 M1c 模块只消费核心 query 与命令层
    断言；全门禁绿（fmt/clippy/test workspace[app lib 349]/check-size/check-secrets/
    `xtask selfcheck --shots`）。
  - 边界：右键菜单不含表格行列/对齐与 callout 编辑（随 M2）；代码块 pill/复制反馈待 M2（本轮右键
    复制只写剪贴板）；斜杠候选为固定 17 项目录。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-175/M1c**：试选区工具栏（五项格式/链接/转换为下拉、首行翻转、激活态、Esc、
   源码框隐藏）、右键菜单（格式/转换/插入/链接移除/代码块语言与复制/公式·图片编辑）、斜杠菜单
   （`/` 触发、中英/拼音过滤、↑↓/Enter/Tab/Esc/点击、清理/上下文门控）。验收通过后重建安装版
   （`cargo build --release -p aimio --locked` → ISCC，路径见 `local/paths.md` →
   `dist\aimio-md-0.1.0-setup.exe`）并记录。
2. **M2 属性块编辑重设计**：先写 `specs/phase-13/01-attribute-block-editing.md`（代码块→表格→
   容器/源块→图片；代码块 pill/复制、表格行列/对齐、callout 编辑、独占 `BlockKind::Image` 图片面板
   均归此；先定 RichDoc 事务+基座源投影+Scene 命中入口+浮层交互）。
3. **M3 细节与回归**：悬停操作胶囊、复制反馈、lightbox、输入规则/剪贴板回归、200KB/1MB perf、
   亮暗截图对照。
4. **M4 收尾**：结构守卫、全门禁、阶段报告、安装版构建与所有者验收。
5. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并（须先定折行/一比一方案）、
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
- **三套入口统一命令层**：工具栏/右键/斜杠的格式/转换/插入/剪贴板/链接只经 `richtext/command.rs`
  与模型事务；几何只用核心 `query::selection_rects`/`caret_rect`/`block_at`。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（用 Git Bash 执行，系统 `bash.exe` 是 WSL 占位）；
  `CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：M1c 后 app lib 349（`richtext::tests` 6 + `regressions` 2 + `m1a` 4 + `m1b` 3 + `m1c` 3）；
  核心新增 `m1b_inline_hits` 3、`m1c_menu_state` 2；全仓约 885。
- 本轮 `slash_menu.rs` 557 行、`tests_m1c.rs` 508 行接近 600 上限；`layout.rs` 仍贴近 600，后续加行先拆。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 提交：Q-172 `011ce4b`；Q-173/M1a `9b49d94`；Q-174/M1b `0d8e1c3`；Q-175/M1c 本轮改动已本地提交
  （未推送），安装版待 Q-175 验收后重建。

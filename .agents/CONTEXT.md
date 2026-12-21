# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Q-176/M2a 验收并重建安装版；Q-177/M2b（callout/源块）实现完成待验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172、M1a/Q-173、M1b/Q-174、M1c/Q-175、M2a/Q-176 均已所有者验收通过**；
  Q-176 验收后已重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,138,566 B，0.1.0 未升，对应 `8d4dc93`）。
- **M2 属性块编辑设计稿**：`docs/design/specs/phase-13/01-attribute-block-editing.md`
  （Q-176/M2a 已验收、Q-177/M2b 实现完成待验收；**图片类编辑暂全部跳过**，Q-178/M2c 暂缓、
  另开版按所有者单独要求实现）。
- **Q-177 / M2b（callout + 源块）实现完成，待所有者实机验收**：
  - 核心：`query::caret` 放开 callout 子树、`Frontmatter`/`HtmlBlock`/`Raw` 文本与
    `FootnoteDefinition` 子树；`Scene::ActionKind::CalloutEdit`（`layout_callout` 仅编辑态
    头部生成，`scene::build`/`md_base::adapters` 映射，阅读 overlay 忽略）；
    `source_box::layout_editable_source` 复用源码卡片；`layout_flow::layout_html_group`
    编辑态先截为源码框（保留原文可编辑，不展开子块）；`blocks::layout_frontmatter_block`
    编辑展开 = 摘要行（保留折叠按钮）+ 源码框（`layout_frontmatter_summary` 编辑态跳过键值卡；
    阅读展开仍键值卡）。
  - app：新增 `richtext/callout_bar.rs`（顶部面板：无/5 类型 + 标题输入 + 应用/取消；回显走
    核心 `parse_head`，写入 `RichEditor::set_callout_head` 一步撤销，去类型即普通引用；Esc 取消
    回焦）；`blocks.rs` 处理 `ActionKind::CalloutEdit`（打开面板不抢焦点）并缓存右键
    `menu_callout`；`context_menu.rs` 追加「编辑提示块…」；`input_source.rs` 扩展
    `Frontmatter`/`HtmlBlock`/`Raw` 源文本读写；`mod.rs` 接 `callout_edit`（`focus_reset`/
    选区工具栏抑制）；`lang_bar::open` 清 `callout_edit` 保持顶部条互斥。
  - **图片类暂跳过（所有者 2026-12-22 口径）**：编辑页所有图片（本地/网络、Markdown 独占/
    行内、HTML `<img>`/`<picture>` 及表格内图片）保持原图片渲染、不退化源码框；仅纯文本
    HTML 块显示可编辑源码框。实现：`layout_flow::html_blocks_have_image` 含图时跳过源码框
    保持展开预览；`query::caret::{editable_pos, block_is_editable_area}` 对含图片 `HtmlBlock`
    返回 false。图片类编辑（原 Q-178）暂缓、另开版按所有者要求重做。
  - 注意（本轮踩坑）：
    - 新模块名 `callout_bar.rs`（不是 `callout_panel.rs`——结构守卫把后者列为已删除旧模块
      不得同名回潮）。
    - frontmatter 展开态若只画源码框会丢失折叠按钮；必须保留摘要行（按钮 `FrontmatterToggle`
      在摘要行生成）再接源码框。
    - `layout.rs` 行数贴 600 上限：新增块逻辑放 `blocks.rs`/`layout_flow.rs` helper，勿直接堆。
    - HTML 编辑态源码框依赖 `LayoutBlock.edit_source`；阅读态仍展开子块，不回归预览。
    - 含图 HTML 块不能走源码框：否则点击编辑图片退化成源码（所有者已明确否决）。
  - 测试/守卫：核心 `tests/m2_containers.rs` 3 条；app `richtext::tests::m2b` 3 条（另含
    本地/网络 HTML 图片保持预览、无源码框、点击不改文档）；结构守卫新增 M2b 断言；
    `m4_edit_display` 作用域与 HTML/frontmatter 断言按新口径更新。
  - 边界：`Definition` 块编辑入口顺延；图片类编辑暂全部跳过（另开版）；横滚滚动条拖拽留
    M3；代码块右键「复制代码」仍无胶囊反馈。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-177/M2b**：试 callout（点正文编辑/撤销；点头部开顶部面板改类型/标题
   一步撤销；选「无」转普通引用；右键「编辑提示块…」；Esc 取消回焦）；frontmatter（点折叠
   摘要展开 → 摘要行+源码框，点源码输入/撤销/非法 YAML 原样保留，点折叠回收起；阅读预览
   仍键值卡）；HTML（纯文本 HTML 源码框可编辑，含图片 HTML 保持图片预览、点击不进编辑，
   本地/网络同口径；阅读预览仍渲染展开）；脚注定义正文编辑。
   验收通过后重建安装版（`cargo build --release -p aimio --locked` → ISCC，路径见
   `local/paths.md` → `dist\aimio-md-0.1.0-setup.exe`）并记录。
2. **图片类编辑（暂缓 · 另开版）**：所有者会另提单独实现要求并另行排期；不要按旧 Q-178
   草案开工；本阶段只保持编辑页图片原样渲染。
3. **M3 细节与回归**：悬停操作胶囊补齐、滚动条拖拽、lightbox、输入规则/剪贴板回归、
   200KB/1MB perf、亮暗截图对照。
4. **M4 收尾**：结构守卫、全门禁、阶段报告、安装版构建与所有者验收。
5. 其余 backlog：roundtrip 长尾（空行+缩进子列表）、math 行内 CJK Tok 合并、P1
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
- 测试基线：M2b 后 app lib 355（含 `richtext::tests::m2b` 3 条）；核心 `m2_containers` 3 条。
- 单文件 600 上限须保持：`layout.rs` 现 599 行；新增块逻辑优先放 helper 模块。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 提交：Q-172 `011ce4b`；Q-173/M1a `9b49d94`；Q-174/M1b `0d8e1c3`；Q-175/M1c `0188a95`；
  Q-176/M2a `8d4dc93`；Q-177/M2b 含图片保持预览修复已本地提交（未推送；初步提交 `37f7bf6`，
  后续修复见 `git log`），安装版待 Q-177 验收后重建。
- `w5_table_lightbox` 测试曾与并行自检冲突失败一次，单独/顺序全量通过（非回归）；收尾门禁顺序执行。

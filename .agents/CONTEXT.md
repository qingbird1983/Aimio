# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Phase-20 编辑器强化：M1/M2 已验收并重建安装版，M3 块手柄/块菜单/上下移动实施中** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- 规划已定稿：Phase-20 编辑器强化（三轮 grilling「按推荐」）；方案
  `docs/design/plans/phase-20-editor-strengthening.md`、设计稿
  `docs/design/specs/phase-20/00-editor-strengthening.md`。
- **M1 输入手感：已实现（`aa06618`）→ 所有者 2026-12-24 实机验收通过 → 重建安装版
  `dist\aimio-md-0.1.0-setup.exe`（8,072,657 B，2026-12-24 10:11，0.1.0 未升）→ 验收记录提交
  `ec69a1e`**：
  - 核心 `document/inline_rules.rs::apply_input_assist` + `RichEditor::type_text_assisted`：
    定界符自动转换、智能标点（`--`→`—`、`...`→`…`）、自动配对（`(` `[` `"` `'`；不含 `* _ ~ = \``）；
    单事务 `EditKind::Typing` 与键入同分组。
  - 配置 `Config.input_assist` 默认 `true`；设置 › 外观 › 文档「输入辅助」开关；app `richtext/input.rs`
    非 IME 路径按开关接 `type_text_assisted`；代码块仅括号/引号配对，源码框走源事务不参与。
- **M2 嵌套容器与 `Definition` 编辑：已实现（`bf36d96`）→ 所有者 2026-12-24 实机验收通过 → 重建安装版
  `dist\aimio-md-0.1.0-setup.exe`（8,080,396 B，2026-12-24 11:11，0.1.0 未升）→ 验收记录提交（CHANGELOG /
  roadmap / 设计稿 / 方案 / CONTEXT）**：
  - 核心新增 `document/convert/nested.rs`（`convert_scope` / `can_convert_local` / `can_insert_nested` /
    `set_block_kind_local` / `insert_block_nested`）；`convert/apply.rs` 与 `availability.rs` 接入；
    作用域口径见设计稿 §4.1：顶层 `List` 控目标（段落/三种列表）与顶层 `Blockquote` 控目标
    （段落/引用）保留 Phase-11 容器级转换；其余目标在最近公共父容器的局部兄弟块上转换（不脱出容器）；
    容器内插入一律局部（段首/段尾直接拼接、中间拆分、空段落替换、嵌套表格拒绝）。
  - `Definition`：编辑态在 `typeset/source_box.rs` 按原文位置显示源码框（阅读态保持 0 高；
    `typeset/cache.rs` 全 Definition 跳过只在非编辑态生效）；`query/caret.rs` 放开可编辑；
    `aimio-editor/source_box.rs` 源码上下文加入 Definition；`document/source.rs::set_source_block`
    拒绝空 Definition 源；`edit_source_block` 一步撤销。
  - app：`richtext/slash_menu.rs` 门控改为 `is_text_block`（顶层或容器内段落/标题文本叶；仍排除
    表格单元格/代码块/源码框）；右键「转换为/插入」随核心可用性自动启用；确认清理 `/query` 与
    转换/插入同一 `EditKind::Structure` 事务（一步撤销回确认前）。
  - 测试：核心 `tests/phase20_m2.rs` 3 条（嵌套转换矩阵、嵌套插入矩阵、Definition 编辑态源码框/
    阅读隐藏/源码事务/空源拒绝）；app `richtext/tests_phase20_m2.rs` 2 条（列表项内 `/code` 与引用内
    `/table` 斜杠插入并一步撤销；Definition 源码框可见/编辑/一步撤销）；旧断言按新口径更新
    （`phase11_structure`、`m1c_menu_state`、app `tests_m1c`）。
  - 门禁（2026-12-24）：fmt / clippy `-D warnings` / 全仓测试（92 target 全过）/ check-size /
    check-secrets 通过；`cargo xtask selfcheck --perf` 通过（`wysiwyg_200k` steady p95 2.51 /
    scroll 5.77 / type 7.68ms；`wysiwyg_code` type p95 12.04ms；1MB heavy PASS；宫格 p95 1.4ms）；
    无绘制变化，未跑 `--shots`。
- **M3 块手柄/块菜单/`Alt+↑/↓`：实施中**（仅顶层块；手柄悬停/光标所在块显示于正文列左缘外侧
  gutter；菜单四项：上移/下移/复制 Markdown/删除块；快捷键可录制）。
- 未实施：Phase-20 M4（顶层块拖拽排序 + 收尾报告）。

## 证据 / 门禁

- 规划轮、M1/M2 实现与验收记录见 git 历史、`CHANGELOG.md` 与设计稿 §3/§4；M1/M2 安装版均已重建。

## 下一步

- 实施 Phase-20 M3（核心 `document/block_ops.rs` 移动/删除事务与字节保真 + `RichEditor` façade；
  app `richtext/block_handle.rs` 手柄与菜单；`Alt+↑/↓` 快捷键进 DEFS 可录制；核心与 Harness 测试、
  结构守卫扩展；门禁 + perf + shot；设计稿 M3 实施记录；提交后请所有者实机验收 → 重建安装版）。
- M4 开工前按设计稿核对 cpui 指针/拖拽能力（M3 期间一并查清）。
- 其余 backlog 不变：§3.1 代码卫生剩余 200~450 行函数约 22 个（未指派）。

## 风险 / 待留意

- M2 已知边界：编辑态窗口化滚动时，离屏 Definition 的估算高度仍为 0（`typeset/cache_estimate.rs`），
  进入视口后按实测源码框高度替换；仅影响视口外滚动条占位，不影响编辑与阅读。
- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。

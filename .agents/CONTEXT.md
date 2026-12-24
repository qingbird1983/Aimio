# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Phase-20 编辑器强化：M1 已验收并重建安装版，开始 M2** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- 规划已定稿：Phase-20 编辑器强化（三轮 grilling「按推荐」）；方案
  `docs/design/plans/phase-20-editor-strengthening.md`、设计稿
  `docs/design/specs/phase-20/00-editor-strengthening.md`。
- **M1 输入手感：已实现（`aa06618`）→ 所有者 2026-12-24 实机验收通过 → 重建安装版
  `dist\aimio-md-0.1.0-setup.exe`（8,072,657 B，2026-12-24 10:11，0.1.0 未升）**：
  - 核心 `document/inline_rules.rs::apply_input_assist` + `RichEditor::type_text_assisted`：
    定界符自动转换（`**粗**`/`__粗__`/`*斜*`/`_斜_`/`~~删~~`/`==高亮==`/`` `代码` ``）、
    智能标点（`--`→`—` 非行首/空白后、`...`→`…`）、自动配对（`(` `[` `"` `'` 补闭合/包裹选区；
    口径收敛为不含 `* _ ~ = \``，避免与定界符转换冲突）；单事务 `EditKind::Typing` 与键入同分组。
  - 配置 `Config.input_assist` 默认 `true`；设置 › 外观 › 文档「输入辅助」开关（中英文案）；
    app `richtext/input.rs` 非 IME 路径按开关接 `type_text_assisted`；代码块仅括号/引号配对，
    源码框走源事务不参与；粘贴/多字符/IME/全角不触发。
  - 测试：核心 `tests/phase20_input_assist.rs` 5 条 + app `richtext/tests_phase20_m1.rs` 2 条 +
    设置 `settings::reading::tests::input_assist_switch_updates_config_and_persists` 1 条。
  - 门禁（2026-12-24）：fmt / clippy `-D warnings` / 全仓测试（91 target 全过）/ check-size /
    check-secrets 通过；`cargo xtask selfcheck --perf` 通过（`wysiwyg_200k` steady p95 2.98 /
    scroll 5.82 / type 7.94ms；`wysiwyg_code` type p95 12.94ms；1MB heavy PASS；宫格 p95 1.2ms）。
- 未实施：Phase-20 M2（嵌套容器斜杠/块转换 + `Definition` 编辑）、M3（块手柄/菜单/`Alt+↑/↓`）、
  M4（拖拽排序 + 收尾）。

## 证据 / 门禁

- 规划轮与 M1 实现/验收记录见 git 历史与 `CHANGELOG.md`；M1 验收后安装版已重建。

## 下一步

- 正在实施 Phase-20 M2：嵌套容器内斜杠与块转换（核心 `convert`/`availability` 扩局部容器作用域 +
  app 斜杠/右键接线）与 `Definition` 编辑入口（编辑态源码框、阅读隐藏）；M2~M4 待实施。
- 其余 backlog 不变：§3.1 代码卫生剩余 200~450 行函数约 22 个（未指派）。

## 风险 / 待留意

- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。

# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Phase-20 编辑器强化已完成：M1~M4 全部所有者验收通过并重建安装版，拖拽动效顺延 backlog** · 分支 `main`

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
- **M3 块手柄/块菜单/`Alt+↑/↓`：已实现（`bb76bf0`）→ 实机修复悬停保持（`3c52119`）→ 所有者 2026-12-24
  实机验收通过（「可以点击到了」）→ 已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（8,093,595 B，
  2026-12-24 12:27，0.1.0 未升；记录 `a7dff23`；验收条见 `CHANGELOG.md`）**：
  - 核心新增 `document/block_ops.rs`（`BlockMove`/`can_move_block`/`move_block`/`move_block_to`/
    `delete_block`/`block_markdown`）与 `RichEditor` façade（`Structure` 一步撤销）；`sync.rs`
    未改仅挪位块复用旧原文切片（重排字节保真）。选区口径：块内选区保持、跨块选区折叠到 caret；
    删除后光标落下一块起点/上一块起点/空文档占位；邻块源码框落 `Text` 起点。
  - app 新增 `richtext/block_handle.rs`：仅顶层块手柄（悬停或光标块，失焦且无悬停隐藏；
    gutter 定位，窄窗/窄列不压侧栏并收窄不覆盖正文列首字符；自绘圆气泡按钮 `GripVertical`、
    Role/aria/tooltip/Enter·Space）；`menu_system::dropdown` 四项（上移首块禁用、下移末块禁用、
    复制 Markdown 写剪贴板 + toast、删除块 danger，显示快捷键提示；Esc/外点关闭并回焦画布）。
  - 实机修复（2026-12-24，`3c52119`）：手柄悬停保持覆盖正文列左侧留白（gutter，含手柄与正文间
    缝隙），鼠标移向手柄不再中途消失/跳走（此前只在指针进入手柄矩形时保持，经过缝隙即清空悬停）；
    窄列手柄 `x` 不小于留白左缘不压侧栏。app 测试增至 5 条（新增悬停经留白保持并点击弹菜单回归）。
    修复后已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（8,093,595 B，2026-12-24 12:27，0.1.0 未升）
    待所有者复验。
  - 快捷键：DEFS 新增 `block_move_up`/`block_move_down` 默认 `alt-up`/`alt-down`（可录制）；
    Named 编辑键在画布聚焦时被 cpui `.ime()` 占用，由 `richtext/input.rs` 按生效键位消费执行，
    其余键型走全局 `ui.action`。
  - 测试：核心 `tests/phase20_m3.rs` 5 条；app `richtext/tests_phase20_m3.rs` 4 条；结构守卫扩展。
- **M4 顶层块拖拽排序 + 收尾报告：已实现（`cb607b0`）→ 所有者 2026-12-24 实机验收通过（「算通过」，
  拖拽动效「后期再加」顺延 backlog）→ 已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（8,098,441 B，
  2026-12-24 12:52，0.1.0 未升；验收条见 `CHANGELOG.md`）**：
  - app 新增 `richtext/block_drag.rs`：手柄按下事件帧（`input.pressed && handle.pressed()`）+
    `ui.grab` 进入候选、位移 ≥5px 进入拖动（未过阈值松开仍点开菜单）；落点按可见顶层块中点得
    插槽，原位不显示指示线/无操作；指示线正文列宽 ×2px `theme.accent`（固定 widget id + 不可拦
    指针 + `Role::Image` aria「拖放落点」）；边缘 28px 内每帧自动滚动 ±12px；Esc/右键/取消/指针
    丢失取消无变更；释放走 `command::run_move_block_to`（`Structure` 一步撤销、`after_edit`、回焦）；
    `block_drag_engaged` 在 `input`/`shortcuts`/右键菜单早退隔离；取消后按住不放不会重启（P-060）。
  - 测试：app `richtext/tests_phase20_m4.rs` 3 条（阈值/指示线/原位/拖到末尾一步撤销；未过阈值
    松开弹菜单/Esc/右键取消无变更不弹右键菜单；长文档底边自动滚动/暗色主题指示线）；结构守卫扩展；
    设计稿 §6.1 实施记录；阶段报告 `docs/design/specs/phase-20/report.md`；pitfalls P-059/P-060。
  - 拖拽动效（被拖块跟随浮卡/落位让位动画）按所有者决定顺延 backlog（roadmap §3 编辑器行）。

## 证据 / 门禁

- 规划轮、M1~M4 实现与验收记录见 git 历史、`CHANGELOG.md` 与设计稿 §3.4/§4.3/§5.1/§6.1；
  M1~M4 安装版均已重建（最终 `dist\aimio-md-0.1.0-setup.exe` 8,098,441 B，2026-12-24 12:52）。
- M4 门禁（2026-12-24）：`cargo xtask selfcheck --perf --shots` 全绿（fmt / clippy / 全仓测试 /
  check-size / check-secrets；`wysiwyg_200k` steady p95 2.68 / scroll 7.71 / type 8.97ms；
  `wysiwyg_code` type p95 13.29ms；`wysiwyg_1m` heavy open 2213ms、scroll p95 48.91ms PASS；
  宫格 p95 1.2ms；10 张标准页自检图 PASS）；Phase-20 阶段报告 `docs/design/specs/phase-20/report.md`。

## 下一步

- Phase-20 已全部收尾（无进行中阶段）。按所有者指示起下一轮：候选 backlog 见 roadmap §3
  （块拖拽动效顺延、多选块/属性面板、图片类编辑另开版、源码编辑器增强、表格增强、1MB 编辑页性能
  专项等）；§3.1 代码卫生剩余 200~450 行函数约 22 个（未指派）。
- 新建阶段仍需按治理流程：先方案/设计稿（grilling）→ 里程碑 → 验收 → 重建安装版。

## 风险 / 待留意

- **覆盖层大文档滚动余量**：`wysiwyg_1m` heavy 滚动 p95 约 48~49ms（阈值 50ms）；覆盖层按钮/指示线
  必须固定 widget id（P-059），拖拽手势用按下事件帧（P-060）；做拖拽动效浮卡前先复核 1MB 基准。
- M2 已知边界：编辑态窗口化滚动时，离屏 Definition 的估算高度仍为 0（`typeset/cache_estimate.rs`），
  进入视口后按实测源码框高度替换；仅影响视口外滚动条占位，不影响编辑与阅读。
- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。

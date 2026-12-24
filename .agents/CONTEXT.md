# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-200 编辑闭环 + Q-202 输入框设计标准待所有者验收；编辑功能闭环总表与 Q-201 隐藏面板统一浮层排下一轮** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-199 / Q-200 基础编辑与编辑会话闭环：代码与文档已提交（`5eb5e91`、`0e26d4e`、`1ccd597`），待所有者实机验收；安装版未重建**：
  - 编辑态保留行尾空白（光标逐格前进，阅读态仍 trim）；定界符转换后退出新格式、闭字符跳过、转换后紧接 Backspace 还原字面、空配对退格整对删、Tab 跳出配对（代码块除外）。
  - 编辑→阅读立即同源刷新（`flush_rich_to_reading` + 后台解析经 `ui.waker()` 唤醒），再切编辑保留内存内容。
  - 新建文档为内存草稿：直接落编辑态并聚焦、不提前写盘/不进侧栏最近，首次保存才写盘并登记；取消未保存清标记；三选确认保留。
- **Q-202 输入框统一设计标准与原生粗焦点环清零：已提交（`94fc8f1`），待所有者实机验收**：
  - `crates/aimio-app/src/ui/input.rs` 提供 `TextField`（外框圆角/1px 边框/聚焦 1px accent 发丝线，内层 `unframed()` 无原生 3px 焦点环）与复合输入框 `frame`；全仓 `ui.text_input` 调用清零（设置页、重命名、快捷打开、编辑页链接/图片/公式/callout/语言/查找替换条）。
  - 从源头堵死：`tests/structure_guard.rs::raw_text_inputs_go_through_design_system` 禁止直接调用 `ui.text_input` / `ui.textarea`；`tests/input_focus_style.rs` 像素断言聚焦后外壳外 2px 无蓝色、边框为 accent 发丝线。
  - 标准：`docs/design/ui/layout-standards.md` §5 + `crates/aimio-app/AGENTS.md` 视觉纪律；术语「裸态」见 `docs/glossary.md`（出现 3px 粗焦点环 = 裸态）。
- **编辑功能闭环总表与裸态治理：`docs/design/ui/editing-flow-checklist.md`（活文档）**：
  - 从简单到复杂 A 基础输入 / B 输入辅助 / C 行内对象 / D 块级编辑 / E 会话持久化 / F 查找替换与隐藏面板 / G 质量边界；每项列闭环链路、现状、缺口去向、证据；规则 5 定义裸态禁令与输入框专项标准。
  - 已确认裸态集中区：链接、行内图片/引用图、callout 标题、代码语言顶部条占正文流；查找替换（富编辑+源码）共用裸条；行内公式浮层已有弹层样式待补边界。**Q-201（backlog 下一轮首项）**统一浮层宿主后逐个迁移，未闭环不露入口。
- **统一输入框的已知边界**：仅处理文本框焦点粗环；其他原生控件的键盘焦点环（如 `ui.button` / 自绘 `.focusable()`）未在本轮改动，随 Q-201 裸态走查统一处理。

## 证据 / 门禁

- Q-200：核心 `tests/editing_trailing_space.rs`、`tests/phase20_input_assist.rs`，app `tests_editing_session.rs`、`tests_trailing_space.rs`、`tests_phase20_m1.rs`、`tests/phase17_home_quick_open.rs`；全仓测试通过，fmt / clippy `-D warnings` / check-size / check-secrets 通过；`selfcheck --perf` 未跑（Q-202 轮只跑 `--shots`）。
- Q-202：`tests/input_focus_style.rs`、`structure_guard` 新守卫；全仓测试 `cargo test --workspace --locked --offline` 通过；fmt / clippy `-D warnings` 通过；`cargo xtask selfcheck --shots` 全绿（8 张标准页自检图 PASS）；check-size / check-secrets 通过（briefs/tmp 既有提醒）。

## 下一步

1. 所有者实机复验 Q-200/Q-202：新建自动编辑且不落盘、保存才写盘、编辑↔阅读同步、行尾空格光标、输入辅助退出/回退/Tab/空配对退格；设置编辑模型商名称框/链接地址框聚焦只留蓝色发丝线。
2. 验收通过后重建安装版 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 不升）并回填 CHANGELOG / roadmap / CONTEXT。
3. 下一轮 Q-201：统一浮层宿主（遮罩/锚定/翻转/外点/Esc/回焦/亮暗/无障碍/几何测试），依次迁链接、行内图片、callout、代码语言、查找替换（富编辑+源码）；附带按总表复核 A07/A09~A11、D01~D07，未闭环项写明移交；其它界面裸态最后统一走查。

## 风险 / 待留意

- 新建草稿未保存前不落盘、不进侧栏/最近，是现行口径；不要照搬 ArcMD 自动保存/按标题改名。
- 输入框标准只覆盖文本输入；其它原生/自绘控件的 3px 键盘焦点环仍在，处理前先定发丝线焦点替代方案，勿简单把 `theme.ring` 设透明丢失无障碍焦点指示。
- Q-200 仍待验收；未验收前不重建安装版、不宣称完成。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径（`C:\Program Files\Git\bin\bash.exe`）。
- check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒（briefs 由所有者自管）。

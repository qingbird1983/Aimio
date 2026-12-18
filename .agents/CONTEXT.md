# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W1 模型/编解码/事务/撤销/不变量通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0、W1 已通过**（roadmap §1.1）：`crates/aimio-richtext` 逻辑层完备（模型/导入/导出/
  编辑事务/快照撤销/不变量/fuzz），W2 待开工。
- `aimio-richtext` 当前结构：
  - `model.rs`（RichDoc/Block/BlockKind/BlockId/PlacePath/DocPos/DocSelection/位置导航/`editable_leaves`/
    语义哈希）+ `text.rs`（`RichText`/`Run`/`Marks`/行内对象与编辑辅助）；
  - `import.rs`（复用 aimio-md AST + 源范围 + callout 正文重解析 + HTML 格式标签配对 + 表格列归一化 +
    对象 marks 清洗）；
  - `inline.rs`（栈式 marks 序列化、字符引用空白逃逸、边界不往返自动 HTML 标签回退）+ `export.rs`
    （顶层块规范化序列化、源区间补丁、`edit_block`/`replace_block`）；
  - `edit.rs`（纯函数 `insert_text`/`delete_selection`/`split_block`/`toggle_format`/`toggle_task`、
    `EditPlan`/`SourcePatch`/`EditError`/`FormatMark`）+ `mutation.rs`（删除/插入/剪枝/任务项降级）+
    `sync.rs`（顶层块 diff → 源区间补丁 → `source` 与 `origin_hash` 同步）；
  - `history.rs`（快照历史 `History`：100 步 / 256MB 近似字节；连续 Typing/Deleting 按 kind+group+选区
    相接合并；IME/结构/格式独立一步；undo/redo 恢复 `doc`/`source`/选区；`RichEditor` façade）+
    `invariants.rs`（`check_invariants`，debug 下 apply 自动跑）。
  - 测试：`tests/roundtrip.rs` 10 测、`tests/edit.rs` 14 测、`tests/fuzz.rs` 4 测（4 种子 × 90 步随机编辑，
    每步不变量 + 导出→重导入语义哈希 + undo→redo 精确还原）。
  - 根 `Cargo.toml` `[workspace.dependencies]` 尚未登记 `aimio-richtext`（W2 接 app 时再加）。
- 原型 `crates/aimio-app/examples/wysiwyg_lab/`（W0；`main.rs`+`layout.rs`）仍在；W2 正式
  `aimio-app/src/richtext/` 组尚未建。
- 文档已同步：设计稿 §3/§4.1/§4.2/§4.3/§11（W1 记录 + 快照历史定稿 + 实测数据）；roadmap Phase-10
  状态；CHANGELOG；02-app-modules；根 AGENTS 仓库地图；`crates/aimio-richtext/README.md`。

## W1 实测结果（2026-12-19）

- `cargo test -p aimio-richtext`：roundtrip 10 + edit 14 + fuzz 4 全过。fuzz 每种子迭代 90 步（实际应用
  60~66 步，非法操作返回 `EditError` 不计历史）；末尾全部 undo→redo 精确还原初始/最终文档与选区。
- 快照历史基准（release，200,170 bytes / 1,640 块，90 次 IME 提交）：≈0.99 ms/步，90 步
  `undo_bytes` ≈ 34.9 MB；远低于 256MB 预算 → 定稿整文档快照（不实现块补丁逆操作）。
- 门禁（2026-12-19）：见下方命令；本轮提交前全绿（check-size 仅既有 briefs 66>30 提醒）。

## 下一步（新会话从这里开工）

1. **W2 锁/编辑两态与首屏编辑**：`App.page_locked` 默认 `true`；顶栏 `layout_segment` 三分段改锁按钮
   （Lock/Unlock + i18n aria/tooltip/键盘）；更多菜单加源码/分栏/阅读编辑页入口；翻译互斥（翻译中禁解锁
   并提示、解锁页禁翻译入口/快捷键/选区翻译、锁回恢复）；锁住阅读沿用现有预览；解锁导入 `App.editor`
   换 `RichEditor` 并搭 `crates/aimio-app/src/richtext/` 组（几何/窗口化/按块哈希缓存/块绘制/输入/IME），
   接 `preview/inline_text` 样式规格；写回经 `bridge` 更新 `App.editor`/dirty/预览防抖；根
   `Cargo.toml` 登记 `aimio-richtext`；Harness 行为测试 + 布局数值断言。
2. **W3~W5**：结构编辑（Enter/Backspace 合并/缩进/任务/引用/callout）、格式命令 + 右键菜单、跨块选区、
   模型查找替换、源码/分栏同步重导入 → 表格/代码/公式/Mermaid/HTML/frontmatter/图片 → 视觉/性能/
   自检矩阵/阶段报告。
3. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 既定门禁；
   commit 在自测合格后主动执行；版本号默认不升。

## W2 开工注意（W1 遗留边界）

- `RichEditor` 的 W1 操作集有意收窄：多行插入仅代码块允许；`split_block` 仅段落/标题中间；跨块删除仅
  顶层段落/标题间与同表格跨单元格；格式切换首尾空白 trim、只含空白报 `Unsupported`；任务勾选无子块
  空项降级普通列表项。其余结构/快捷键/粘贴/查找规则 W2~W4 补。
- 行内 marks 常规序列化在边界不往返时退回 HTML 标签（`<strong>`/`<em>`/`<del>`/`<mark>`），导入侧配对
  还原 marks、未配对留 `RawHtml`；界面层只渲染 marks（不显示源标签），保存文件可能含这些标签。
- callout 子块正文按预览同口径重解析（嵌套 source 相对正文；仅顶层 source 用于补丁）；列表 spread
  不入模型；空文档允许零块，插入文本自动建段落。
- P-047：引用链接/图片/脚注引用逐块重解析须附定义块上下文；fuzz 整篇核对已规避。
- 原型 `layout.rs` 为 spike 代码不直接搬运；W0 未验证真实系统 IME 候选窗与真实键盘布局（W2/W5 实机）。
- 既有债务仍在 roadmap backlog（代码卫生、thumbnail 偶发测试、Phase-8 剩余、Phase-1 §10 卸载核验）。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo run --release -q -p aimio-app --example wysiwyg_lab -- --check|--bench`
- `cargo xtask selfcheck --shots`
- `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W0 spike 通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0 已通过**（roadmap §1.1）：`aimio-richtext` 往返原型 + cpui 可编辑块原型均达标，W1 待开工。
- 新 crate `crates/aimio-richtext`：W0 范围 `model.rs`（RichDoc/Block/RichText/Runs/Marks/BlockId/
  DocPos/Eol/Align/CalloutHead/ImageRef）、`import.rs`（复用 aimio-md AST + 源范围 + callout 正文重解析）、
  `export.rs`（规范序列化 + 源区间补丁 `edit_block`/`replace_block`）；测试 `tests/roundtrip.rs` 10 测。
  W1 待补：编辑规则/事务/撤销/随机编辑 fuzz；根 Cargo.toml `[workspace.dependencies]` 尚未登记
  `aimio-richtext`（W2 接 app 时再加）；crate 由 `crates/*` 自动成为 workspace 成员。
- 原型 `crates/aimio-app/examples/wysiwyg_lab/`（`main.rs` + `layout.rs`）：`--check` 10 项、`--bench`
  200KB release 实测；W2 正式 `aimio-app/src/richtext/` 组尚未建（02-app-modules 组表待 W1/W2 补）。
- 文档已同步：设计稿 §4.1 `InlineObject::ImageRef` + §11 W0 记录；roadmap Phase-10 状态；CHANGELOG；
  architecture/overview；02-app-modules（逻辑 crate 列表/依赖行）；standards/01 crate 表；根 AGENTS
  仓库地图；`crates/aimio-richtext/README.md`；新 pitfall P-047。

## W0 实测结果（2026-12-19）

- `cargo test -p aimio-richtext`：10 passed（语料 16 组未编辑字节一致、逐块序列化重导入语义一致且二次
  稳定、编辑/拆分/表格/CRLF 邻块不变、引用定义上下文、非法编辑拒绝）。
- `wysiwyg_lab --check`（release）：focus / typing / cross-block drag selection / replace cross-block /
  double-click word / IME preedit+commit（含像素差分确认预编辑已绘制）/ code block edit / table cell
  edit+Tab / scroll follows caret / drag auto-scroll 全 PASS。
- `wysiwyg_lab --bench`（release，1300×820，200,060 bytes / 1,670 blocks）：open≈25ms（一次性全量排版）；
  稳态滚动 p95 0.46ms、单字输入 p95 0.56ms（预算 16.7ms，PASS）；滚动后 view_offset=480。
- 门禁（2026-12-19 全绿）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  -- -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --shots`、check-size（全部
  通过；仅既有 briefs 66>30 提醒）、check-secrets（219 文件通过）。

## 下一步（新会话从这里开工）

1. **W1 模型与编解码**：在 `aimio-richtext` 补 `edit.rs`（纯函数编辑规则/事务/`EditPlan`/撤销逆操作；
   文档 §4.3 块补丁 vs 快照撤销按实测定稿）、语义等价/随机编辑不变量 fuzz（BlockId 唯一、runs 界内
   不重叠、行内对象仅单字符 U+FFFC、代码块无 marks、撤销重做还原、序列化重导入等价）；补齐 W0 未覆盖
   语法边界（表格公式转义、转义字面量等）。同步文档（已提前登记 crate 与依赖；补齐 `richtext/` 组说明
   到 02-app-modules / aimio-app AGENTS）。
2. **W2**：锁/两态（`App.page_locked`、顶栏锁按钮替布局分段、更多菜单源码/分栏入口、翻译互斥与提示、
   默认为锁住）；重建 `aimio-app/src/richtext/`（几何/窗口化/按块哈希缓存/块绘制/输入/IME），接
   `preview/inline_text` 样式规格；根 Cargo.toml 登记 `aimio-richtext` 依赖；Harness 行为测试 + 布局
   数值断言；之后 W3 结构/格式/查找 → W4 表格/复杂块 → W5 视觉/性能/验收。
3. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 既定门禁；
   commit 在自测合格后主动执行。

## 未决 / 注意

- 原型未验证真实系统 IME 候选窗与真实键盘布局（离屏 Harness 限制，W2/W5 实机验收）。
- P-047：引用链接/图片与脚注引用的逐块重解析测试需附文档内定义块（Definition/FootnoteDefinition）。
- callout 子块正文按预览同口径重解析（嵌套子块 source 相对正文；仅顶层块 source 用于补丁）；列表
  spread 不入模型（语义哈希忽略，编辑块规范化为紧凑列表）。
- 原型 `layout.rs` 是 spike 代码（示例目录，不进正式产物、未按 600 行/源码占比门禁衡量），W2 正式组
  另写/抽薄，不直接搬运；W0 未扩展 `preview/inline_text`（W2 再决定直接扩展或新 `richtext/layout/inline.rs`）。
- 既有债务仍在 roadmap backlog（代码卫生、thumbnail 偶发测试、Phase-8 剩余、Phase-1 §10 卸载核验）。
- 门禁命令：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo run --release -q -p aimio-app --example wysiwyg_lab -- --check|--bench`；
  `cargo xtask selfcheck --shots`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

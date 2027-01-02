# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线与补丁：`v0.5.0`（tag 对象 `ae35de1aeafeb444824f74a84d6d0cf4d6783a53`，指向 commit `9da2ac3e45f42eed85f79c1810d9879eb6d89a01`，2026-12-31 发布）
- 快照日期：2027-01-02（Q-253 从 `v0.4.3` 升级）
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-documents`、`crates/cpui-notify`、`tools`、`scripts`、`assets`、`about.toml`、
  `README.zh-CN.md`、`Cargo.lock` 与 `crates/cpui/tests`。

## 本地补丁（相对上游 0.5.0）

**12 个源码文件改动，两组补丁：焦点环宽度可主题配置（Q-203 / ADR-0022）+ 运行时换字体（Q-225-B）**

### A. 焦点环宽度可主题配置（Q-203 / ADR-0022）

| 文件 | 改动 |
|---|---|
| `crates/cpui/src/theme.rs` | `Theme` 新增 `focus_ring_width: f32`（默认 3.0，保持上游行为；`sizes()` 初始化） |
| `crates/cpui/src/style.rs` | `Style::focus_ring` 与 `field_frame` 改读 `theme.focus_ring_width`（删除固定常量 `FOCUS_RING`） |
| `crates/cpui/src/paint.rs` | `Ink` 携带 `focus_ring_width` 并参与 Hash（作用域主题/损伤判定） |
| `crates/cpui/src/context/damage.rs` | 富文本链接环 reach 改读 `Ink::focus_ring_width` |
| `crates/cpui/src/rich.rs` | 富文本链接焦点环宽度改读 `p.theme.focus_ring_width` |
| `crates/cpui/src/ui/slider.rs` | 滑块 thumb 焦点光环扩展宽度改读 `theme.focus_ring_width` |

- 上游候选：**Theme 可配置焦点环宽度（默认 3px）**；上游合入后删除本补丁。应用层由
  `crates/aimio-app/src/ui/tokens.rs::app_theme` 设 `focus_ring_width = 1.0`、`ring = accent`（全局蓝色发丝环），
  见 `docs/design/adr/ADR-0022-ui-component-ladder-and-focus-ring.md`。

### B. 运行时换字体（Q-225-B）

| 文件 | 改动 |
|---|---|
| `crates/cpui-render/src/text/font.rs` | `FontSet::MAX_STACKS` 8→10（容纳文档/代码两个自定义栈；KaTeX 8 栈顺序不变） |
| `crates/cpui/src/lib.rs` | 重新导出 `installed_fonts`（系统字体下拉数据源） |
| `crates/cpui/src/context.rs` | `Context` 新增待应用字体、已应用字体与换字体标记；帧末 `Renderer::set_fonts` 成功后置 `repaint` |
| `crates/cpui/src/context/settings.rs` | `Context::set_fonts` / `current_fonts` / `take_fonts_changed` |
| `crates/cpui/src/ui.rs` | `Ui::set_fonts`（帧内请求，帧末应用，下一帧按新字体排版/绘制） |
| `crates/cpui/src/app/runner.rs` | 任一窗口换字体后使其共享字体系统的全部窗口 `invalidate` 并重绘 |

- 0.5.0 升级差异：`cpui-test/src/harness.rs` 补丁**取消**（0.5.0 的 `Harness` 已无 `fonts` 字段、
  `Offscreen::resize` 不再重载字体；`Context::current_fonts()` 仍保留供 Aimio 测试使用）；
  `context.rs` 3 处（0.5.0 新增 `ime_reset` 字段、`else if !self.custom_damage.is_empty()` 分支）与
  `lib.rs` 1 处（`pub use cpui_render` 列表新增 `PixelRect`）需手工合入，其余文件随行偏移自动重放。
- 上游候选：**高层运行时换字体入口（`Context`/`Ui::set_fonts`，帧末应用 + 多窗口重绘）与可配置
  `MAX_STACKS`**；上游合入后删除 B 组补丁。应用层用法见
  `crates/aimio-app/src/settings/fonts.rs`（选字体后 `ui.set_fonts(...)`）与
  `crates/aimio-app/src/preview/fonts.rs`（文档/代码字体栈位于 `Custom(8)` / `Custom(9)`）。
- 升级 = 重放本补丁（或等上游合入后删除）+ 更新 `Cargo.lock` + 跑门禁；每次升级先核对此表。

- 快照形态维持 0.4.0 约定：根 `Cargo.toml` 的 `members` 仅 `["crates/*"]`（上游还含 `tools/*`，本快照不含）；
  不复制 `crates/cpui/examples`、`crates/cpui/tests`；上游 `LICENSE`/`NOTICE` 符号链接解引用为实文件。
- 应用层自研替代（Q-161 后已全部从快照恢复上游原样，不再改快照）：`cpui-icons` More 点 → `ui/buttons.rs`；
  常规/图标/工具条/胶囊按钮 → `ui/buttons.rs` + `ui/icons.rs`；`ui/menu.rs`/`style.rs`/`ui/popup.rs` →
  `ui/menu_system.rs` + `ui/menu_row.rs`；`rich.rs`/`ui/rich_text.rs` → `preview/inline_text/`（后续基座化）；
  `platform/windows/file_dialog.rs` → 应用层 `rfd`（ADR-0012）；`ui/sidebar.rs`/`ui/segmented.rs` 等价应用层组件。
- 上游 0.5.0 仅新增 `serde` 可选依赖（`serde` feature，默认不开）；unix 目标依赖仍为 `zed-xim 0.4.0-zed` 与
  `encoding_rs 0.8`（Windows 构建不编译，`Cargo.lock` 记录 unix-only 传递包）；`Cargo.lock` 仅 4 个 cpui crate
  版本号 0.4.3→0.5.0，无新增/删除包。
- 0.5.0 行为提示（对测试/视觉有影响）：无障碍元素矩形裁到滚动视口（`crates/aimio-app/src/richtext/tests.rs::editor_rect`
  已改取 `last_origin` + 排版总高恢复内容几何；程序性滚动 `pending_anchor` 的几何隔一帧更新，见
  `richtext::tests::phase22::scrolled_media_zoom_keeps_scroll` 的第二次 `settle`）；字重取整改为最近 10（Aimio
  `code_weight = 350` 此前按 400 档渲染，现按 350 走）。

## 同步方式

下次同步上游时从新版本 `git archive` 取四 crate + 根文件，按上面快照形态裁剪（`members`、去 `examples`/`tests`、
解引用符号链接），**不要直接把本快照当作上游源码回写**；替换后更新 `Cargo.lock`、`THIRD-PARTY-NOTICES.md`、
standards/02 附录 A 与本文件，再跑全门禁 + `selfcheck --shots` + 实机走查。
（说明：LICENSE/NOTICE 等文本文件的换行差异不属于源码补丁。）

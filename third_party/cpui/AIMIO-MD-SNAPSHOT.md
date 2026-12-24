# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线与补丁：`v0.4.3`（tag 对象 `ae6d2bc025c683f51bcf5d7adc9455a03985db60`，指向 commit `1ae45c625a4f63c00e7c4814a406711393dda7bc`，2026-12-21 发布）
- 快照日期：2026-12-21（Q-170 从 `v0.4.0` 升级）
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify`、`tools` 与 `crates/cpui/tests`。

## 本地补丁（相对上游 0.4.3）

**6 个源码文件改动（Q-203 / ADR-0022）：焦点环宽度可主题配置**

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
- 升级 = 重放本补丁（或等上游合入后删除）+ 更新 `Cargo.lock` + 跑门禁；每次升级先核对此表。

- 快照形态维持 0.4.0 约定：根 `Cargo.toml` 的 `members` 仅 `["crates/*"]`（上游还含 `tools/*`，本快照不含）；
  不复制 `crates/cpui/examples`、`crates/cpui/tests`；上游 `LICENSE`/`NOTICE` 符号链接解引用为实文件。
- 应用层自研替代（Q-161 后已全部从快照恢复上游原样，不再改快照）：`cpui-icons` More 点 → `ui/buttons.rs`；
  常规/图标/工具条/胶囊按钮 → `ui/buttons.rs` + `ui/icons.rs`；`ui/menu.rs`/`style.rs`/`ui/popup.rs` →
  `ui/menu_system.rs` + `ui/menu_row.rs`；`rich.rs`/`ui/rich_text.rs` → `preview/inline_text/`（后续基座化）；
  `platform/windows/file_dialog.rs` → 应用层 `rfd`（ADR-0012）；`ui/sidebar.rs`/`ui/segmented.rs` 等价应用层组件。
- 上游 0.4.3 新增仅 unix 目标的依赖 `zed-xim 0.4.0-zed` 与 `encoding_rs 0.8`（Windows 构建不编译，
  `Cargo.lock` 记录 11 个 unix-only 传递包）；不涉及 Windows 产物。

## 同步方式

下次同步上游时从新版本 `git archive` 取四 crate + 根文件，按上面快照形态裁剪（`members`、去 `examples`/`tests`、
解引用符号链接），**不要直接把本快照当作上游源码回写**；替换后更新 `Cargo.lock`、`THIRD-PARTY-NOTICES.md`、
standards/02 附录 A 与本文件，再跑全门禁 + `selfcheck --shots` + 实机走查。
（说明：LICENSE/NOTICE 等文本文件的换行差异不属于源码补丁。）

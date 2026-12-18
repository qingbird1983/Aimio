# P-042 cpui 0.4.0 仍缺本地补丁；vendor 嵌套 workspace 需 exclude

## 现象

- crates.io `cpui` 0.4.0（2026-12-17 发布）仍不含本仓本地扩展 API；直接改 Cargo.toml 到 `version = "0.4"`
  后 `cargo check --workspace --all-targets` 报 22 个 `E0599`（`focus_ring(false)`、`open_context_menu_at`、
  `DropdownMenu::width`、`icon_lit`、`Button::font_size/text_color`、`Slider::label`、`TextRun::font_scale/bg_radius`）。
- 把上游 0.4.0 + 本地 dev 9 提交 + 未提交 16 文件补丁合并成 `third_party/cpui` 后，首次 `cargo check` 报
  `workspace.package.authors was not defined`；根 `cargo fmt --all` 报找不到 `third_party/cpui/tools/*/Cargo.toml`。

## 原因

- 本地 dev 的 9 个提交（焦点环开关、右键菜单指定点、菜单宽度、IFileDialog 等）和 16 文件样式补丁均未推到上游；
  必须跟随快照保留，不能直接吃 crates.io。
- 上游 0.4.0 已内置光标闪烁（#474）与 #476 保存路径修复；本地旧 caret blink 提交与新实现同名冲突，
  context.rs/element.rs/damage.rs/paint.rs/text_input.rs 会残留重复字段。
- 嵌套 vendor workspace 若不从根 workspace 排除，会被父 workspace 当作成员而继承父的 `workspace.package`；
  上游根清单还引用未复制的 `tools/*`。

## 修复/做法

- 根 `[workspace]` 加 `exclude = ["third_party/cpui"]`；快照根 `Cargo.toml` 的 `members` 只保留 `crates/*`
  （至少四个 crate；`README.md` 要复制，满足 `readme = "../../README.md"`）。
- 合并 0.4.0 时丢弃本地 caret blink 残留（沿用上游 `ctx.blink_caret`/`caret_shown`），保留 `focus_ring(false)`；
  `file_dialog` 保留上游 #476 的 `selected()` + 本地 `IFileDialog`；`button/slider/table` 取上游新字段 + 本地补丁。
- 补丁清单与冲突处理写进 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`；每次同步上游按 20 文件清单重放。

## 预防

- 切 cpui 版本前先做裸 crates.io 编译探测，再评估合并成本；不要臆测上游已收录本地 API。
- 升级后跑 `cargo xtask selfcheck --shots`（含 `cargo fmt --all`）与 `--perf`；`check-secrets` 会拦截把本机
  绝对路径写进 Cargo.toml，测试分支也只用仓库相对路径。

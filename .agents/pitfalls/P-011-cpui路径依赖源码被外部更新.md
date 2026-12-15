# P-011:cpui 路径依赖的源码被外部更新,构建突然失败

- 日期:2026-12-14
- 触发:启动 `aimio-md` 时构建失败
  `no method named open_context_menu_at found for &mut cpui::Ui`(gallery/mod.rs:194)

## 现象

本仓代码刚通过 `cargo check --workspace` / `cargo test --workspace --locked`,
数小时后所有者启动应用,`cargo build` 在编译 `aimio-app` 时失败,报 cpui 缺少
`open_context_menu_at`;cpui 的 `popup.rs` 只剩 `context_menu`。

## 根因

- 根 `Cargo.toml` 用 **path 依赖**指向本机 cpui 工作树（路径见 `local/paths.md`）
  (ADR-0001:cpui 迭代快,暂以路径依赖开发)。
- 该外部仓库被更新(HEAD 从含 `open_context_menu_at` 的版本前进到移除/精简该 API 的
  版本),本仓代码依赖旧 API,于是整套构建失效。
- 本仓的增量缓存/上次构建使问题在提交时未暴露:代码检查用的是更新前的 cpui 产物;
  真正重新构建(启动应用)才按新源码编译。

## 修复

- 所有者把 cpui 恢复到旧版本(含 `open_context_menu_at`),本仓代码无需改动即可启动。
- 恢复后 `cargo check --workspace` 全绿。

## 预防

- **cpui 升级是独立任务**:更新外部仓库前先 `git -C <cpui> log` 核对 HEAD 与 API diff,
  改完本仓调用点、跑完整门禁,再与其他改动分开提交;不要在日常会话里顺手更新。
- 构建报「cpui 方法不存在」时,先核对 path 依赖的 HEAD 是否变化,而不是重新发明调用。
- 若升级后确实缺少所需 API,再评估替代(cpui 新版把程序化开菜单收敛为 `dropdown_menu` /
  右键 `context_menu`,可改三点按钮为 dropdown + 菜单打开期间锁定卡片悬停)。

## 关联

- ADR-0001(cpui 0.x 高频迭代、path 依赖)
- `local/paths.md`(cpui 路径登记)

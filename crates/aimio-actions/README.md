# aimio-actions

用户动作注册表（Phase-25 / Q-205-A）：动作 id / i18n 标签键 / 分组 / 默认键位 / CLI 分类 / 上下文门控的唯一真源。零依赖、零 UI、零 IO，供 `aimio-app`（快捷键页、菜单、提示）与 `aimio-cli`（自描述与后续命令）共用。

- 动作 id 一律小写连字符（如 `save-as`、`block-move-up`）；旧配置的下划线键（`save_as`）经 `canonical_id` 归一，配置读写兼容不丢用户录制。
- `cli` 字段每条必填：`CliSurface::Core(command)` 为 `aimio-core <command>` 目标入口（T0 已有或 T1/T2 规划，Q-205-B / Q-206 落地），`CliSurface::GuiOnly(reason)` 为 T3 登记（只能依赖窗口状态，附理由）。
- 新增动作必须同时在本表、`shortcuts_defs.rs` 的 `Action` 枚举（app）、`action-standards.md` §5 覆盖矩阵登记；守卫测试锁定一致。

测试：`cargo test -p aimio-actions`。

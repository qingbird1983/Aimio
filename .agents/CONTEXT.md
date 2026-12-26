# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-204-A 面板进出动效统一（已验收封存，安装版已重建）** · 分支 `main`
- 下一轮首项：无在途任务；按 roadmap §3.1 backlog 顺序取（Q-204 余项 / Q-205 动作注册表与 CLI 主功能命令化 / Q-206 workspace·translate·settings CLI 与 GUI-bridge / 长函数清理 / 测试债务等）——开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本轮改动与验收记录已提交（见 `git log`）。
- **Q-204-A 已验收封存（2026-12-26，所有者实机验收通过）**：
  - 落点摘要：菜单面板（`ui/menu_system.rs`，开合状态控制移至 `ui/menu_system_controls.rs` 守 600 行；`ui/menu_panel.rs` 的 `MenuPanelWidget{progress, slide, interactive}`）、`richtext/popup_list.rs`（`Snapshot` + `render(..., progress, interactive)`）、`richtext/selection_toolbar.rs`（工具栏本体 `BarSnapshot` 淡出 + 转换下拉 `Snapshot`）、`richtext/slash_menu.rs`（`slash_shown`/`slash_closing`）、`preview/lightbox.rs`（`closing`，遮罩 `.bg(scrim()).opacity(progress)`）、`ui/motion/mod.rs`（`slot` 去 dead_code）。
  - 方案与实现取舍：面板 `opacity = progress` + `motion::slot(progress, 4px)`（菜单/弹层向下、子菜单向右）；灯箱全屏模态只淡入不位移；`reduce_motion` 直显；关闭先播后清、`is_open` 立即 false、淡出中不接输入；关闭态每帧以 0 预热键（cpui `animate_with` 首次见键即落 target）。
  - 测试：`ui/motion/mod.rs::tests::panel_progress_animates_and_is_immediate_without_motion`、`ui/menu_system_tests.rs` 2 条、`richtext/tests_m1c.rs::selection_toolbar_enter_and_exit_use_panel_motion`（`richtext/tests.rs::open_document_with` 支持开动效的 Harness）。
  - 安装版：`cargo build --release -p aimio --locked --offline`（3m51s）→ `ISCC.exe installer\aimio-md.iss`（4.625s）→ `dist\aimio-md-0.1.0-setup.exe` **8,364,075 B**（2026-12-26 22:58:18，0.1.0 未升）；`target\release\aimio-md.exe` 21,972,992 B。
- **已验收封存（历史）**：Q-201-B（安装版 8,361,535 B，21:35:22）、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-26，Q-204-A）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过。
- `cargo test --workspace --locked --offline --no-fail-fast` **1245 通过 0 失败 1 ignored**（107 targets）。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 提醒）；`scripts/check-secrets` 通过（368 文件）。
- 静帧 `shot` 不适用（动效末帧与改前一致）；所有者 2026-12-26 实机目测验收通过。

## 下一步（下一轮）

1. 按 roadmap §3.1 顺序取余项（Q-204 余项：SideSheet / glide / 手写 `animate_with` 迁移 / 组件阶梯 / 守卫；Q-205、Q-206；长函数清理；测试债务；cpui 官方语法对齐等）；开工前先清点债务与未决项。
2. 新任务先建 Q 行/认领 Phase 工作单元，再按官方文档 + Winc/plinth 先例 + 后端归属判定设计。

## 风险 / 待留意

- **淡出期交互细节**：菜单行、工具栏按钮已禁 focusable/hover/tooltip/点击；菜单 `Entry::Custom` 与灯箱内部按钮为既有状态，非本轮改动范围。
- **同会话关闭→重开**：`OpenMenu.entered` 只在新建会话时 false；同一会话内重开走同一动画条目（进度当前值继续）。
- **门禁偶发**：全量并行曾出现 `error: 1 target failed` 与 `layout::translation_refills_translated_text` 5s 超时一例（复跑通过，记入 roadmap §3.1 测试债务）。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。

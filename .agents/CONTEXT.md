# 工作上下文交接卡

- 更新：2027-01-02（会话主题：cpui 快照 v0.4.3 → v0.5.0 升级 Q-253）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.6（已发布）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- cpui：`third_party/cpui/` 固定快照现为 **v0.5.0**（tag `ae35de1a…` / commit `9da2ac3e…`；四 crate：`cpui` / `cpui-icons` / `cpui-render` / `cpui-test`；不含上游新增的 `cpui-desktop` / `cpui-documents` / `cpui-notify`）。本地 2 组补丁按 0.5.0 重放为 **12 文件**（A 焦点环宽度 Q-203/ADR-0022 6 文件；B 运行时换字体 Q-225-B 6 文件；原 `cpui-test/harness.rs` 补丁随 0.5.0 取消，见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`）。`Cargo.lock` 仅 4 个 cpui 包 0.4.3→0.5.0。
- 分支：`main`，本轮 Q-253 改动**留在工作树未提交**（最新提交仍为 `9d21614`，`fast-forward` 可直推）；改动规模：快照整体替换（大量 M/A/D）+ app 测试/源码 8 文件 + 文档/SNAPSHOT 若干。
- CI：`ci.yml` 仅 `workflow_call`（Release 的 `check` job 调用）与 `workflow_dispatch`；日常 push 不触发。
- 发布：[GitHub Release Aimio v0.1.6](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.6)（当前最新；本地 `dist\aimio-0.1.6-setup.exe` 8,886,175 B 与 CI 资产 8,884,430 B 非同构建）。
- 看板：`Q-253` 已从「进行中」移入已完成表（2027-01-02，`selfcheck --shots` 与实机走查待做）；进行中为空。

## 本轮完成了什么（2027-01-02 · Q-253 cpui 0.5.0 升级）

1. **快照替换**：`third_party/cpui` 整体换为上游 v0.5.0 四 crate + 根文件（LICENSE/NOTICE 用实文件，不含 `tools/examples/tests` 与上游新增的三个桌面/文档/通知 crate）。
2. **补丁重放 12 文件**：A 组 6 文件按偏移自动重放；B 组 6 文件（`context.rs` 3 hunk、`lib.rs` 1 hunk 手工合入；`context/settings.rs`、`ui.rs`、`app/runner.rs`、`cpui-render/src/text/font.rs` 自动）；`cpui-test/harness.rs` 补丁取消；`Cargo.lock` 仅 4 个版本号变化（包数 445 不变）。
3. **文档同步**：`AIMIO-MD-SNAPSHOT.md` 重写为 0.5.0（补丁表 12 文件 + 「0.5.0 升级差异」+「0.5.0 行为提示」）、`THIRD-PARTY-NOTICES.md`、`AGENTS.md`/`README.md`/`crates/aimio-app/README.md`/`docs/architecture/overview.md`/`standards/02`/`Cargo.toml` 注释、调研 48（状态 + 更新记录）、CHANGELOG、roadmap 结单。
4. **测试适配**（0.5 行为差异：无障碍矩形裁到滚动视口；程序性滚动隔一帧；无标签 switch 命中 rect 外扩 8、焦点环围 track 画在内部；字重取整从最近 100 改为最近 10）：
   - `crates/aimio-app/src/richtext/tests.rs::editor_rect()` 改用 `rich_editor.last_origin` + `laid.total_height` 还原几何。
   - `crates/aimio-app/src/richtext/tests_phase22.rs::scrolled_media_zoom_keeps_scroll` 程序滚动后多 `settle()` 一帧。
   - `crates/aimio-app/tests/input_focus_style.rs::native_switch_keyboard_focus_uses_blue_hairline` 改为在 switch rect 内扫行定位蓝色焦点环（track 内）。
   - `crates/aimio-app/tests/layout.rs`：`long_outline_reveals_the_active_item` / `long_outline_follows_the_active_item_smoothly` 改按可见条目（a11y `rect.h > 0`）与可见标题编号推进断言；`translation_table_uses_the_reading_column` 等到五列表头全部 `w > 0` 再断言（消并行中间帧，此前偶发「戊 单元格宽度为 0」）。
   - `crates/aimio-app/tests/source_editor.rs::typing_keeps_the_caret_inside_the_viewport` 改读新增测试钩子 `Offscreen::source_scroll_offset()`；`w5_table_lightbox.rs::lightbox_opens_zooms_pans_and_closes` 缩放/平移改读新增 `Offscreen::lightbox_view()`（内部 `Lightbox::view()`）。
5. **门禁（2027-01-02）**：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --exclude aimio -- -D warnings` 通过（`aimio` 二进制包 build.rs 的 `rc.exe`/`reg.exe` 在本机沙盒被拦，与 cpui 无关，**待本地补跑**）；`cargo test --workspace --locked` **1614 passed / 0 failed / 1 ignored**；`scripts/check-size` 通过（1 项既有活文档软上限提醒 170>150）；`scripts/check-secrets` 通过。
6. **自检图与未做**：10 张标准页离屏自检图已重拍至 `tmp/shots/selfcheck`（不入库）并目视正常（empty / document 分栏 / editor 源码 / preview / gallery / gallery+list / home / library-overview / settings / settings-appearance）。**仍待**：实机走查（浅/暗、125%/150% DPI、代码块 350 字重、中文标点换行、IME、右键菜单、图片/渐变，由所有者确认）；`aimio` 二进制包本地补跑 clippy/test。

## 下一步（按优先级）

1. Q-253 收尾验收：所有者实机走查上述清单（字重 350 与文本/字形修复可能致视觉小幅变化）；本地补跑 `aimio` 二进制包 clippy/test（`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test -p aimio --locked`）。
2. 提交本轮改动（快照替换体积大，可按惯例拆：快照+补丁+lock、测试适配、文档各一个提交）并按所有者要求推送。
3. 既有 backlog：WikiLink 文件表后台扫描、转义 `\#tag` 源字节修复、`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8；调研 48 §4.3 候选新 API（`popups_outside`、损伤区域 API 等）按需另立项。

## 未决问题

- 标准页自检图已重拍并目视正常；是否与旧视觉基线存在像素级差异（字重 350 / 文本修复）未逐像素对比（旧图未保留），以实机走查为准。
- 0.5 行为差异的长期影响：新写的几何断言不要用滚动容器内元素的 a11y rect（会被裁到视口），改用 `Response::rect()` / `last_origin` / 视图状态或测试钩子。

## 关键提醒

- cpui 0.5 起无障碍元素矩形裁到滚动视口（视口外 `h=0`/位置钳到视口边）；程序性滚动（`set_scroll_offset`/`pending_anchor`）后画面几何隔一帧才反映（需多 `settle()` 一次）。
- 无标签 `ui.switch` 的命中矩形是 track 外扩 8 的居中目标（焦点环围 track 画在内部）；测试按像素找环需在 switch rect 内扫行。
- 字重取整从最近 100 改为最近 10：代码块 `code_weight=350` 从此真正生效，截图可能变化。
- 本轮提交前 `git status` 会看到快照大量 M/A/D（上游 0.5.0 自身删并了 `ui/combobox/` 等），属正常替换。
- 文档/日志禁止个人绝对路径（check-secrets 硬门禁）；CI 只在发布 tag 前或手动 dispatch 跑。

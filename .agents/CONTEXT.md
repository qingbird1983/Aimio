# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**cpui 0.4.0 升级验证（分支 `test/cpui-0.4-upgrade`，Q-160）**——待所有者决定是否合并 main）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main）**：
  - 版本事实：crates.io `cpui` 四件套 0.4.0 已发布（2026-12-17T15:40:11Z，commit `e8edd7a`）。
  - 直接切 crates.io 0.4.0 编译失败（22 错误）：仍缺本仓 `focus_ring(false)`、`open_context_menu_at`、
    `DropdownMenu::width`、`icon_lit`、`Button::text_color/font_size`、`Slider::label`、`TextRun` 行内样式。
  - 分支做法：以 0.4.0 为基线合并本地 dev 9 个未推送提交 + 16 文件未提交补丁（20 文件，+435/−99），
    固定快照到 `third_party/cpui/`（根 `Cargo.toml` 相对路径 + `exclude = ["third_party/cpui"]`）；
    快照根 `Cargo.toml` members 去掉 `tools/*`；补丁清单见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`。
  - 冲突处理要点：光标闪烁沿用上游实现（删本地旧闪烁残留）；`file_dialog` 保留上游 #476 的 `selected()`
    修复 + 本地 `IFileDialog`；`button`/`slider`/`table`/`rich` 合并上游新字段 + 本地补丁。
  - 文档：新增 [research/21](docs/design/research/21-cpui-0.4-upgrade-evaluation.md)（0.4.0 变化摘要 +
    优化候选 + 验证结果）；更新 roadmap Q-160、backlog（补丁回流上游）、CHANGELOG、ADR-0007 补记、
    standards/02 附录 A、THIRD-PARTY-NOTICES、pitfall [P-042](.agents/pitfalls/P-042-cpui-040-missing-local-patches-and-nested-vendor-workspace.md)。
  - 验证（passed）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
    `cargo test --workspace --locked`、`cargo xtask selfcheck --shots`（含 check-size/check-secrets + 9 张离屏图，
    目测无回退）、`cargo xtask selfcheck --perf`（长文档 document steady p95 1.4ms / preview 1.2ms；宫格 light p95 11.8ms，
    预算 16.7ms）。已知既有 flake `layout::translation_refills_translated_text` 首轮偶发 5s 超时、复跑及 selfcheck 通过。
    cpui 快照内单测：`cpui` 184 passed / 1 failed（`platform::windows::drop` 剪贴板 `OpenClipboard 失败 0x800401D0`，
    单跑仍失败，模块未改动，判本机剪贴板占用/会话限制）；`cpui-icons` 7 passed；`cpui-render` 单测 not run
    （测试引用上游 `assets/fonts`，快照未复制）；库 check passed。
  - 验证（not run）：安装版未构建、未实机 UI 验收（分支待所有者决定合并后再做）、未改版本号 0.1.0、未推送。

## 上一轮完成了什么

- 全仓健康审计 20（research/20）与 Q-159 修复 10 项（所有者实机验收、重建安装版）。
- 本轮：cpui 0.4.0 核查、分支升级验证（vendor 快照 + 全部门禁/离屏图/性能），评估 0.4.0 变化与项目优化点。

## 下一步（新会话从这里开工）

1. 等所有者决定：是否合并 `test/cpui-0.4-upgrade` 到 main；若合并，实机走查中文标点换行/IME/设置页/宫格菜单
   与上下文菜单，再按规则重建安装版（默认不升版本 0.1.0）。
2. 合并前可按需复核 research/21 §5 的优化候选（`description_list`、新 `IconName`、`Slider::min_h`、
   `Switch::min_w/min_h`、`track_pointer`、`profile_frames/frame_history`、`Theme::switch_thumb_off` 等），单独排期，
   不要在升级分支顺手做。
3. 长期：把本地 20 文件补丁按主题回流上游（backlog 已记）；回流后即可按 ADR-0007 切 crates.io 版本线。
4. 既有悬挂项：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/只读模式延后至知识库阶段；
   多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道；远程图/data URL 解码回填、lightbox 非本地高清（审计 20 备忘）。

## 未决问题 / 已知边界

- 既有 flake：`translation_refills_translated_text`、`thumbnail_image_area_still_clicks_open_the_document`（parallel 偶发）。
- 本机 `cpui` 仓库（`local/paths.md`）仍为 `dev` 分支未提交工作树；本分支快照已包含其补丁，勿再把两者混用。
- 既有：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、目录停靠需窗宽 ≥1660、
  滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **P-042**：0.4.0 仍缺本地 API；vendor 嵌套 workspace 必须排除并处理 `tools/*`；光标闪烁用上游实现。
- **P-041**：深度上限处迭代丢弃剩余 mdast 子树；栈溢出不是 panic，`catch_unwind` 拦不住。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`，不要每帧刷新构建时刻/加回定时后台重建；
  `ThumbStore` mtime 校验在后台线程；空卡片分支 `store_cards` 要在提前 return 前调用。
- 编辑器：`App::ui` 帧首清 `source_editor.focused`；写命令走 `editor_target()`；`follow` 在 layout 为 None 时不要清；
  `paint_caret` 只在 `state.focused` 时绘制。
- 远程图片：`RemoteImages` 条目记录 `px`，显示宽度变大从磁盘缓存重解码；替换 Ready 扣旧字节/清 oversized 槽。
- 单实例：空连接/坏消息只忽略继续监听，不能退出线程。
- Q-158/Phase-9：缩略缓存只属当前宫格目录；模型目录懒加载；Tab 需 `ui.take_key(Key::Tab)`，Escape `ui.clear_focus()`；
  文本真源 `App.editor`；读侧栏/宫格前 `filter::ensure_visible(app)`。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash 跑 `scripts/check-size` / `check-secrets`、`cargo xtask selfcheck [--perf] [--shots]`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行；推送/发布/
  改设置/合并 main 须所有者明确要求；安装版在验收后主动构建（默认不升版本）。桌面 `Start-Aimio-Dev.bat`。
- 分支提醒：`test/cpui-0.4-upgrade` 未合并前不要改 main；提交/合并等所有者裁决。

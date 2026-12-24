# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Phase-21 与 Q-212 所有者实机验收通过并重建安装版；新增规范 12 交互优先与渐进加载；下一轮优先 Q-211 长文档打开优化（先实测再出方案）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **所有者 2026-12-24 实机验收通过 Phase-21（反馈“可以了，现在丝滑了，秒进了”）并定调长期规则 [规范 12 交互优先与渐进加载](../docs/design/standards/12-interaction-first.md)**：用户动作第一供应（检测到用户动作，后台写盘/加载/预取/解析/解码暂停让位）；先搭要显示的页面骨架、首屏只取轻摘要、数据后台回填（重活留后台线程，UI 帧不做 import/解码/写盘/整树过滤）；转场期间延迟缩略图绘制并暂停预取；长文档打开先首屏内容 → 立即回填首屏图片/徽标/网络图片/链接 → 下半内容按视口懒加载（不整篇一次加载/排版）。
- **Q-212 宫格改宽缩略图冻结缩放（2026-12-24 所有者实机验收通过；安装版已重建，0.1.0 未升）**：窗口/侧栏拉宽拉窄（`body` 变化）期间 `ThumbStore` 进入冻结模式，缩略图沿用上次稳定 `ThumbScale` + 外层容器 cpui 官方 `.scale(factor)` 只整体缩放跟随卡片（不重排/不重算缩略图数据）；停止约 120ms 后每帧预算 2 张逐批按新尺寸重排；悬停/风格变化保持原即时刷新；同尺寸重排预算耗尽会 `request_repaint` 补帧。
- **Q-211 长文档打开的交互优先与渐进加载（未开始，下轮优先）**：已入 roadmap §3.1；现状打开文档已在后台整篇 parse/import，但打开仍同步读盘 + 多处全文克隆、整篇完成才出首屏；远程图磁盘命中/data URL 解码仍在 UI 线程；待实测首屏耗时并出方案（含 Q-154 远程图后台解码缺口）。
- **所有者 2026-12-24 已验收通过 Q-199 / Q-200 / Q-202 / Q-203 / Q-204 及细节修订；安装版已重建**：`dist\aimio-md-0.1.0-setup.exe`，8,111,954 B，2026-12-24 17:58，版本 0.1.0 未升（`cargo build --release -p aimio --locked` 212s + `ISCC.exe installer\aimio-md.iss` 4.03s）。
- **本轮细节修订（提交 `33410a0` + `6e85647` + 圆角提交）**：
  - 资料库顶栏进入目录后的面包屑字号 12→13，与根视图标题「资料库」一致（`gallery/breadcrumb.rs`）。
  - 设置页下拉**同页同组统一宽** `ui::components::uniform_select_width`（最小 160；按本页全部选项文本测量：原生按 cpui `ui.select` 框架、自研带图标另加图标/对勾空间，取最大需求；通用页界面语言+启动时打开；翻译页免费源/模型商/模型按最长模型名一起加长，不截断/不挤对勾、切分支不跳宽）。
  - 自研公共外壳 `select_trigger` 对齐原生：`surface` 底、Medium 内边距 12/gap 8、悬停 `border_strong`、键盘焦点 1px accent 发丝环、展开态 1px accent 边框（`menu_system::dropdown` 打开补重绘）；三角 `select_chevron`（10×6/1.5 笔画 muted_foreground）与对勾 `select_check`（10×8/1.5 笔画 accent）按原生几何；自研菜单行 `menu_row` 勾选改 accent；选项行 px 8 / radius_sm。
  - 自研菜单/下拉/三点/右键面板（`ui/menu_panel.rs` 共用）圆角由 `radius_lg` 12 改为 `theme.radius` 8，与原生 cpui `menu_panel` 对齐。
  - **暂缓（所有者 2026-12-24 明确「现在先这样」）**：下拉/三点/右键等自研菜单面板多选项高亮的平滑游走（原生 `indicator` 同款），以后与 `motion::glide` 一并统一接入（roadmap backlog Q-204 迁移项）。
  - 新增测试：`ui::components::tests::{uniform_select_width_grows_for_long_labels_and_keeps_the_floor, select_marks_use_muted_chevron_and_accent_check}`、`input_focus_style::self_built_dropdown_focus_and_open_border_match_native_select`、`gallery::roots_tests::gallery_breadcrumb_keeps_the_library_title_font_size`、`layout` 启动时下拉与语言框同宽/高/右缘 + `settings_translation_free_source_dropdown_matches_select_width` + `settings_translation_provider_and_model_selects_share_uniform_width`。
- **Q-199 / Q-200 基础编辑与编辑会话闭环（已验收）**：编辑态保留行尾空白；定界符转换后退出新格式/闭字符跳过/转换后 Backspace 还原字面/空配对退格整对删/Tab 跳出配对；编辑→阅读立即同源刷新；新建文档为内存草稿（直接编辑态聚焦、不写盘/不进最近），首次保存才写盘并登记。
- **Q-202 输入框统一（已验收）**：`ui/input.rs::TextField` + `frame`（聚焦 1px accent 发丝线）；全仓 `ui.text_input` 清零；守卫 `raw_text_inputs_go_through_design_system` + `tests/input_focus_style.rs` 像素断言。
- **Q-203 焦点环/组件阶梯（已验收）**：ADR-0022 + `component-standards.md`；cpui 快照 `focus_ring_width` 默认 3→应用 1、`ring=accent`（6 文件补丁登记 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`）；`manual_focus_rings_are_forbidden` 守卫；原生按钮/自定义导航行 1px accent 环像素断言。
- **Q-204 UI 统一标准体系与动效库补齐（已验收；标准 + 硬编码归一 + 预设/守卫）**：
  - 标准体系唯一入口 `docs/design/ui/component-standards.md` §0 地图：组件/状态/面板五型/颜色/悬停/引用/守卫；新增 `motion-standards.md`（时长档：quick 0.12 / fold·panel ≈0.20 / scroll 0.32 / enter 0.36 / exit 0.34 / switch 0.28；效果→预设表）、`action-standards.md`（一个动作一套注册、CLI T0~T3、快捷键、现状覆盖矩阵）；`typography.md` 字号四档 {11,13,17,20} + 界面字重仅 400；`layout-standards.md` §6 间距/行距/对齐；`icon-system.md` 对齐。
  - 动效库：`ui/motion` 新增 `panel` / `slot` / `glide` / `panel_seconds` / `SCROLL_SECONDS`；`quick_open` 入场接 `panel`；`scroll_motion::JUMP_DURATION` 引用 `SCROLL_SECONDS`。
  - 归一：`tokens::nav_fill` 改为 `row_fills` 同源；设置页 3 处 `font_medium` 移除、标题 `font_size_heading`；侧栏「设置」标题 15→17；文件列表行名 13；选区工具栏阴影统一 16,4。
  - 守卫：`ui_font_weights_are_uniform`（除品牌 logo 外禁 `font_medium/bold/semibold`）、`manual_motion_timings_are_forbidden`（白名单 `ui/motion`、`workspace/outline.rs`、`workspace/sidebar/tree.rs`、`workspace/reading_base/shell.rs`）。
- **未闭环 backlog（已入 roadmap，不得只做标准不落地）**：面板进入退出接 `panel`（`menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑）；**自研下拉/三点/右键菜单面板高亮平滑游走**（所有者决定暂缓，后续接 `indicator` 同款）；高亮/光标接 `glide`；统一浮层宿主（Q-201，G-01）；**Q-205** 动作注册表统一 id + CLI `edit`/`batch`/`export` + 导出/块删除复制等快捷键可录制；**Q-206** `workspace`/`translate`/`settings` 命令与 T3 GUI-bridge 登记 + 自动检查。
- **编辑功能闭环总表 `docs/design/ui/editing-flow-checklist.md`**：Q-201（隐藏面板统一浮层：链接/行内图片/callout 头部/代码语言/查找替换）为 backlog 首项；裸态审计见 `research/34`。
- **其它视觉微调与组件选用问题**：所有者 2026-12-24 明确「以后再单独调」，按 `component-standards.md` §1 阶梯逐项评估。

## 证据 / 门禁

- **本轮（2026-12-24 Phase-21 二次修订：节点自带子目录摘要 + 转场延迟缩略图/后台导入 + 宫格/列表不联动侧栏）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败；日志 `%TEMP%\aimio-r2-full-test.log`）、`cargo xtask selfcheck --shots`（全 PASS；期间已知 flake `list_page_snapshots_stay_list_for_workspace_and_roots` 并行首跑失败，单跑通过）、`bash scripts/check-size`（仅既有 briefs/tmp 提醒）、`bash scripts/check-secrets` 通过。实测（debug 离屏，cc-haha）：根冷读 32.6→3.6ms、src 冷读 118.8→5.2ms、热读约 0.15ms；点击 `release-notes` 含转场约 906→62ms（旧页快照捕获 36ms 固定成本）。新增/更新回归：`dir_view::tests`（摘要计数/首文档不读孙层、40 层深树逐层只生成当前层节点、节点往返/损坏降级、移除工作区清理）、`gallery::index::tests::entries_from_listing_uses_folder_summary_counts_and_first_doc`、`thumb::prefetch::tests::running_transition_pauses_thumbnail_prefetch_until_it_finishes`、`sidebar::gate_tests`（宫格/列表不联动、侧栏操作仍联动、侧栏展开只加载一次）、`dir_cache::tests`、`display_filter` 两条。
- 上一轮（Phase-21 首版 + Q-204/203/202/199/200）：`cargo fmt --all`、`clippy -D warnings`、全仓测试（95 target，0 失败）、`selfcheck --shots`、`check-size`、`check-secrets` 通过（安装版 `dist\aimio-md-0.1.0-setup.exe` 8,111,954 B，2026-12-24 17:58，0.1.0 未升，上一轮细节修订后重建）。
- **Q-212 本轮（2026-12-24）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败；日志 `%TEMP%\aimio-r3-full-test.log`）、`cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过。新增/更新回归：`gallery::thumb::state::tests::resize_mode_holds_thumbs_then_settles_after_delay`、`gallery::thumb::prefetch::tests::resizing_window_freezes_thumbnail_scale_until_settled`；缩略图预取测试外置 `prefetch_tests.rs`。
- **Q-212 验收后安装版**：`cargo build --release -p aimio --locked`（3m26s）+ `ISCC.exe installer\aimio-md.iss`（4.17s）→ `dist\aimio-md-0.1.0-setup.exe` **8,170,228 B**（2026-12-24 21:48:20，版本 0.1.0 未升）；ISCC 路径 `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe`。
- 上一轮安装版（Phase-21 验收后重建）：`cargo build --release -p aimio --locked`（3m36s）+ `ISCC.exe installer\aimio-md.iss`（4.08s）→ `dist\aimio-md-0.1.0-setup.exe` **8,165,249 B**（2026-12-24 20:40:54，版本 0.1.0 未升）。
- 更早安装版：`dist\aimio-md-0.1.0-setup.exe` 8,111,954 B（2026-12-24 17:58，0.1.0 未升）。
- Q-204/203/202/199/200：见 CHANGELOG 与 `%TEMP%\aimio-q204-test.log` 等前轮记录。

## 下一步

1. **Phase-21 与 Q-212 均已所有者实机验收通过**（Phase-21“丝滑了、秒进”；Q-212 拉宽拉窄缩略图冻结缩放），安装版已重建（0.1.0 未升，见 CHANGELOG）；[方案](../docs/design/plans/phase-21-cache-layout-and-workspace-tree.md) 与 [规范 12](../docs/design/standards/12-interaction-first.md) 为后续同类优化的范式样板。
2. **下一轮优先 Q-211 长文档打开的交互优先与渐进加载**（[规范 12](../docs/design/standards/12-interaction-first.md)）：先实测打开长文档/含大量图片/网络图文档的首屏耗时；方案含 ① 打开先出文档首页/骨架，不整篇读盘/克隆/等整篇 parse/import；② 首屏图片/徽标/网络图片/链接立即后台回填（解码/下载/磁盘缓存解码/data URL 全后台，补 roadmap 远程图后台解码条目）；③ 长文档分块/流式解析 + 视口按需懒加载下半内容；④ 后台任务检测用户动作暂停让位；后端优先归 `aimio-markdown`/`aimio-workspace`，出设计稿后实现。
3. 随后 **Q-201 统一浮层宿主**（遮罩/锚定/翻转/外点/Esc/回焦/亮暗/无障碍/几何测试，进出场直接用 `motion::panel`/`slot`），迁链接/行内图片/callout/代码语言/查找替换（富编辑+源码）；同时把 `menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑接入 `panel`（Q-204 迁移）。高亮/光标 `glide` 与自研菜单面板高亮平滑游走随后。再排 Q-205 动作注册表与 CLI 主命令。
4. `settings-models.md` 仍为草案（含历史 960/两栏过期描述），只能取现行 512 单栏对话框决策进入 `component-standards` §5；勿当绑定合同。

## 风险 / 待留意

- Q-204 改了 `nav_fill` 数值（亮暗导航行 hover/selected 与旧值不同）；如所有者认为过重，改 `tokens::row_fills` 一处即可全局生效，但需同步改 `component-standards.md` §7 与守卫期望。
- 平移/高亮/光标预设已提供但未接线（`slot`/`glide` 标 `#[allow(dead_code)]`）；迁移时删除标注。
- 动效守卫白名单里的 4 个文件仍手写 `Motion::new`/`animate_with`（大纲跟随、侧栏树折叠、正文跳转），迁移到 `ui/motion` 出口后收窄白名单。
- 新建草稿未保存前不落盘/不进最近是现行口径；输入框标准只覆盖文本输入，其它控件焦点环已由 Q-203 统一，但新增自绘控件须守 `manual_focus_rings_are_forbidden`。
- 本机 plinth GPL-3.0-or-later 只读思路禁复制；`bash` 用 Git Bash 路径（`C:\Program Files\Git\bin\bash.exe`）。
- 分层目录缓存口径（节点 v2）：每目录节点文件自带本层直接文件 + 每个直接子目录摘要（目录数/支持格式文档数/首文档名）；进入/展开只读该目录自己的节点，缺失时 live 只读本层 + 子目录摘要（不读子目录完整列表/孙层），写盘只写当前目录一个文件；回退命中 `app.dir_cache`/节点文件零读盘；宫格/列表只读写 `dir_cache`，不写侧栏 `scanned`/不推 `scan_epoch`；侧栏展开经 `ensure_sidebar_dir_loaded` 写入浅层占位并保留已展开子目录子树；快速打开首次/手动重扫按需全量扫描，`poll_scan` 落地后清 `dir_cache`/`sidebar_loaded` 与旧节点文件。仅含子目录的目录保守显示（直接空目录隐藏）；子目录首文档按名称序（非标题排序下前纸可能非严格排序第一，`shortcut:` 已标）。
- 转场/缩略图口径：转场播放（`transition.running.is_some()`）期间 `poll_rebuild` 暂停预取、实时页 `ThumbLayer.defer=true` 只画骨架；转场结束才后台解析逐批淡入；后台线程已完成 `import_document`（返回 `RichDoc`），UI 线程 `insert_prefetched_rich` 只建 `LayoutCache`；旧页快照捕获仍画当前缩略图。转场旧画面捕获在 debug 离屏约 36ms（含两帧离屏渲染+像素转换），release 待实机确认。
- Q-212 冻结缩放口径：`ThumbStore::begin_frame(now, body)` 检测网格体宽变化进入 resizing；`render` 冻结态用 `FrozenThumb{area_w,area_h,scale}` 旧基准 + 容器 `.scale(area.w/area_w)`（按宽度比；缩略区固定内边距使高宽比随卡宽略变，高度方向有几像素级偏差，停止重排后恢复精确）；停止 120ms 后 `reflow_budget=2`/帧逐批重排；`prefetch::poll` 切目录 `clear_all` 清冻结与计时。悬停前纸姿态变化（folder_thumb_area 随 flap/papers）仍按原即时刷新。拖动帧成本主要在整窗重绘而非缩略图重排（debug 离屏约 24~30ms/帧，内容仅占数 ms；release 待实机确认）。
- check-size 的 briefs（82>30）/tmp 为既有限制提醒（briefs 由所有者自管）；全仓测试并行偶发 flake 见 roadmap 风险簿。

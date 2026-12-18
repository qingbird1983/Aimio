# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-162 顶栏/视图模式冻结口径 + 源码·分栏顶栏发丝分隔线，待所有者验收**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-161 已验收。
- **`main`（本地，未推送；无 remote）**：Q-160/Q-161 已合入，`third_party/cpui` workspace 0.4.0 与 crates.io 逐文件一致
  （0 本地补丁）。版本保持 **0.1.0**。
- **本轮 Q-162 改动已提交（`main` 最新提交，待所有者验收）**：逻辑冻结口径 + 源码/分栏顶栏底部分隔线。
- 上一轮滚动跳页 / 到底回弹与「更多」页宽四档修复已验收（`73734a8`，安装版 `dist/aimio-md-0.1.0-setup.exe` 6,887,093 字节）。
- 路线图（`docs/design/roadmap/00-roadmap.md`）§1.1 已登记 Q-162 进行中行（待验收）；Backlog 未变。

## 本轮 Q-162 改了什么（根因 / 口径）

- **逻辑冲突核对结论**：
  - 页宽四档只作用于预览页正文列（`reading_geometry::geometry(capped=true)` 读 `body_width`；分栏 `capped=false`、
    源码编辑器均不读）→ 分栏/源码下「更多」菜单页宽标题与四段分段淡显冻结（仍显示当前档、不可点）。
  - 翻译视图只在非源码布局渲染（分栏右栏 / 预览页）→ 源码布局下顶栏翻译按钮淡显冻结；翻译运行中保留
    「取消翻译」（否则切源码后无法中断）；源码下失败重试按钮也禁用；`Ctrl+T` 原有 Source guard，新增
    `set_translation_view` Source guard（译文/对照快捷键与菜单项同口径）。
  - 核对发现另一处同类冲突：`Ctrl+F` / `Ctrl+H` 在预览/宫格/主页/设置下会切换不可见的隐藏查找条 → 在
    `shell/shortcuts.rs` 用 `editor_visible` 门控（仅 LibraryContent 文档页已加载且非预览布局）。
- **实现位置**：
  - `ui/buttons.rs`：`toolbar_button(ui, icon, tooltip, enabled)` 支持禁用态（不画 hover/按压、图标用
    `theme.muted_foreground.alpha(theme.disabled_opacity)`、不 focusable/Tab、`ButtonResponse.clicked()` 恒 false）；
    `icon_button` / `sidebar_toggle_button` 口径不变。
  - `shell/more_menu.rs`：`width_frozen = layout != Preview`，标题 icon/文字 alpha 淡化，四段 `.disabled(width_frozen)`。
  - `translate/translate_group.rs`：`toggle_button` 禁用条件 `layout == Source && !running`；`retry_button` Source 禁用。
  - `translate/translate_window.rs`：`set_translation_view` Source 直接 return。
  - `shell/title_bar.rs`：`main_column` 在 `bar` 下、文档页（`document_path.is_some()`）且 `layout != Preview` 时插入
    1px `ui.theme().border` 横线（占 1px 布局高度）。
- **测试**：
  - `shell/more_menu`：预览四档写配置；分栏/源码点击不改配置（原测试改 boot `"preview"`，因 `"document"` 走 Split）。
  - `translate/translate_group`：源码按钮/Ctrl+T/Ctrl+Shift+1 冻结；预览按钮可进入译文。
  - `ui/buttons`：禁用工具条按钮鼠标点击不激活。
  - `tests/title_bar_actions`：源码(`editor`)/分栏(`document`) y=48 像素 = theme border；预览 != border。
  - `tests/source_editor`：预览下 Ctrl+F/Ctrl+H 不留隐藏查找条，切源码后 Ctrl+F 正常。

## 自测 / 门禁证据（分级）

- `cargo fmt --all -- --check`：passed
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：passed
- `cargo test --workspace --locked`：passed（含新增单测/Harness/集成）
- `cargo xtask selfcheck --shots`：passed（9 张标准截图重出；check-size、check-secrets 通过）
- 视觉自查：shot 生成并目测 `tmp/shots/editor-more-frozen.png`、`split-more-frozen.png`、`preview-more-enabled.png`
  （冻结/可用对比正常；报告已提交，临时产物已清）。
- **未自测项**：所有者实机目测验收（standards/10；冻结淡显程度、分隔线观感）→ 待所有者。
- 既有 flake 记录不变：`translation_refills_translated_text`（5s 偶发）、
  `thumbnail_image_area_still_clicks_open_the_document`；快照剪贴板单测 184/185。

## 下一步（新会话从这里开工）

1. **等待所有者验收 Q-162**：验证点在真实窗口（亮/暗）：
   - 源码页：「更多」页宽四档淡显冻结；顶栏翻译按钮淡显冻结；顶栏下有 1px 发丝线；切换到分栏恢复翻译按钮可点。
   - 分栏页：「更多」页宽四档淡显冻结；翻译按钮正常；顶栏下有发丝线。
   - 预览页：页宽四档正常切换；无顶栏发丝线；翻译按钮正常。
   - 验收通过后：将 roadmap Q-162 从「进行中」移到已完成/已验收行（一句话结论），并按规则重建安装版：
     `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`
     （默认不升版本 0.1.0）。
2. 未验收前不推、不发起 PR；推送/tag/发布须所有者明确要求（当前无 remote）。
3. 后续任务按路线图 §3 Backlog 指定/立项；Phase-8 收尾、W3 剩余、W4/W5 不自动开工。

## 已知边界 / 注意事项

- 本轮新增 `toolbar_button` 第 4 参数 `enabled`；新工具条按钮须显式传 `true`/启用条件。禁用态目前是自绘视觉 + 不响应，
  canvas 无障碍 `disabled` 标记受 cpui `ui.canvas` 无 `.disabled()` 限制，后续若需读屏禁用语义需改 Widget 包装。
- 分隔线占主区列布局高度 1px（y=48 起 1px），有文档路径且 `layout != Preview` 才出现；空态（无文档路径）不加。
- 源码布局 `translation_on` 状态可保留（切回预览/分栏继续译文），非运行中仅冻结入口、不强行关闭。
- `ReadingStyle.content_width` 运行时宽度、cpui 首 pass 宽度回退、P4/P5 边界同上一轮（详见架构/方案与测试）。
- 门禁命令：`cargo fmt --all --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。
- 提交在门禁全连后主动执行；安装版在所有者验收后主动构建（不升版本）；文档/UI 变更按 `standards/06`/`10`。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

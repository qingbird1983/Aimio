# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-162 顶栏/视图模式冻结口径 + 源码·分栏发丝线验收通过 + 安装版重建**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-162 已验收。
- **`main`（本地，未推送；无 remote）**：最新实现提交 `e637609`（Q-162）；`third_party/cpui` workspace 0.4.0 与
  crates.io 逐文件一致（0 本地补丁）。版本保持 **0.1.0**。
- **Q-162 已由所有者实机验收通过（2026-12-18）**；验收后已按规则重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（6,888,835 字节，0.1.0 未升；`cargo build --release -p aimio --locked` → ISCC）。
- 路线图：Q-162 已从进行中移到 §1.1「已完成 / 已验收」并写一句话结论；Backlog 未变。
- 上一轮滚动跳页/到底回弹与「更多」页宽四档修复仍有效（`73734a8`，安装版已由本次构建覆盖为同版本号新包）。

## Q-162 交付内容（已验收）

- **逻辑冲突口径**：
  - 正文页宽四档只在预览布局生效（分栏/源码不读 `body_width`）→ 「更多」菜单在分栏/源码下标题 + 四段
    分段淡显冻结（仍显示当前档、不可点）；预览下正常保存配置。
  - 译文视图仅在预览/分栏右栏渲染 → 源码下顶栏翻译按钮淡显冻结（翻译运行中保留「取消翻译」入口）；失败重试按钮
    同冻结；`set_translation_view` 加 Source guard（译文/对照快捷键与菜单项同口径）。
  - 额外核对修正：`Ctrl+F`/`Ctrl+H` 在预览、宫格、主页、设置下会打开不可见查找条 → `shell/shortcuts.rs`
    `editor_visible` 门控（仅 LibraryContent 文档页已加载且非预览布局）。
- **视觉**：源码/分栏页（有文档路径且 `layout != Preview`）顶栏下插入 1px `ui.theme().border` 发丝分隔线；预览页不加。
- **实现要点**：
  - `ui/buttons.rs`：`toolbar_button(ui, icon, tooltip, enabled)` 禁用态（无 hover/按压、图标
    `muted_foreground.alpha(disabled_opacity)`、不 focusable、`clicked()` 恒 false，但仍保留 Role/名称）。
  - `translate/translate_group.rs`：`toggle_button` 冻结条件 `Source && !running`；`retry_button` Source 禁用。
  - `ui/segmented.rs`：分段 `.disabled()` 现被实际调用（去掉 dead_code allow）。
- **测试（永久保留）**：
  - `shell/more_menu`：预览四档写配置；分栏/源码点击不改配置。
  - `translate/translate_group`：源码按钮/Ctrl+T/Ctrl+Shift+1 冻结；预览按钮可进入译文。
  - `ui/buttons`：禁用工具条按钮不激活。
  - `tests/title_bar_actions`：源码/分栏 y=48 像素 = theme border；预览 != border。
  - `tests/source_editor`：预览下 Ctrl+F/Ctrl+H 不留隐藏查找条，切源码后 Ctrl+F 正常。

## 验收 / 门禁证据（分级）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、`cargo xtask selfcheck --shots`、check-size、check-secrets：passed。
- 视觉：9 张标准自检图重出 + 源码/分栏/预览「更多」菜单 3 张对比图自查通过；**所有者实机验收通过**（2026-12-18）。
- 安装版构建：`cargo build --release -p aimio --locked` passed（3m19s）；ISCC 成功，6,888,835 字节。
- 既有 flake 记录不变：`translation_refills_translated_text`（5s 偶发）、
  `thumbnail_image_area_still_clicks_open_the_document`；快照剪贴板单测 184/185。

## 下一步（新会话从这里开工）

1. 当前无待验收修复/待提交改动；后续任务由所有者从路线图 §3 Backlog 指定/立项（Phase-8 收尾、W3 剩余、
   W4/W5 不自动开工）。
2. 推送/tag/建分支/改仓库设置须所有者明确要求（当前 `main` 仅本地，无 remote）。
3. 下次构建安装版：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
   `dist\aimio-md-0.1.0-setup.exe`（默认不升版本）。
4. 仓库 `target/` 因本次 release + debug 构建重新占用较大空间，可择机清理（`dist/`、`local/`、`briefs/` 勿动；
   清理后下次构建需重新编译）。

## 已知边界 / 注意事项

- `toolbar_button` 第 4 参数 `enabled`：新工具条按钮须显式传 `true`/启用条件。自绘禁用态只保证视觉 + 不响应，
  canvas 无障碍 `disabled` 标记受 cpui `ui.canvas` 无 `.disabled()` 限制，后续若需读屏禁用语义需改 Widget 包装。
- 源码/分栏顶栏分隔线占主区列布局高度 1px（y=48 起 1px）；仅 `document_path.is_some()` 且 `layout != Preview` 显示。
- 源码布局 `translation_on` 状态保留（切回预览/分栏继续译文）；非运行中冻结入口、不强行关闭。
- `ReadingStyle.content_width` 为运行时宽度，新增渲染入口/缩进容器必须显式传入并按缩进扣减；cpui 新声明容器
  首 pass 可用宽回退问题与回归在 `workspace/panes_tests.rs`。
- P4 行内富文本不可选段落 canvas 必须 passive；P5 编辑器共享命令 `EditorCommand::available` 门控；`model.rs` 行数
  贴近 600 上限。真实系统对话框无法用离屏 Harness 验证；cpui 快照 0 补丁，后续升级 = 替换快照 + 跑门禁。
- 门禁命令：`cargo fmt --all --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。
- 每轮收尾：重写 CONTEXT、沉淀 pitfalls/经验、跑 check-size/check-secrets；提交在门禁全连后主动执行；
  安装版在所有者验收后主动构建（默认不升版本）。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

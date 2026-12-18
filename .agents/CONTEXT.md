# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-160 cpui 0.4.0 升级验证（分支） + Q-161 cpui 官方优先对齐调研/设计**——设计待所有者确认）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main）**：
  - **Q-160 升级验证（已提交 `9197271`）**：crates.io 四件套 0.4.0（2026-12-17T15:40:11Z），直接切编译失败（22 错误，
    缺本地 API）；以 0.4.0 为基线合并本地 9 提交 + 16 文件补丁（20 文件 +435/−99），固定快照 `third_party/cpui/`；
    根 `Cargo.toml` 相对路径 + `exclude = ["third_party/cpui"]`。快照来源/补丁见
    `third_party/cpui/AIMIO-MD-SNAPSHOT.md`。
  - Q-160 验证：fmt/clippy/test --locked/selfcheck --shots/--perf 全过；9 张离屏图目测无回退；已知 flake
    `translation_refills_translated_text` 首轮偶发；cpui 快照单测 184/185（剪贴板环境）、cpui-icons 7/7；
    cpui-render 单测 not run（未复制上游 assets）。未建安装版、未实机验收。
  - **Q-161 官方优先对齐调研/设计（本轮新增，待所有者确认方案与排期）**：
    - 更正 512 误判：`settings-models.md` §5 原来说“cpui Dialog 限制 512 所以只能单栏”是只查了 `Ui::dialog`；
      官方 0.4.0 另有可设尺寸的 `Sheet` / `Drawer` / `FloatingPanel` / overlay / 自定义组件（`canvas`/`Widget`）。
      Winc 设置是独立窗口默认 800×560（最小 660×480）、自绘卡片/子页；plinth 是窗口内居中卡片 720×520
      （边距 32，可改独立窗口最小 620×410）、自绘卡片/子页；都不是固定 512 对话框。
    - 文件对话框：Winc/plinth 都是应用层直调 `rfd`（Windows `IFileOpenDialog/IFileSaveDialog` COM，含选文件夹，
      Winc 处理 STA/COM+主窗禁用恢复，plinth 后台线程+set_parent）；cpui 内置 Windows 仍 `GetOpenFileNameW` +
      `SHBrowseForFolder`。方案改应用层 `rfd` + 测试 mock 缝，删 cpui `IFileDialog` 补丁（需先补 ADR 引依赖）。
    - 补丁归因 A/B/C（官方已有用错 / 官方机制可做改应用 / 官方真缺）：A：`Slider::label`→`.aria_label`、text.rs 注释；
      B：模型 512 面板、文件对话框、`focus_ring(false)`→unframed+focus_within、`DropdownMenu::width`→Popover.w、
      `open_context_menu_at`→context_menu/保持 trigger 挂载、Button 覆写→应用自定义组件、未使用内置控件样式删；
      C：RichText 逐 run 样式、图标笔画/More 几何、内置复杂控件内部样式。
    - 设计（`plans/q-161-cpui-official-alignment.md`）：W1 模型配置/添加服务改官方 `Sheet` 960 右侧大面板两栏
      （备选：设置子页 C / 上游居中宽 Dialog F；不推荐非模态 FloatingPanel 或自绘 modal）；W2 文件对话框 `rfd`；
      W3 官方用法替换+删未用样式；W4 胶囊/图标按钮应用自定义组件；W5 最小 C 类留快照 + 上游 PR 清单。
    - 文档：[research/22](docs/design/research/22-cpui-official-alignment.md)、
      [plans/q-161](docs/design/plans/q-161-cpui-official-alignment.md)、roadmap Q-161、CHANGELOG、
      `settings-models.md` §5 更正注、pitfall [P-043](.agents/pitfalls/P-043-check-all-official-paths-before-calling-a-limit.md)。
  - 本轮验证（passed，docs-only）：check-size（briefs/tmp 本地提醒）、check-secrets；未改 Rust 代码、未跑 cargo。

## 上一轮完成了什么

- 全仓健康审计 20 / Q-159 修复 10 项（已验收）；Q-160 cpui 0.4.0 vendor 快照分支升级验证（门禁/离屏图/性能全过）。
- 本轮完成 Q-161 调研（官方能力/Winc-plinth 大面板与文件对话框事实/补丁归因）与 W1~W5 设计稿，未动应用代码。

## 下一步（新会话从这里开工）

1. **等所有者确认 Q-161 方案**：模型面板用 `Sheet` 960（推荐）还是设置子页/上游宽 Dialog；是否批准引 `rfd`
   （Windows 依赖，先立 ADR）；确认是否从 W1 开始实施（可先 W1+W2 验收再继续）。
2. W1：`settings_editor.rs` / `settings_provider.rs` 的 `ui.dialog("provider-edit"/"provider-add")` 改
   `ui.sheet(...).side(Right).size(960.).title(...)`；固定品牌头/滚动 body/固定页脚；两栏 >=760 宽，窄屏单栏；
   更新 settings-models.md §5 与测试/离屏图；所有者视觉走查。
3. W2：`aimio-app` 加 Windows `rfd`（ADR + standards/02 附录 A + THIRD-PARTY-NOTICES），应用层文件对话框模块
   （`ui.window_handle()` 取 HWND；专用 STA 线程 + parent/window disable-restore；mpsc + `ui.waker()`；
   offscreen mock 钩子替换 cpui `output.file_dialog` 测试缝）；替换 5 处调用；删 `IFileDialog` 补丁。
4. W3~W5 按方案推进；当前 vendor 快照仍是待验收状态，合 main 前所有者决定。
5. 既有悬挂项：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/只读模式延后至知识库阶段；
   多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道；远程图/data URL 解码回填、lightbox 非本地高清（审计 20 备忘）。

## 未决问题 / 已知边界

- Q-161 方案未获所有者确认前不要改应用代码；Winc GPL 只读思路不抄代码；plinth Apache 可参考。
- Sheet 形态与现居中弹窗不同，需截图/实机验收；自绘控件必须补齐焦点/键盘/读屏/IME。
- 既有 flake：`translation_refills_translated_text`、`thumbnail_image_area_still_clicks_open_the_document`。
- 本机 cpui 仓库（`local/paths.md`）仍是 dev 未提交工作树；本分支快照已包含其补丁，勿混用。
- 其他：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、目录停靠需窗宽 ≥1660、
  滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **P-043**：判“官方不支持”前查完官方全部入口 + 同类项目；512 是 Dialog 固定宽不是 cpui 上限。
- **P-042**：0.4.0 仍缺本地 API；vendor 嵌套 workspace 需 `exclude` 并处理 `tools/*`；光标闪烁用上游实现。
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

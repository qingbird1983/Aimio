# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-160 cpui 0.4 升级验证（分支） + Q-161 官方优先对齐调研/设计**；所有者裁决模型面板暂不重构）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main）**：
  - **Q-160 升级验证（已提交 `9197271`）**：crates.io 四件套 0.4.0 发布；直接切编译失败（22 错误，缺本地 API）；
    以 0.4.0 为基线合并本地 9 提交 + 16 文件补丁（20 文件 +435/−99），固定快照 `third_party/cpui/`；
    根 `Cargo.toml` 相对路径 + `exclude = ["third_party/cpui"]`；来源/补丁见
    `third_party/cpui/AIMIO-MD-SNAPSHOT.md`。
  - Q-160 验证：fmt/clippy/test --locked/selfcheck --shots/--perf 全过；9 张离屏图目测无回退；既有 flake
    `translation_refills_translated_text` 首轮偶发；快照单测 cpui 184/185（剪贴板环境）、cpui-icons 7/7；
    cpui-render 单测 not run（未复制上游 assets）。未建安装版、未实机验收、未推送。
  - **Q-161 官方优先对齐（调研/设计已提交 `c9f56c8` + 本轮裁决更新，未改应用代码）**：
    - 方法原则：先查官方全部入口与 Winc/plinth 做法；四步顺序 = 官方现成组件 → 官方另一种机制 → 应用层按
      widgets 指南组合/自绘 → 最后才最小快照补丁 + 上游候选。
    - 512 复盘：当时只查 `Ui::dialog`（固定 512）就下结论；cpui 0.4.0 另有可设尺寸的 `Sheet` / `Drawer` /
      `FloatingPanel` / overlay / 自定义组件。Winc 设置是独立窗口 800×560（最小 660×480）自绘卡片+子页；
      plinth 是窗口内居中卡片 720×520（边距 32，可改独立窗口最小 620×410）自绘卡片+子页；不是固定 512 对话框。
    - 文件对话框：Winc/plinth 应用层直调 `rfd`（Windows 现代 COM 文件/文件夹对话框，Winc 处理 STA/COM+主窗
      禁用恢复，plinth 后台线程+set_parent）；cpui 内置仍 `GetOpenFileNameW` + `SHBrowseForFolder`。候选 W2：
      应用层 `rfd` + offscreen mock 测试缝，删 cpui `IFileDialog` 补丁（引入依赖需先立 ADR）。
    - 补丁归因 A（官方已有/用错：Slider `.label`→`.aria_label`、text.rs 注释）/ B（官方机制可做改应用：512 面板、
      文件对话框、focus_ring→unframed+focus_within、Dropdown 宽→Popover.w、context menu、Button 覆写→自定义组件、
      未用内置样式）/ C（官方真缺：RichText 逐 run 样式、图标笔画/More 几何、复杂内置控件内部样式）。
    - **所有者裁决（2026-12-18）**：模型配置/添加模型商面板已精修、当前满足需要，**暂不重构替换**；这两个案例
      只作“很多不是框架限制、是没仔细研究方法”的示例；大面板方案（Sheet 960 / 设置子页 / 上游宽 Dialog）
      留档顺延（roadmap backlog 已记），后期需要再单独立项。
    - 文档：[research/22](docs/design/research/22-cpui-official-alignment.md)（含裁决）、
      [plans/q-161](docs/design/plans/q-161-cpui-official-alignment.md)（W1 顺延；W2~W5 待指定）、roadmap Q-161 +
      backlog 顺延项、CHANGELOG、`settings-models.md` §5 更正注、pitfall [P-043](.agents/pitfalls/P-043-check-all-official-paths-before-calling-a-limit.md)。
  - 最新文档提交：docs: research cpui official alignment and design Q-161（`c9f56c8`），随后有本轮裁决文档更新提交。

## 上一轮完成了什么

- 全仓健康审计 20 / Q-159 修复 10 项（已验收）；Q-160 cpui 0.4.0 vendor 快照分支升级验证（门禁/离屏图/性能全过）。
- Q-161 调研与设计（官方能力、Winc/plinth 大面板/文件对话框事实、补丁 A/B/C 归因、W1~W5 方案）；所有者确认模型
  面板暂不重构，只保留方法与备选留档。

## 下一步（新会话从这里开工）

1. 等所有者指定 Q-161 后续：是否启动 W2（`rfd` 文件对话框，先补 ADR）、是否做 W3~W5 补丁收敛，或暂只保留
   “先查官方”原则、按具体问题逐项再议。**模型面板不再作为待办**（已精修）。
2. 若启动 W2：`aimio-app` 加 Windows `rfd`（ADR + standards/02 附录 A + THIRD-PARTY-NOTICES），应用层文件对话框模块
   （`ui.window_handle()` 取 HWND；专用 STA 线程 + parent/window disable-restore；mpsc + `ui.waker()`；offscreen
   mock 钩子替换 cpui `output.file_dialog` 测试缝）；替换 5 处调用（open-file/save-as/export-to/add-folder）；
   删 cpui `IFileDialog` 补丁；更新两条依赖 `output.file_dialog` 的测试。
3. Q-160 快照分支仍待所有者决定是否合并 main / 实机验收；合并后再重建安装版（默认不升 0.1.0）。
4. 既有悬挂项：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/只读模式延后至知识库阶段；
   多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道；远程图/data URL 解码回填、lightbox 非本地高清（审计 20 备忘）。

## 未决问题 / 已知边界

- Q-161 的 W2~W5 未获所有者指定前不要动应用代码；Winc GPL 只读思路不抄代码；plinth Apache 可参考。
- 模型配置/添加模型商已精修暂不重构（顺延，备选方案在 q-161 §3）；不要因旧 512 记录再提议立即改。
- 既有 flake：`translation_refills_translated_text`、`thumbnail_image_area_still_clicks_open_the_document`。
- 本机 cpui 仓库（`local/paths.md`）仍是 dev 未提交工作树；本分支快照已包含其补丁，勿混用。
- 其他：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、目录停靠需窗宽 ≥1660、
  滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **官方文档与同类先例先行（2026-12-18 所有者立规）**：每轮设计/实现前先精读相关官方文档并研究透彻（cpui：
  https://cpui.io/zh-cn/guides/guide/ 及 布局/主题/自定义组件/无障碍/输入法 等；对照快照源码），并**主动查
  Winc / plinth 的同类实现**（`local/paths.md`；技术思路的先例与样板，不等所有者提醒；Winc GPL 只读思路禁抄代码，
  plinth Apache-2.0 可参考保留声明）；不把单个 API 默认值当框架限制（P-043）。已写入根 `AGENTS.md` 与
  `crates/aimio-app/AGENTS.md`。
- **P-043**：判“官方不支持”前查完官方全部入口 + 同类项目；512 是 Dialog 固定宽不是 cpui 上限；模型面板已精修暂不重构（备选留档）。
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

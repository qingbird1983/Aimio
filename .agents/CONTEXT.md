# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Phase-9 源码编辑器已所有者实机验收**——验收后已按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`，0.1.0 未升）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已验收；Q-155~Q-157 已验收。
- **Phase-9 源码编辑器（2026-12-18 已所有者实机验收通过）**：
  - 文档源码页已从 cpui `textarea` 换成 `crates/aimio-app/src/editor/` 内自研轻量 Markdown 源码编辑器：
    `model.rs`（+`model_tests.rs` 行索引/选区/撤销/缩进）、`layout.rs`（软折行视觉行/命中/光标几何/页边常量）、
    `highlight.rs`（复用 `preview::highlight::highlight_line` 逐行词法，按行哈希头尾对齐增量，`HIGHLIGHT_LIMIT`
    512KiB 降级）、`view/{mod,paint,input}.rs`（外层 `ui.scroll` + 自绘 `canvas`：行号/当前行/匹配/选区/着色/
    光标/IME；输入/Tab/撤销/鼠标/右键）、`editor_commands.rs`（选区命令/翻译）、`find_replace.rs`（匹配高亮改视图画、
    全部替换一步撤销）；`panes.rs::render_editor_pane` 只调 `editor::view::render_editor_pane`。
  - 能力：行号（逻辑行，续行留空）、Markdown+围栏嵌套着色（主题 token 色）、滚动条贴 pane 边、当前行淡底/
    行号加深、默认软折行、Tab/Shift+Tab 4 空格缩进（多行选区）、自研撤销/重做（上限 100 步、切文档清空）、
    双击选词/拖拽选区、查找替换、选区命令/翻译、右键四项、只读冻结、保存/dirty、分栏同步、IME。
  - 数据：文本真源仍 `App.editor: String`；`App.source_editor` 存光标/撤销/缓存；`editor_response` = 滚动容器
    response（`scroll_sync` 不变）。离屏纯源码页 `editor` 已进 `common::PAGES` 与 selfcheck 截图。
  - 验证：`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` / `cargo test --workspace --locked`
    / `check-size` / `check-secrets` / `cargo xtask selfcheck --shots`（含 editor 页）/ `--perf` 全通过。新测：
    `tests/editor_proto.rs`（6 原型 API 验证）、`tests/source_editor.rs`（6 行为）、模型 13/排版 7/着色 6/视图 1。
  - 性能（release 实测）：205KB 输入 p95 3.08ms/滚动 0.54ms；259KB 4.02/0.75ms；1.27MB（着色降级）输入
    p95 9.54ms/滚动 0.60ms；`xtask perf` 长文档 p95 1.4ms、宫格 11.3ms。
  - 文档：合同 `plans/phase-9-source-editor.md`、设计稿 `specs/phase-9/00-source-editor.md`（§10 W0 结论、§11
    实施记录）、报告 `specs/phase-9/report.md`、ADR-0011、pitfalls P-038/P-039、architecture/02 同步。
  - 过程：已提交规划定稿 `0aede33`、实现 `abc3fc5`；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`
    （6,685,585 字节；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。
- Q-157/Q-156/Q-155 已验收（顶栏只留侧栏开关；设置页显示分区/格式筛选；安装版/外部打开）；安装版现状
  `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）。

## 下一步（新会话从这里开工）

1. **无待验收任务**；等所有者指派下一轮方向。**新规则**：功能/优化/修复经所有者验收合格后主动构建安装版
   （`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`）；
   无特别要求默认不升版本号，升版须所有者通知。本轮已按此重建（0.1.0 未升）。
2. 悬挂项：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/只读模式延后至知识库
   阶段；多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道。
3. 顺延 backlog：编辑器增强（列表/引用续行、自动配对、查找增强、软折行开关）；超 1MB 输入增量排版；
   `gallery::thumb::state` 并行 flaky（既有）。

## 未决问题 / 已知边界

- Phase-9 已知边界（已验收）：真实系统剪贴板复制/粘贴、翻译中只读冻结（代码走读）、切换文档清历史的 UI
  端到端无专门自动化；视觉按当前定稿值（当前行底 `text.alpha(0.045)`、匹配淡底 `HIGHLIGHT_CURRENT.alpha(0.22)`、
  行号 `code_line_number`）通过验收。
- `layout::ensure_layout` 仍全量重排（1.27MB 输入 p95 9.5ms 达标）；常见文档超 1MB 再做增量（backlog 顺延）。
- 既有：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、目录停靠
  需窗宽 ≥1660、滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Phase-9（改源码编辑器必读）**：
  - W0 实测要点见 P-039 与设计稿 §10：`Tab` 处理后必须 `ui.take_key(Key::Tab)`（只读不 take）；`Escape`
    `ui.clear_focus()`；滚动容器 response `rect()` 为 0 → 视口高用 `ui.scroll_metrics(&resp).viewport`、宽用
    `ui.available_width()`；canvas 高度 `max(内容高, 视口高)`；canvas 必须 `.aria_value(&editor)`（读屏/测试取值）。
  - 文本真源 `App.editor`：改它一律走 `app.editor_replace(range, with, Join)`（自动刷新 dirty）或
    `app.editor_external_change()`（任务勾选/恢复原文：invalidate 清历史）；`document.rs` 载入/清空调
    `source_editor.reset(text)`（清历史、置 `scroll_top`）。
  - 选区命令读 `source_editor.focused` + `cursor.selection()`（右键/点击已 `ui.focus(&canvas)`）；find 匹配
    `sync_matches` 在 view 开头调用（bar 不再调）；`highlight_current` 已删，`HIGHLIGHT_CURRENT` 在 view 绘制。
  - 布局/渲染坐标：内容坐标原点 = canvas 左上；`layout.visible(offset, view_h)` 只绘可见视觉行；`Widths`/`width_of`
    口径一致（ASCII=cell、Tab=4 cell、非 ASCII 按字体量测）；行高 `round(max(font*1.5, ceil(ascent+descent)))`。
  - 体量现状：`app.rs` 599/600、`architecture/02-app-modules.md` 300/300（加行先压）、`model.rs` ~598；`view/`
    已拆 mod/paint/input，别并回去。
- **Q-156**：读侧栏/宫格前先 `workspace::filter::ensure_visible(app)`；失效事件：`scan_epoch`（扫描/勾选/移除）、
  `keep_new_dir`、当前目录；`formats` 空 → 空树由 UI 层提示；`ContentFormat` 数组层 `lenient_formats` 过滤、空数组保持。
- **Q-157**：顶栏左上固定动作只允许侧栏开关；添加文件夹只在资料库行尾 `+` 与 Ctrl+Shift+O。
- **Q-155/Q-154**：外部单文件只走 `boot::apply_startup` 文件分支与 `single_instance`；图片 `Raster.size` 原图、
  `ImageCache` 键含 `max_px`、lightbox 高清只认本地路径。
- cpui 隐式 ID（P-032）——条件兄弟元素改后续 ID，占位容器/浮层始终声明；`aimio-md` 树深 256；宽容枚举
  `aimio-config/src/lenient.rs`；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `...\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`、`cargo xtask selfcheck [--perf] [--shots]`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行；推送/发布/改设置
  须所有者明确要求。桌面 `Start-Aimio-Dev.bat`（先 cargo build；运行中 exe 锁二进制，重启前先关窗口）。

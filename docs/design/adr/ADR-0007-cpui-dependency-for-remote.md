# ADR-0007：cpui 依赖的远端获取方式（vendor 快照，长期切 crates.io）

- 状态：生效
- 日期：2026-12-15
- 关联：[ADR-0001](ADR-0001-cpui-replatform.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [roadmap §3.3 Q-098](../roadmap/00-roadmap.md) · `.github/workflows/ci.yml`

## 背景

`Cargo.toml` 当前把 cpui 的四个 crate（`cpui` / `cpui-icons` / `cpui-render` / `cpui-test`）
写成本机绝对路径依赖（路径见 `local/paths.md`）。这只在本机成立：

- 远端 clone 后 `cargo build` 找不到该路径，源码不可构建；
- `Cargo.lock` 对 path 依赖没有校验和，无法复现；
- CI/其他贡献者无法获得同一份 cpui。

同时查到三个事实：

1. crates.io 已有 cpui 0.3.0（四个 crate 均已发布，Apache-2.0）。
2. 但项目使用了 **0.3.0 之后**才加入的 API：`focus_ring(false)`（设置页多处）与
   `open_context_menu_at`（宫格右键）。直接切 0.3.0 会编译失败；0.3.0 也缺少后续 12 个
   UI/文本修复。
3. 本地 cpui 在 `dev` 分支，`v0.3.0` 之后 12 个提交（HEAD `d4bfe12`）**没有推送到任何
   远端分支**，且有一个未提交的格式修改。因此也不能马上用 `git = …, rev = …` 指向它。

## 决策

**推送远端前，把 cpui 以固定快照 vendor 进本仓**：

1. 新增 `third_party/cpui/`，复制 cpui workspace 的根 `Cargo.toml`、`LICENSE`、
   `crates/cpui`、`crates/cpui-icons`、`crates/cpui-render`、`crates/cpui-test`
   （含测试字体资源）；不复制 `.git`、`target`、`docs`、`examples`。
2. 快照记录来源：仓库 URL、commit `d4bfe12…`、获取日期、本地差异（如有）。快照以
   **可构建的干净 commit** 为准，先清理/提交 cpui 工作树，避免把未提交修改混入。
3. 本仓 `Cargo.toml` 四个依赖改为相对路径 `third_party/cpui/crates/...`；`Cargo.lock`
   重新生成并提交。远端 clone 后无需任何本机路径或外部网络即可构建。
4. 许可证：cpui Apache-2.0；保留 `third_party/cpui/LICENSE`，在
   `THIRD-PARTY-NOTICES.md` 登记来源、版本与本地修改说明。
5. **长期**：上游发布包含 `focus_ring` / `open_context_menu_at` 的版本后，切
   `cpui = "0.3"`（或对应版本线）并从 crates.io 获取；删除 `third_party/cpui`，
   更新 standards/02 附录 A 与本文状态（另写 ADR 取代或在本篇注明）。
6. 本地继续高频调试 cpui 时，直接改 `third_party/cpui/` 快照；需要回到“外部上游仓库”
   时用一次性脚本改 Cargo.toml（不提交）或另立 ADR 改用 fork + git rev。

## 备选与否决理由

- **Fork + git rev**：把本地 12 个提交推到自己的 GitHub fork，`Cargo.toml` 用
  `git = …, rev = …`，本地用 `.cargo/config.toml` 的 `[patch]` 指回本机 path。技术上更轻，
  但依赖 fork 长期存在、需要处理本地 cpui 的 `dev` 分叉（ahead 9 / behind 8）并持续维护；
  当前阶段不作为默认。
- **等上游发版**：发布时间不可控，不能作为“推送远端”的前置方案；只作为长期目标。
- **保持绝对 path**：远端不可构建，直接否决。
- **CI 里 clone 到固定 `F:/` 路径**：只对所有者本机成立，违背可复现构建，否决。

## 后果

- 仓库增加约数 MB（cpui 四个 crate 源码；不含 target）。换来 clone 即可构建、离线可构建、
  版本可复现。
- cpui 上游更新从“改 path 自动生效”变成“手工同步快照 + 记录差异”，需要一条
  `scripts/sync-cpui`（或文档步骤）与提交纪律。
- 许可证与来源说明成为发布前检查项（standards/03）。
- CI 仍须从模板的 Ubuntu 改为 Windows，并按仓库可见性确定触发策略（Q-098）；本 ADR 只解决
  依赖获取方式，不解决 CI 平台问题。
- 发布给用户的 exe/安装包不包含 cpui 源码；本决策只影响“从源码构建”。

## 本地补丁清单（vendor 时保留）

- **文字档位统一**（2026-12-16）：cpui 控件的基础文字色统一取 `foreground`；
  `muted_foreground` 只服务说明档（描述、占位符、禁用态、快捷键提示、装饰图标）。
  - `ui/text.rs`：`Text` 默认色 `muted_foreground` → `foreground`。
  - `ui/menu.rs`、`ui/sidebar.rs`、`ui/breadcrumb.rs`、`ui/tabs.rs`、`ui/segmented.rs`、
    `ui/collapsible.rs`、`ui/table.rs`（表头）、`ui/button.rs`（Ghost/Outline/Secondary 文字）：
    基础文字色 → `foreground`；悬停/选中靠底色或下划线区分，不再靠文字变深。
  - 档位与颜色定义见 `docs/design/ui/typography.md` §1/§3（大标题 / 次标题 / 正文 / 说明）。
- **图标档**（2026-12-16）：`ui/button.rs` 的 icon-only 按钮图标默认
  `muted_foreground`、悬停/按下渐到 `foreground`；带文字按钮的图标仍与文字同色。
  `ui/sidebar.rs`（设置页左导航）与 `ui/tree.rs`（文档侧栏文件树）的图标同规则：
  默认浅，悬停/选中加深；文字保持 `foreground`。与 `docs/design/ui/icon-system.md` §2 一致。
- **行内 run 级样式**（2026-12-16，Phase-6 W1）：`ui/rich_text.rs` 新增
  `TextRun::font_scale` / `baseline_shift` / `bg_radius` / `pad_x` / `border`；`rich.rs` 的
  `Run` / `Look` 携带对应字段，`look()` 按 run 解析字号比例、背景圆角、水平 pad、基线偏移
  与边框，`paint` 按偏移绘制文本与边框。供行内代码 0.875em、`==高亮==` 圆角 2、`kbd` 键帽、
  `sub`/`sup` 基线偏移使用；默认字段值保持既有行为（`font_scale=1`、无偏移/边框）。
  同批 `ui/button.rs` 为 `Button` 增加 `text_color` / `fills` / `corner_radius` / `pad_x` /
  `control_height` / `font_size` 覆写（代码卡胶囊按钮保留 Button 语义与键盘可达性）。
- **滑块无障碍名**（2026-12-16，Phase-6 W2）：`ui/slider.rs` 为 `Slider` 增加 `label(...)`
  （设置页字号/行距滑杆的 accessible name）。
- `crates/cpui/src/platform/windows/file_dialog.rs`：既有未提交修改（所有者保留，vendor 前确认）。

## 补记（2026-12-18）

- 上游于 2026-12-17 发布 0.4.0（commit `e8edd7a`），但仍不含本仓本地补丁（`focus_ring(false)`、
  `open_context_menu_at`、`DropdownMenu::width`、行内 run 样式、滑杆无障碍名、按钮覆写、`IFileDialog` 等）；
  直接切 crates.io 0.4.0 编译失败（22 个错误）。
- 已在分支 `test/cpui-0.4-upgrade` 按本文把 0.4.0 + 本地补丁固化为 `third_party/cpui/` 快照并跑门禁/离屏视觉自检；
  长期切 crates.io 的目标不变，前置条件为本仓补丁回流上游（见 [research/21](../research/21-cpui-0.4-upgrade-evaluation.md)）。

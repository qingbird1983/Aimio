# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-231 侧栏交互改造（资料库小三角热区 + 工作区详情页左栏文件树，实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者实机验收 Q-231（细节下一轮再调，未决项见方案 §4）；开工照例清点债务（roadmap backlog §3.1 17 个 200~299 函数清理、PDF 格式独立评估等）。发布日志惯例沿用：每次发布打 tag 前写 `.github/release-notes/{tag}.md`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-231（进行中 · 待验收）**：[方案](../docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)
  - ① 资料库分区头展开/收叠只认首列小三角热区（图标槽约 18px 宽）；点行本体只进资料库根视图，不再 toggle；`+`/右键/动画不变。
  - ② 资料库展开后**只列工作区名**（文件树移除、无折叠、不加载目录数据）；点工作区名进入该工作区详情页（与根视图点工作区卡片/列表行同一逻辑：右栏进工作区宫格 + 左栏切详情侧栏）。
  - ③ 工作区详情页左栏隐藏主页/资料库分区头，首行当前工作区名（`WorkspaceDetailRoot`，不可折叠），其下直接铺开根目录树（根目录条目与工作区名同列不缩进、根层无引导竖线；根层不写 `expanded` 按需加载），子目录起每级 +16 可展开/收叠；面包屑回资料库根视图、切主页、进其他工作区或移除工作区时退出，设置往返保留；「定位到侧栏」改为进入目标工作区详情侧栏。
  - 实现：`App.workspace_detail: Option<PathBuf>`（UI 瞬态）；`aimio-workspace::sidebar::build_rows`（仅分区头 + 工作区名列表，`RowKind::Workspace { root, label }`）与 `build_workspace_detail_rows`（详情文件树）；`gallery::open`（由根视图进入）、`tree_actions::open_workspace_detail`、`document`/`viewer` 打开文档时维护；`sidebar/{tree,paint,dir_cache,mod}`、`section.rs`、`menu_actions.rs`；`dir_cache` 仅详情模式加载根层/子目录；CLI `workspace rows` 规格/输出同步（`expanded` 不再生成文件树）；Phase-8 设计稿 00 加修订注记。
  - 未决细节（方案 §4，下一轮调）：详情页首行工作区名是否可点击/选中；主页最近工作区/快速打开/启动恢复等其它入口是否进详情；详情页右栏导航是否联动/文档页面包屑补资料库段；详情树是否只按启用格式过滤；小三角热区视觉/键盘展开。
- 最近已完成：Q-230 审计 40 全部 12 条 + v0.1.2 发布（2026-12-29，细节在 CHANGELOG / roadmap §1.1 / 基线 `f0b392f`）。

## 自验（2026-12-29，Q-231 轮，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`aimio-workspace --lib` 86 passed（含新增模型单测）；`aimio-app --lib` 400 passed（含 roots/reveal/gate/list 用例）；集成 `layout` 55 / `sidebar_tree` 2 / `sidebar_standard` 3 / `gallery_list_view` 6 / `gallery_card_click` 1 / `title_bar_actions` 2 / `display_filter` 3 全过；全工作区 105 个 lib/集成 test target **1386 passed / 0 failed / 1 ignored**；doctests 通过；`scripts/check-size` 通过（3 项既有提醒：briefs 82>30、tmp 521>20、活文档 157>150）；`scripts/check-secrets` 通过（398 文件）。
- **环境绕行（failed → passed，非代码问题）**：本机当前环境拒绝 target 目录下 exe 写系统 temp / 仓库 `tmp/`（`PermissionDenied`）。全量用例把 test exe 复制到仓库根下 `target-scratch` 并以之为 `TEMP`/`TMP` 运行（含 CLI 子进程 `domains`/`cli`/`edit_export_batch` 全过）；`aimio-workspace` 路径别名用例假设系统 temp 在 `C:`，在普通 temp 下复跑 86 passed 全过；`target-scratch` 已清理。
- **not run**：安装版重建（验收后按惯例 `cargo build --release -p aimio --locked` → ISCC → `dist\aimio-0.1.2-setup.exe`，0.1.2 未升）；git push / 发布；所有者实机 UI 走查。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将 test exe 复制到系统 temp 运行；涉及 `aimio-core.exe` 子进程的 CLI 用例需把 `TEMP`/`TMP` 指到仓库内 `target-scratch` 一类目录（勿用仓库 `tmp/`，同样被拒）。
- Q-231 相关：详情侧栏仅由「资料库根视图点工作区卡片/行」进入；`enter_library_roots` 清 `workspace_detail` 并清选中；`sync_to` 门控为 `library_expanded || workspace_detail.is_some()`；`ensure_expanded_loaded` 详情模式强制按需加载工作区根层（不写 `expanded`）。
- 发布链路依赖代理 7897 可用；若失效按当轮环境重新探测本地代理端口（不进仓库）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

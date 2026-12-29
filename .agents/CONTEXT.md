# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-231~Q-234 四轮（侧栏详情/导航按钮组/工作区彩标/详情首行工具区）全部验收通过并重建安装版；tmp 归 AI 自管规则落盘** · 分支 `main`
- 下一轮首项：看板无进行中任务，从 roadmap §3 backlog 取下一项（开工照例清点债务：§3.1 17 个 200~299 函数清理、PDF 格式独立评估等）。发布日志惯例沿用：每次发布打 tag 前写 `.github/release-notes/{tag}.md`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-234（已验收 2026-12-29 · 封存；安装版已重建 0.1.2 未升）**：[方案](../docs/design/plans/q-234-workspace-detail-header-pill-toolbar.md)
  - 详情首行工作区名胶囊：徽标 + 名字 + `ChevronDown` 小三角组成胶囊，悬停/选中底色宽按名字实测宽计算（上限 = 侧栏宽 − 28 − 8 − 工具区 76；名字截断），不再铺满整行；小三角紧跟名字后（间隔 4）；选中共享块段宽同步胶囊宽（`RowView.pill_width`）。
  - 切换面板：`menu_system::dropdown_anchored(ui, menus, trigger, anchor, align, body)`（`dropdown` 委托同实现）；anchor = `Rect::new(行左 + 14, 行顶, 胶囊宽, 行高)` → 面板左缘=胶囊左缘；面板过滤当前详情工作区；过滤后无其它工作区不展开。
  - 首行右侧工具区（24 盒 `icon_button` ×3、间距 2、**右缘 = 侧栏宽 − `NAV_PAD_X`(14)，与目录行高亮右缘右对齐**；`on_toolbar` 热区屏蔽行激活/切换面板）：① **刷新**（`buttons::refresh_button` 自绘 Refresh 图标；`sidebar::refresh_workspace(app, root)` 只重扫当前工作区根并合并回填：替换 `app.scanned` 目标根项、仅清该根下 `dir_cache`/`sidebar_loaded`/节点快照，其他工作区保留；在途扫描时 `scan_pending` 落地后全量补扫。旋转：`motion::spin(ui, active)` 基于 `ui.elapsed()/0.6s` 取小数圈，`active` 时每帧 `request_repaint` 循环不停；`active = app.scan_rx.is_some()` 经 `PaintContext.scanning` 传入；扫描结束停 0（静止刷新形状）；`reduce_motion` 不转）；② 折叠所有目录（`IconName::CollapseAll`，清 `app.expanded` 中当前工作区根及以下）；③ 三点菜单（`IconName::More`，`dropdown` 锚定按钮 `Align::Start` 左对齐三点：新建文件 / 新建文件夹 / 分隔线 / 复制当前目录路径 / 从资源管理器打开 → 复用 `MenuAction::NewDocument` / `NewFolder` / `CopyPath` / `Reveal`，落当前工作区根）。i18n 新增 `workspace-new-file` / `workspace-copy-dir-path` / `workspace-open-in-explorer` / `workspace-collapse-all`（zh/en）。
  - 扫描调度已拆 `crates/aimio-app/src/workspace/sidebar/scan.rs`（`rescan`/`refresh_workspace`/`start_scan`/`poll_scan` + 2 条单测；`App.scan_full` 区分全量/单根回填）；`sidebar/mod.rs` 456 行。
- **Q-233（已验收 2026-12-29 · 封存；安装版已随 Q-234 批次重建）**：[方案](../docs/design/plans/q-233-workspace-color-badges-and-switcher.md)
  - 颜色：`Config.workspace_colors: BTreeMap<String,String>`（路径→`#rrggbb`，serde default，不升 FORMAT_VERSION）；添加工作区随机生成低饱和彩色（H 0~360 / S 0.38~0.52 / L 0.42~0.52）；启动 `normalize_and_save` 补旧配置缺色并写回；移除清色；`file_ops` 路径移动/删除同步迁移/清理颜色键。纯逻辑 `crates/aimio-workspace/src/workspace_color.rs`；`Config::default` 外移 `crates/aimio-config/src/default.rs`。
  - 侧栏：资料库工作区行前 8×8 彩色圆点；详情首行前 18×18 圆角彩色标 + 白字 11px 首字母；`Item.badge = MenuBadge::Dot(Color)`（菜单项圆点）；`OpenMenu.dropdown` 区分下拉与同一 trigger 的右键菜单。
- **Q-232（已验收 2026-12-29 · 封存；安装版已随 Q-234 批次重建）**：[方案](../docs/design/plans/q-232-topbar-nav-buttons-and-history.md)
  - 左上固定按钮组 = 侧栏开关 / 主页 / 后退 / 前进（32×32 同盒，左 12，gap 4）；除设置页外常显；设置页只保留侧栏开关；侧栏收起时主区顶栏左侧 pad 52→160；`ui/buttons.rs` 自绘盒悬停/按压前景 6%/10%。
  - 主页移出侧栏分区列表（`RowKind::SectionHome` 删除；CLI `workspace rows` 同步）；页面历史 `workspace/history.rs`（UI 瞬态，每帧末尾 `sync_nav_history` 自动 observe，未保存确认挂起 pending）；动作 `nav-home`/`nav-back`/`nav-forward`（App 组、默认空、GuiOnly、Global）。
- **译文缓存写失败弹窗修复（随 Q-232 轮，已提交）**：缺 `cmd-cache-write-failed` 文案补齐（zh/en）；错误带路径；`aimio_config::write_atomic` Windows `PermissionDenied` 重试 ≈2.5s。
- **Q-231（已验收 2026-12-29 · 封存；安装版已随 Q-234 批次重建）**：[方案](../docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)：资料库展开/收叠只认首列小三角热区；展开后只列工作区名；详情页左栏隐藏主页/资料库、根目录铺开、子目录每级 +16；面包屑回资料库根、切主页/跨工作区/移除时退出，设置往返保留。
- 最近已完成：Q-230 审计 40 全部 12 条 + v0.1.2 发布（2026-12-29，细节在 CHANGELOG / roadmap §1.1 / 基线 `f0b392f`）。

## 自验（2026-12-29，Q-234 轮，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`aimio-app --lib` 406 passed（含 `sidebar::scan::tests` 2 条：单根刷新合并回填、扫描在途刷新按钮循环旋转并在断流后静止；`reveal_tests` 5 条；`tree_tests` 胶囊断言；`motion` 时长断言）；`workspace_switcher` 3 passed（颜色/徽标同色 + 面板过滤当前项/左缘 14/切换/关闭；长短名字胶囊宽度不同；工具区靠右对齐目录行高亮右缘、折叠、三点菜单左对齐三点且四项齐全、新建文件夹落盘、新建文件草稿保存、刷新重扫）；相关集成全过：`layout` 55 / `sidebar_standard` 3 / `sidebar_tree` 2 / `gallery_list_view` 6 / `editor_menu` 3 / `window_chrome` 1 / `title_bar_actions` 3 / `structure_guard` 16 / `display_filter` 3 / `input_and_dialogs` 3 / `phase17_home_quick_open` 11；全工作区 118 个 lib/集成/文档测试 target **1400 passed / 1 failed / 1 ignored**（failed 为既有环境假设项 `aimio-workspace` path 别名用例，系统 temp 下单独跑 `aimio-workspace --lib` **89 passed**）；`scripts/check-size` 通过（3 项既有提醒）；`scripts/check-secrets` 通过（401 文件，清理 `target-scratch` 后复跑确认）。
- **环境绕行（非代码问题）**：本机全量测试把 `TEMP`/`TMP` 指到仓库根 `target-scratch`（勿提交，跑完清理；该目录会被 `check-secrets` 扫到，先清理再跑）。
- **passed（验收后，2026-12-29）**：所有者实机验收 Q-234 通过；本地安装版重建：release 构建（4m53s）→ ISCC（4.344s）→ `dist\aimio-0.1.2-setup.exe` 8,528,690 B（0.1.2 未升；仅本地，未推送；exe 版本 0.1.2）；重建前复跑 fmt / clippy `-D warnings` / 全量 118 targets **1400 passed / 1 failed（既有环境项）/ 1 ignored** / `aimio-workspace --lib`（系统 temp）89 passed / check-size（仅 briefs 1 项既有提醒）/ check-secrets（401 文件）。tmp 清理：521 文件 33.2 MB → 9 文件 1.3 MB（保留 `tmp/samples/` 与当日产物）。
- **验收（2026-12-29）**：Q-231 / Q-232 / Q-233 / Q-234 四轮均获所有者实机验收通过（同批封存；安装版 `dist\aimio-0.1.2-setup.exe` 8,528,690 B 已含全部四轮改动，0.1.2 未升）。
- **not run**：git push / 发布（未要求）；不自动启动任何 Aimio GUI/桌面脚本。
- 规则落盘（提交 `2d9b338`）：`tmp/` 由 AI 自管清理（自行安排，check-size 提醒自行消化，不转给所有者）；`briefs/` 归所有者自管（不清理不提醒）——见 standards/08 §6 与 roadmap §3.5。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内 `target-scratch` 一类目录（勿用仓库 `tmp/`）；`aimio-workspace` 路径别名用例须在系统 temp 下单独跑；`check-secrets` 前先清理 `target-scratch`。
- Q-234：刷新单根合并回填在 `sidebar/scan.rs`（`App.scan_full` 区分全量/单根；在途扫描时 `scan_pending` 落地后全量补扫）；旋转动效 `motion::spin(ui, active)` 基于 `ui.elapsed()` + `request_repaint`，扫描在途期间持续请求重绘——测试在扫描未完成时不要 `settle()`（会触发“spinner moves without end”超时），应注入/断流 `scan_rx` 或用 `frame/advance`；`paint.rs` 600 行贴顶，后续加代码需先拆；三点菜单锚定 `Align::Start`（按钮左缘）。
- Q-233：`Config.workspace_colors` 键按原路径写法存，查询/清理用 `same_path`；菜单下拉与右键共用 trigger id，由 `OpenMenu.dropdown` 区分。
- Q-232：`sync_nav_history` 每帧末尾观察页面快照；`nav_home/nav_back/nav_forward` 默认无快捷键；设置页屏蔽导航动作且左上按钮不渲染。
- 本机完整性标签坑（2026-12-29 实证）：仓库根 `E:\Warehouse\AIwork\Aimio-MD` 曾被注入 Low 完整性标签 + Everyone DENY；已修复（根 ACL/标签、删旧 target 重建，exe Medium）。若再出现写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；若失效按当轮环境探测本地代理端口（不进仓库）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

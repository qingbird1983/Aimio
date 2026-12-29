# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-234 工作区详情首行调整（胶囊底色 / 切换面板对齐与过滤 / 刷新·折叠·更多菜单工具区，实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者实机验收 Q-234 与 Q-233（含 Q-231/Q-232 仍待验收）；开工照例清点债务（roadmap backlog §3.1 17 个 200~299 函数清理、PDF 格式独立评估等）。发布日志惯例沿用：每次发布打 tag 前写 `.github/release-notes/{tag}.md`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-234（进行中 · 待验收）**：[方案](../docs/design/plans/q-234-workspace-detail-header-pill-toolbar.md)
  - 详情首行工作区名胶囊：徽标 + 名字 + `ChevronDown` 小三角组成胶囊，悬停/选中底色宽按名字实测宽计算（上限 = 侧栏宽 − 28 − 16 − 工具区 76；名字截断），不再铺满整行；小三角紧跟名字后（间隔 4）；选中共享块段宽同步胶囊宽（`RowView.pill_width`）。
  - 切换面板：新增 `menu_system::dropdown_anchored(ui, menus, trigger, anchor, align, body)`（`dropdown` 委托同实现）；anchor = `Rect::new(行左 + 14, 行顶, 胶囊宽, 行高)` → 面板左缘=胶囊左缘；面板过滤当前详情工作区；过滤后无其它工作区不展开。
  - 首行右侧工具区（24 盒 `icon_button` ×3、间距 2、右对齐；`on_toolbar` 热区屏蔽行激活/切换面板）：① 刷新（`buttons::refresh_button` 自绘 Refresh 图标绕中心旋转；点击 → `sidebar::rescan(app)` + `app.refresh_spin_pending = true`；下一帧 `PaintContext.refresh_spin` → `render_row` 调 `motion::snap(ui, REFRESH_SPIN_KEY, 0.0)` + `motion::spin`（0.6s 0→1，角度 = progress×2π）；`reduce_motion` 不转）；② 折叠所有目录（`IconName::CollapseAll`，清 `app.expanded` 中当前工作区根及以下路径）；③ 三点菜单（`IconName::More`，`dropdown` 锚定按钮 `Align::End`：新建文件 / 新建文件夹 / 分隔线 / 复制当前目录路径 / 从资源管理器打开 → 复用 `MenuAction::NewDocument` / `NewFolder` / `CopyPath` / `Reveal`，落当前工作区根）。i18n 新增 `workspace-new-file` / `workspace-copy-dir-path` / `workspace-open-in-explorer` / `workspace-collapse-all`（zh/en）。
- **Q-233（进行中 · 待验收）**：[方案](../docs/design/plans/q-233-workspace-color-badges-and-switcher.md)
  - 颜色：`Config.workspace_colors: BTreeMap<String,String>`（路径→`#rrggbb`，serde default，不升 FORMAT_VERSION）；添加工作区随机生成低饱和彩色（H 0~360 / S 0.38~0.52 / L 0.42~0.52，`RandomState` 无新依赖）；启动 `normalize_and_save` 补旧配置缺色并写回；`remove_workspace` 清色；`file_ops` 移动/删除路径同步迁移/清理颜色键。纯逻辑 `crates/aimio-workspace/src/workspace_color.rs`；`Config::default` 外移到 `crates/aimio-config/src/default.rs` 守 600 行。
  - 侧栏：资料库工作区行前 8×8 彩色圆点；详情首行前 18×18 圆角彩色标 + 白字 11px 首字母（单个字母数字大写，空→`?`）；`PaintRow.badge: Option<RowBadge>` / `trailing` / `PaintContext.workspace_colors`。
  - 下拉：`Item.badge = MenuBadge::Dot(Color)`（`Item::dot`）+ `menu_row` 圆点绘制；`OpenMenu.dropdown` 区分下拉与同一 trigger 的右键菜单（防互串）；面板宽按内容计算（最小 192）。
- **Q-232（进行中 · 待验收）**：[方案](../docs/design/plans/q-232-topbar-nav-buttons-and-history.md)
  - 左上固定按钮组 = 侧栏开关 / 主页 / 后退 / 前进（`shell/nav_buttons.rs`；32×32 同盒，左 12，gap 4）；除设置页外常显；设置页只保留侧栏开关；侧栏收起时主区顶栏左侧 pad 52→160。`ui/buttons.rs` 自绘盒悬停/按压前景 6%/10%。
  - 主页移出侧栏分区列表（`RowKind::SectionHome` 删除；CLI `workspace rows` 同步）；页面历史 `workspace/history.rs`（UI 瞬态：`NavPage = Home / LibraryRoots / Gallery{dir,detail} / Document{path,detail} / Empty`，每帧末尾 `sync_nav_history` 自动 observe，未保存确认挂起 pending）；动作 `nav-home`/`nav-back`/`nav-forward`（App 组、默认空、GuiOnly、Global；i18n 已加）。
- **译文缓存写失败弹窗修复（随 Q-232 轮，已提交）**：缺 `cmd-cache-write-failed` 文案补齐（zh/en）；`save_cache`/`save_config` 错误带路径；`aimio_config::write_atomic` Windows `PermissionDenied` 重试 6 轮（≈2.5s）。
- **Q-231（进行中 · 待验收）**：[方案](../docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)
  - 资料库展开/收叠只认首列小三角热区；展开后只列工作区名；详情页左栏隐藏主页/资料库、首行当前工作区名（不可折叠）、根目录铺开、子目录每级 +16；面包屑回资料库根、切主页/跨工作区/移除时退出，设置往返保留。
- 最近已完成：Q-230 审计 40 全部 12 条 + v0.1.2 发布（2026-12-29，细节在 CHANGELOG / roadmap §1.1 / 基线 `f0b392f`）。

## 自验（2026-12-29，Q-234 轮，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy -p aimio-app -p aimio-i18n --all-targets -- -D warnings`；`aimio-app --lib` 404 passed；`workspace_switcher` 4 passed（新建：颜色/徽标同色 + 面板过滤当前项/左缘 14/切换/关闭；长短名字胶囊宽度不同；工具区折叠/三点菜单四项/新建文件夹落盘/新建文件草稿保存/刷新重扫；刷新按钮旋转一周像素动效）；相关集成全过：`layout` 55 / `sidebar_standard` 3 / `sidebar_tree` 2 / `gallery_list_view` 6 / `editor_menu` 3 / `window_chrome` 1 / `title_bar_actions` 3 / `structure_guard` 16 / `display_filter` 3 / `input_and_dialogs` 3 / `phase17_home_quick_open` 11；全工作区 118 个 lib/集成/文档测试 target **1399 passed / 1 failed / 1 ignored**（failed 为既有环境假设项 `aimio-workspace` path 别名用例，系统 temp 下单独跑 `aimio-workspace --lib` **89 passed / 0 failed**）；`scripts/check-size` 通过（3 项既有提醒：活文档超软上限、briefs 82>30、tmp 521>20）；`scripts/check-secrets` 通过（401 文件）。
- **环境绕行（非代码问题）**：本机全量测试把 `TEMP`/`TMP` 指到仓库根 `target-scratch`（勿提交，跑完清理）。
- **not run**：安装版重建（验收后按惯例 `cargo build --release -p aimio --locked` → ISCC → `dist\aimio-0.1.2-setup.exe`，0.1.2 未升）；git push / 发布；所有者实机 UI 走查（Q-234 与 Q-231/232/233 验收）；不自动启动任何 Aimio GUI/桌面脚本。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内 `target-scratch` 一类目录（勿用仓库 `tmp/`）；`aimio-workspace` 路径别名用例须在系统 temp 下单独跑。
- Q-234：刷新按钮复用 `sidebar::rescan`（扫描全部已添加工作区并重建；当前工作区随之刷新；未做单工作区扫描子集）；旋转动效为点击后一圈 0.6s（不随扫描时长循环）；`motion::spin` 键 `REFRESH_SPIN_KEY` 在 `paint.rs`，`refresh_spin_pending` 在 `App`；`paint.rs` 恰好 600 行贴顶，后续加代码需先拆；`render_row` 右侧工具区绝对定位（命中在透明 canvas 之后声明）；`menu_system` 下拉 anchor 由 `open_dropdown(trigger, anchor, align)` 指定。
- Q-233：`Config.workspace_colors` 键按原路径写法存，查询/清理用 `same_path` 容错；`file_ops` 的 `map_path`/`drop_path_prefix` 同步迁移/清理颜色键；菜单下拉与右键共用 trigger id，由 `OpenMenu.dropdown` 区分，新增菜单调用时注意此契约；`menu_system_render` 的 `any_icon` 与 `panel_width` 已计 badge。
- Q-232：`sync_nav_history` 每帧末尾观察页面快照；`nav_home/nav_back/nav_forward` 默认无快捷键；设置页屏蔽导航动作且左上按钮不渲染。
- 本机完整性标签坑（2026-12-29 实证）：仓库根 `E:\Warehouse\AIwork\Aimio-MD` 曾被注入 Low 完整性标签 + Everyone DENY；已修复（根 ACL/标签、删旧 target 重建，exe Medium）。若再出现写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；若失效按当轮环境探测本地代理端口（不进仓库）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

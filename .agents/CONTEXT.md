# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-233 工作区彩色标识（圆点 / 首字母圆角标）与工作区切换下拉面板（实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者实机验收 Q-233（含 Q-231/Q-232 仍待验收）；开工照例清点债务（roadmap backlog §3.1 17 个 200~299 函数清理、PDF 格式独立评估等）。发布日志惯例沿用：每次发布打 tag 前写 `.github/release-notes/{tag}.md`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-233（进行中 · 待验收）**：[方案](../docs/design/plans/q-233-workspace-color-badges-and-switcher.md)
  - 颜色：`Config.workspace_colors: BTreeMap<String,String>`（路径→`#rrggbb`，serde default，不升 FORMAT_VERSION）；添加工作区随机生成低饱和彩色（H 0~360 / S 0.38~0.52 / L 0.42~0.52，`RandomState` 无新依赖）；启动 `normalize_and_save` 补旧配置缺色并写回；`remove_workspace` 清色（重新添加换新色）；`file_ops` 移动/删除路径同步迁移/清理颜色键。纯逻辑在 `crates/aimio-workspace/src/workspace_color.rs`（`generate/assign/ensure/forget/workspace_color_hex/workspace_initial`）；`Config::default` 外移到 `crates/aimio-config/src/default.rs` 守 600 行。
  - 侧栏：资料库展开的工作区行前 8×8 彩色圆点（居中 18px 图标槽）；工作区详情首行 18×18 圆角方块（radius 4）+ 白字 11px 首字母（首个字母数字大写，空→`?`）+ 行尾 `ChevronDown`（`ICON_SM`）；`PaintRow.badge: Option<RowBadge>` / `trailing` / `PaintContext.workspace_colors`。
  - 下拉面板：点击/键盘激活详情首行，`ui::menu_system::dropdown` 锚定行下方列出全部工作区（`app.workspaces` 顺序，每项 `Item::dot` 同色 8×8 圆点 + `root_label`）；选另一项走 `RowClick::Workspace`→`open_workspace_detail` 切详情页；同项仅关闭；外部点击/Esc 关闭。`Item.badge = MenuBadge::Dot(Color)`；`OpenMenu.dropdown` 区分下拉与同一 trigger 的右键菜单（防互串）；面板宽按内容计算（最小 192）。
- **Q-232（进行中 · 待验收）**：[方案](../docs/design/plans/q-232-topbar-nav-buttons-and-history.md)
  - 左上固定按钮组 = 侧栏开关 / 主页 / 后退 / 前进（`shell/nav_buttons.rs`；32×32 同盒，左 12，gap 4）；除设置页外常显（侧栏隐藏/只读查看器也显示）；设置页只保留侧栏开关（折叠设置导航），主页/后退/前进不显示且不入历史；侧栏收起时主区顶栏左侧 pad 52→160。`ui/buttons.rs` 的 `toolbar_button`/`icon_button` 改走自绘盒（与侧栏开关同盒），悬停/按压前景 6%/10%。
  - 主页移出侧栏分区列表（`RowKind::SectionHome` 删除，侧栏只剩资料库分区头；CLI `workspace rows` 同步）；主页按钮在主页禁用，点击走 Switch 转场。
  - 页面历史 `workspace/history.rs`（UI 瞬态不持久化）：`NavPage = Home / LibraryRoots / Gallery{dir,detail} / Document{path,detail} / Empty`；每帧末尾 `sync_nav_history()` 自动 observe；后退/前进按游标恢复；未保存确认挂起 `pending`（取消放弃）；设置页不入历史。
  - 动作注册：`aimio-actions` 新增 `nav-home`/`nav-back`/`nav-forward`（App 组、默认空、GuiOnly、Global；`action-standards.md` §5.1/§5.2 同步；测试 `crates/aimio-actions/src/tests.rs`）；`shortcuts_defs.rs` 同步；`shortcuts.rs::handle_nav_actions`（设置页屏蔽，查看器可用）；i18n 新增 `nav-home`/`nav-back`/`nav-forward`。
- **译文缓存写失败弹窗修复（随 Q-232 轮，已提交）**：
  - 缺 i18n key `cmd-cache-write-failed` → zh/en `commands.ftl` 补「写入译文缓存失败：{ $error }」，三处调用统一带 `$error`；错误文本附路径。
  - `aimio_config::write_atomic` Windows `PermissionDenied` 整段流程重试 6 轮（40/80/160/320/640/1280ms ≈2.5s，每轮独立 tmp）。
- **Q-231（进行中 · 待验收）**：[方案](../docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)
  - 资料库分区头展开/收叠只认首列小三角热区；点行本体只进资料库根视图；展开后只列工作区名（点进详情页）；详情页左栏隐藏主页/资料库、首行当前工作区名（不可折叠）、根目录铺开、子目录每级 +16 展开/收叠；面包屑回资料库根、切主页/跨工作区/移除时退出，设置往返保留。Q-232 后侧栏普通列表只剩「资料库」分区头。
- 最近已完成：Q-230 审计 40 全部 12 条 + v0.1.2 发布（2026-12-29，细节在 CHANGELOG / roadmap §1.1 / 基线 `f0b392f`）。

## 自验（2026-12-29，Q-233 轮，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy -p aimio-workspace -p aimio-app -p aimio-config --all-targets -- -D warnings`；`aimio-workspace::workspace_color` 3 passed；`aimio-app --lib` 404 passed（含 `boot::normalize_and_save_fills_workspace_colors_once`）；相关集成全过：`layout` 55 / `sidebar_standard` 3 / `sidebar_tree` 2 / `workspace_switcher` 1（新：圆点/徽标像素同色 + 彩色、下拉列出并切换、同项/Esc/外部点击） / `gallery_list_view` 6 / `editor_menu` 3 / `window_chrome` 1 / `title_bar_actions` 3 / `structure_guard` 16 / `display_filter` 3；全工作区 118 个 lib/集成/文档测试 target **1396 passed / 1 failed / 1 ignored**（failed 为既有环境假设项 `aimio-workspace` path 别名用例，假设系统 temp 在 `C:`；在系统 temp 下单独跑 `aimio-workspace --lib` **89 passed / 0 failed**）；`scripts/check-size` 通过（3 项既有提醒：活文档 159>150、briefs 82>30、tmp 521>20）；`scripts/check-secrets` 通过（400 文件）。
- **环境绕行（非代码问题）**：本机全量测试把 `TEMP`/`TMP` 指到仓库根 `target-scratch`（勿提交，跑完已删）；系统 temp 单独跑 `aimio-workspace --lib` 89 passed。
- **not run**：安装版重建（验收后按惯例 `cargo build --release -p aimio --locked` → ISCC → `dist\aimio-0.1.2-setup.exe`，0.1.2 未升）；git push / 发布；所有者实机 UI 走查（Q-233 与 Q-231/232 验收）；不自动启动任何 Aimio GUI/桌面脚本。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内 `target-scratch` 一类目录（勿用仓库 `tmp/`，同样被拒）；`aimio-workspace` 路径别名用例须在系统 temp 下单独跑。
- Q-233 相关：`Config.workspace_colors` 键按原路径写法存，查询/清理用 `same_path` 容错；`normalize_config_paths` 不改颜色表（旧键仍能 same_path 命中）；`file_ops` 的 `map_path`/`drop_path_prefix` 同步迁移/清理颜色键；菜单下拉与右键共用 trigger id，由 `OpenMenu.dropdown` 区分，新增菜单调用时注意此契约；`menu_system_render` 的 `any_icon` 与 `panel_width` 已计 badge。
- Q-232 相关：`sync_nav_history` 每帧末尾观察页面快照，未保存确认期间保留 `pending` 游标；`nav_home/nav_back/nav_forward` 默认无快捷键（可在设置 › 快捷键录制）；设置页屏蔽导航动作且左上按钮不渲染；`title_bar.rs` 与 `aimio-actions/src/lib.rs` 已按体量门禁拆分。
- 缓存写失败：`write_atomic` 现对 Windows `PermissionDenied` 重试 ~2.5s；若同一路径仍失败，优先查文件/目录 ACL、受控文件夹访问、同步盘/杀软占用；错误文案已带完整路径。
- **本机完整性标签坑（2026-12-29 实证）**：仓库根 `E:\Warehouse\AIwork\Aimio-MD` 曾被注入 `Mandatory Label\Low Mandatory Level`（另有 `Everyone:(DENY)(DC)` 与特殊 SID `S-1-4-357307563-530023628` ACE）；从 `target\` 继承 Low 标签的 exe 以低完整性运行，写 Medium 的 `%APPDATA%\Aimio` 一律 `PermissionDenied (os error 5)`——表现为配置/翻译缓存保存失败弹窗、`cargo test` 写 temp 被拒，与代码无关（同一 exe 复制到 C:/E: 根运行即成功；C: 盘安装版也正常）。已清根目录 Everyone DENY、完整性改为 Medium、删旧 `target` 重建（新 exe 为 Medium，`aimio-core` 写 APPDATA 验证通过）；特殊 SID 的 Allow ACE 暂留（`icacls /remove` 未移除，无害）。若再次出现写拒绝，先 `icacls <仓库>` 查是否又被注 Low/Deny，不要先怀疑代码。
- 发布链路依赖代理 7897 可用；若失效按当轮环境重新探测本地代理端口（不进仓库）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

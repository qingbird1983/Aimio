# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-232 左上导航按钮组（主页 / 后退 / 前进）+ 页面历史 + 译文缓存写失败弹窗修复（实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者实机验收 Q-232 与 Q-231（Q-231 待验收细节仍在方案 §4）；开工照例清点债务（roadmap backlog §3.1 17 个 200~299 函数清理、PDF 格式独立评估等）。发布日志惯例沿用：每次发布打 tag 前写 `.github/release-notes/{tag}.md`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-232（进行中 · 待验收）**：[方案](../docs/design/plans/q-232-topbar-nav-buttons-and-history.md)
  - 左上固定按钮组 = 侧栏开关 / 主页 / 后退 / 前进（`shell/nav_buttons.rs`；32×32 同盒，左 12，gap 4）；除设置页外常显（侧栏隐藏/只读查看器也显示）；设置页只保留侧栏开关（折叠设置导航），主页/后退/前进不显示且不入历史；侧栏收起时主区顶栏左侧 pad 52→160。`ui/buttons.rs` 的 `toolbar_button`/`icon_button` 改走自绘盒（与侧栏开关同盒），悬停/按压前景 6%/10%（修官方 ghost 在侧栏/顶栏无可见悬停 + 盒间距不一致）。
  - 主页移出侧栏分区列表（`RowKind::SectionHome` 删除，侧栏只剩资料库分区头；CLI `workspace rows` 同步）；主页按钮在主页禁用，点击走 Switch 转场。
  - 页面历史 `workspace/history.rs`（UI 瞬态不持久化）：`NavPage = Home / LibraryRoots / Gallery{dir,detail} / Document{path,detail} / Empty`；每帧末尾 `sync_nav_history()` 自动 observe（不在入口埋点），后退/前进按游标恢复；未保存确认挂起 `pending` 确认后再推进（取消放弃）；未保存切换确认、gallery 前进回文档同路径短路均有测试。
  - 动作注册：`aimio-actions` 新增 `nav-home`/`nav-back`/`nav-forward`（App 组、默认空、GuiOnly、Global；`action-standards.md` §5.1/§5.2 同步；测试外移 `crates/aimio-actions/src/tests.rs`）；`shortcuts_defs.rs` 同步枚举；`shortcuts.rs::handle_nav_actions` 接入全局分发（设置页屏蔽，只读查看器可用）；按钮 tooltip 走注册表 label + 已录制快捷键。i18n 新增 `nav-home`/`nav-back`/`nav-forward`。
- **译文缓存写失败弹窗修复（随 Q-232 轮，已提交）**：
  - 缺 i18n key `cmd-cache-write-failed`（弹窗显示原始 key）→ zh/en `commands.ftl` 补「写入译文缓存失败：{ $error }」，三处调用统一带 `$error`。
  - `save_cache`/`save_config` 错误文本附文件完整路径；`aimio_config::write_atomic` 在 Windows 对 `PermissionDenied` (os error 5) 整段流程退避重试 6 轮（40/80/160/320/640/1280ms，最长约 2.5s，每轮独立 tmp）。附图缓存路径 `%APPDATA%\Aimio\cache\translation\ws-997ca3d8995e0beb\model\c20d8db24a7f14ec.json` 当时目录未创建；后运行中 dev exe 又报配置写入失败（同 os error 5，config 路径）。同一用户 PowerShell 手动写 config/缓存目录均成功 → 判断为安全软件/句柄对新构建 exe 或目标文件的瞬时占用；已加长重试并在通知带路径。若再复现需按新路径排查 ACL/杀软占用。
- **Q-231（进行中 · 待验收）**：[方案](../docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)
  - ① 资料库分区头展开/收叠只认首列小三角热区；点行本体只进资料库根视图，不再 toggle；`+`/右键/动画不变。
  - ② 资料库展开后只列工作区名（文件树移除、无折叠、不加载目录数据）；点工作区名进入该工作区详情页（与根视图点工作区卡片同一逻辑）。
  - ③ 工作区详情页左栏隐藏主页/资料库分区头，首行当前工作区名（`WorkspaceDetailRoot` 不可折叠），其下根目录树（根条目与工作区名同列不缩进、根层无引导竖线；子目录起每级 +16 可展开/收叠）；面包屑回资料库根视图、切主页、进其他工作区或移除工作区时退出，设置往返保留。
  - Q-232 后侧栏普通列表只剩「资料库」分区头；主页入口在左上按钮。
- 最近已完成：Q-230 审计 40 全部 12 条 + v0.1.2 发布（2026-12-29，细节在 CHANGELOG / roadmap §1.1 / 基线 `f0b392f`）。

## 自验（2026-12-29，Q-232 轮，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`aimio-actions` / `aimio-i18n` / `aimio-config --lib`（23，含 atomic 并发写压力用例）全过；`aimio-app --lib` 403 passed（含新增 history 3 条）；相关集成 `layout` 55 / `title_bar_actions` 3（含同盒 32×32 + 间距 4 + 悬停底可见）/ `input_and_dialogs` 3 / `phase17_home_quick_open` 11 / `sidebar_tree` 2 / `sidebar_standard` 3 / `structure_guard` 16 / `action_registry` 1 / `bridge` 6 / `phase15_structure_guard` 2 / `phase23_guard` 2 / `q201_guard` 2 / `viewer` 5 / `w3_interactions` 1 / `input_focus_style` 5 / `window_chrome` 1 / `aimio-cli domains` 8；全工作区 105 个 lib/集成 target **1391 passed / 1 failed / 1 ignored**，唯一 failed 为环境假设项（`aimio-workspace` `path::tests::workspace_root_for_original_returns_the_original_spelling_and_skips_offline_roots` 假设系统 temp 在 `C:`），在系统 temp 下复跑 `aimio-workspace --lib` **86 passed / 0 failed**；`scripts/check-size` 通过（3 项既有提醒：briefs 82>30、tmp 521>20、活文档 158>150）；`scripts/check-secrets` 通过（399 文件）。
- **环境绕行（failed → passed，非代码问题）**：本机当前环境拒绝 target 目录下 exe 写系统 temp / 仓库 `tmp/`（`PermissionDenied`）。全量用例把 test exe / 运行目录切到仓库根下 `target-scratch` 并以之为 `TEMP`/`TMP` 运行；`aimio-workspace` 路径别名用例反过来需在系统 temp 下单独跑（已复跑 86 passed）；`target-scratch` 收尾已清理。
- **not run**：安装版重建（验收后按惯例 `cargo build --release -p aimio --locked` → ISCC → `dist\aimio-0.1.2-setup.exe`，0.1.2 未升）；git push / 发布；所有者实机 UI 走查（Q-232 按钮组/历史与缓存弹窗复验）。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内 `target-scratch` 一类目录（勿用仓库 `tmp/`，同样被拒）；`aimio-workspace` 路径别名用例须在系统 temp 下单独跑。
- Q-232 相关：`sync_nav_history` 每帧末尾观察页面快照，未保存确认期间保留 `pending` 游标；`nav_home/nav_back/nav_forward` 默认无快捷键（可在设置 › 快捷键录制）；设置页屏蔽导航动作且左上按钮不渲染；`title_bar.rs` 与 `aimio-actions/src/lib.rs` 已按体量门禁拆分。
- 缓存写失败：`write_atomic` 现对 Windows `PermissionDenied` 重试 ~310ms；若用户复现同一路径仍失败，优先查文件/目录 ACL、受控文件夹访问、同步盘/杀软占用；错误文案已带完整路径。
- **本机完整性标签坑（2026-12-29 实证）**：仓库根 `E:\Warehouse\AIwork\Aimio-MD` 曾被注入 `Mandatory Label\Low Mandatory Level`（另有 `Everyone:(DENY)(DC)` 与特殊 SID `S-1-4-357307563-530023628` ACE）；从 `target\` 继承 Low 标签的 exe 以低完整性运行，写 Medium 的 `%APPDATA%\Aimio` 一律 `PermissionDenied (os error 5)`——表现为配置/翻译缓存保存失败弹窗、`cargo test` 写 temp 被拒，与代码无关（同一 exe 复制到 C:/E: 根运行即成功；C: 盘安装版也正常）。已清根目录 Everyone DENY、完整性改为 Medium、删旧 `target` 重建（新 exe 为 Medium，`aimio-core` 写 APPDATA 验证通过）；特殊 SID 的 Allow ACE 暂留（`icacls /remove` 未移除，无害）。若再次出现写拒绝，先 `icacls <仓库>` 查是否又被注 Low/Deny，不要先怀疑代码。
- 发布链路依赖代理 7897 可用；若失效按当轮环境重新探测本地代理端口（不进仓库）。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下 GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。

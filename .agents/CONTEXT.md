# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-17(会话主题:**Q-144 AI 自测体系落地** · **侧栏 UI 精修首轮**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 完成;**Q-143 已所有者实机验收关行**;
  **Q-142 缩略图运行时仍待所有者实机复验**(ArcMD README 正文显示/打开卡顿/列表比例)。
- **Phase-8 进行中 · 功能方向已通过**(2026-12-17 所有者实机确认功能与方向通过;AI 自检 passed):
  侧栏「主页/资料库」分组 + 自研虚拟行(`ui.list` + `canvas`) + 主页简单页(欢迎区 + 最近打开) +
  资料库概览占位 + 分组↔右栏绑定与入口显隐 + 设置返回保留表面;离屏 `home`/`library-overview`。
  **布局与页面 UI 仍需精修,由所有者后续安排**(pages.md 相关行保持 L1,未代判 L2;不做未经安排的顺手精修)。
  **2026-12-17 首轮侧栏 UI 精修已落地(待所有者实机验收)**:主侧栏树行、底部「设置」入口与设置页左下
  「返回」统一到设置页左导航(cpui `sidebar_item`)标准——高亮左右各 14 / 内高 28 / 圆角 4 / 内边距 8、
  图标外框 18(字号+5,可见墨迹约 13.5,对齐 Winc 观感;cpui `icon.rs` 本地补丁把 ≤20px 图标描边封顶 1.25px,别随放大变粗)/ 间隔 4(图标槽左缘 22、文字左缘 44)、悬停前景 0.036 / 选中前景 0.072(亮暗一致),
  主侧栏取消额外滚动条槽(右侧 14 留白即槽);新增 `tests/sidebar_standard.rs` 亮暗像素/几何断言。
  **2026-12-17 目录树细化已落地(待所有者实机验收;映射已按所有者澄清)**:一级=顶部「资料库」分组
  (`ShoppingBag` + 图标/三角合并;点击状态机:未选中资料库时首次点击选中并切资料库概览、不展开,已在概览后
  再点切换展开/折叠;行尾常显独立 `icon_button` 加号=添加文件夹,带圆形悬停气泡+tooltip,点击不触发行点击;
  选中概览时顶栏隐藏添加文件夹图标),新启动默认主页+树全部折叠到一级分组(`Startup::LastWorkspace` 不展开;
  离屏 `fresh` 页),二级=资料库条目(同效+`Folder`,
  点击展开/折叠,展开后文件夹图标切 `FolderOpen`);一级/二级不缩进左对齐(x=22),三级起每级 +16;二级及
  更深目录展开箭头下 1px 淡蓝发丝竖线(亮 0.24/暗 0.34,槽中线左偏 1px,画在高亮之后不断线,父行段从高亮下边
  起不顶图标);
  展开/折叠行高与三角旋转动效(`ui.local` 按路径 Presence+分组 Presence、`ui.list` estimated 行高 +
  外层 overflow_hidden 裁剪);新增 `tests/sidebar_tree.rs` + model 折叠中行保留单测。
  **2026-12-17 分组交互/启动态修订已落地(待所有者实机验收)**:资料库分组头首次点击(非概览)=选中资料库+
  切资料库概览且不展开,已在概览时点击切换展开/折叠;概览时顶栏隐藏添加文件夹图标,分组行尾 `+` 为常显
  `icon_button`(圆形悬停气泡+悬停提示气泡,点击开选文件夹对话框,不触发行点击);新启动默认主页且树全部
  折叠到一级分组(`App::new` Home + library_expanded=false;`Startup::LastWorkspace` 不再展开);离屏新增
  `fresh` 自检页;`tests/layout.rs` 覆盖启动态/点击顺序/顶栏按钮数/行尾 `+`。
  **2026-12-17 设置「启动时打开」改为分组选项(待所有者实机验收)**:`Startup` 改为 `Home`(默认)/`Library`,
  旧配置 last_document/last_workspace/empty 迁移为主页;通用设置页用 `components::icon_select` 带图标下拉
  (主页 `Home` / 资料库 `ShoppingBag`,当前项打勾,后续新分组补一行);启动 Library 进资料库概览、树保持折叠;
  离屏 `fresh-library` + layout/config 测试。
  **三大块图标标准(顶栏 / 侧栏 / 菜单面板,`icon-system.md` §3.1)**:菜单面板(右键/卡片三点/顶栏更多)
  图标外框 18、描边 1.25,默认浅灰、悬停/聚焦/子菜单展开/选中到前景(危险 danger,勾选 accent);
  本地 cpui 补丁在 `ui/sidebar.rs`、`ui/icon.rs`(≤20px 描边封顶 1.25)、`ui/menu.rs`(菜单图标颜色/18 外框/
  子菜单箭头/`icon_lit`),换机需带;新增 `tests/menu_icons.rs` 亮暗悬停对比断言。
  **所有者裁决:只读模式、权限门禁、导出译文限制暂不生效,延后到知识库阶段**;主页收藏后续细调。
  ADR-0010 / 合同 / 设计稿 / research 17 已落位;阶段报告、50k 性能实测、键控/焦点/无障碍按精修安排取舍。
- **Q-144 AI 自测体系已落地**:standards/07 §6 自测义务 + §7 配方;`tests/common` 工具箱;
  离屏页亮暗冒烟矩阵(17 页);IME compose / 全局快捷键 / 文件对话框打桩用例;perf p95≤16.7ms 非零退出;
  `cargo xtask selfcheck [--perf] [--shots]` 一键自检(本机已跑通 `--perf --shots`)。
- 无失败门禁。

## 上轮完成了什么(3~5 条)

- 测试底座:standards/07 增补 §6/§7、根 AGENTS 挂接、`tests/common/mod.rs`(Fixture/open/wait_until/
  label/rgb_at/ink_pixels/count_rgb/PAGES)、`tests/smoke_pages.rs`、`tests/input_and_dialogs.rs`;
  `aimio_app::default_keymap()` 供离屏 Harness 补装快捷键表(坑见 P-031)。
- 自检执行:perf/perf_gallery 改 p95 预算超限退出 1;新增 `xtask/src/selfcheck.rs` + `.cargo/config.toml`
  的 `xtask` 别名(Git Bash 自动解析,避免 Windows WSL bash 占位)。
- 文档:roadmap Q-144 行 + 轻量决策日志、CHANGELOG、本卡、P-031。
- 调研结论(Gitee/Github 两套 cpui tools 一致):tools/ 四个上游自用目录不搬;自测核心继续用 cpui-test。

## 下一步(下会话从这里开工)

1. **UI 精修轮(进行中)**:首轮侧栏统一标准已落地待所有者实机验收;后续按所有者逐项反馈调主页/概览
   等布局与视觉并走 standards/10 所有者目测;行为改动按 standards/07 §6 补测。
   侧栏后续动视觉一律复用 `tokens::NAV_*` / `nav_fill` / `nav_icon_slot` 与 `components::nav_action_row`,
   别再加回 `row_fills` / `RADIUS_ITEM` 或 `.scrollbar_gutter()`(会挤窄树行高亮)。
2. Phase-8 W4 欠项:侧栏键盘/焦点/无障碍(用 `common` + `focused`/role 断言)、50k 侧栏性能场景、
   阶段报告 `docs/design/specs/phase-8/report.md`;Q-142 复验仍悬挂。
3. 后续分组/权限:知识库阶段一并启权限门禁/只读/导出限制;主页收藏、概览数据源、我的项目/其它仓库、
   自定义分组(另立 ADR/配置升版)。
4. 测试体系可选后续:存量测试逐步迁 `common`(不一次性重写);其余 cpui-test 能力按需补(剪贴板已覆盖、
   `motion(true)` 已有用例);金图 `assert_snapshot` 默认不启(需 ADR)。
5. 债务清点:`briefs/` 100、`tmp/` 超限(本地目录,非阻断);layout.rs 偶发 flake 备忘
   `translation_refills_translated_text` 全量并行偶发超时(未复现)。

## 未决问题

- Q-142 复验(见上)。
- Phase-8 布局/页面 UI 精修清单待所有者安排(功能方向通过);主页收藏形态;资料库概览数据源(延后)。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、`Switch` 硬切;滚轮滑行手感;
  阅读固定像素不随系统文本缩放。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **自测入口**:行为/UI 改动先看 standards/07 §6 义务与 §7 配方;`cargo xtask selfcheck [--perf] [--shots]`
  一键收口;新离屏页登记 `tests/common::PAGES` 自动进亮暗冒烟。
- **离屏快捷键**:`Harness::with(offscreen(...))` 不会装应用 keymap;走 `common::open` 或手动
  `harness.ctx.set_keymap(aimio_app::default_keymap())`(P-031)。
- **自检图**:`--shots` 输出到 `tmp/shots/selfcheck/`;金图门禁默认不启(standards/10 §5)。
- **Phase-8 侧栏**:`ui.list` 虚拟列表默认行高就是 `theme.row_height`(不要再 `.row_height(30)` 二次缩放);
  行用 `canvas(...).aria_role(TreeItem).aria_label(label)` 保测试/无障碍名称;滚动条槽用 `.scrollbar_gutter()`;
  右键菜单挂在行 canvas response 上(内层使用 `sidebar_row::menu_items`);资料库头点击区分:左侧
  本地 x≤20 走箭头折叠(只改 `library_expanded`),右侧 36px 走 `+` 添加文件夹,中部进概览。
- **离屏自检**:`offscreen("home"|"library-overview", ...)` 必须 `Startup::Empty` 防启动策略自动打开最近
  文档覆盖分组表面;`home` 的 `--path` 会塞一条 `config.recent` 样本。
- **右栏表面**:`App.active_surface()` 优先级 Settings > Home > LibraryOverview > LibraryContent;
  `open_document` 入口先 `enter_library_content()`;离 contents 切走必须 `transition::cancel_all` 防旧宫格
  淡出盖住新表面;`render_over` 只在 LibraryContent 调用。
- **设置页返回**:`open_settings()` 存 `settings_return`,侧栏底部设置/快捷键/返回都走
  `toggle_settings/close_settings`,别再直接写 `main_view = Document`。
- **权限/只读延后**:本轮不做门禁、不限制编辑/导出;别按旧设计稿 §2.6/§6.4 提前接只读。
- **配置 v7**:`FORMAT_VERSION = 7`;新增 `favorites`/分组配置等需另行设计是否升版。**改文案只改 `.ftl`**,
  改完跑 `cargo test -p aimio-i18n`。
- **缓存/体量/分层**:新缓存挂显式 App 状态;源文件 600 行上限(app.rs 已顶 600 行,加行前先腾位);
  设计稿 ≤500 行/篇、账本 ≤300 行/篇;cpui 只在 `aimio-app`;禁 tokio;HTTP 唯一 ureq;原文仅保存写回,
  导出有守卫。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。

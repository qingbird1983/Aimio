# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-17(会话主题:**Phase-8 首切片 · 分组侧栏 + 右栏强绑定 + 主页简单页**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 完成;**Q-143 已所有者实机验收关行**;
  **Q-142 缩略图运行时仍待所有者实机复验**(ArcMD README 正文显示/打开卡顿/列表比例)。
- **Phase-8 进行中 · 功能方向已通过**(2026-12-17 所有者实机确认功能与方向通过;AI 自检 passed):
  侧栏「主页/资料库」分组 + 自研虚拟行(`ui.list` + `canvas`) + 主页简单页(欢迎区 + 最近打开) +
  资料库概览占位 + 分组↔右栏绑定与入口显隐 + 设置返回保留表面;离屏 `home`/`library-overview`。
  **布局与页面 UI 仍需精修,由所有者后续安排**(pages.md 相关行保持 L1,未代判 L2;不做未经安排的顺手精修)。
  **所有者裁决:只读模式、权限门禁、导出译文限制暂不生效,延后到知识库阶段**;主页收藏后续细调。
  ADR-0010 / 合同 / 设计稿 / research 17 已落位;阶段报告、50k 性能实测、键控/焦点/无障碍按精修安排取舍。
- 无失败门禁。

## 上轮完成了什么(3~5 条)

- 侧栏分组化:新增 `workspace/section.rs`、`home.rs`、`library_overview.rs`、`workspace/sidebar/{mod,model,
  paint,tree}.rs`,删除旧 `workspace/sidebar_tree.rs` 的 cpui tree 侧栏用法;`sidebar_row.rs` 菜单渲染保留。
- 右栏绑定:`App` 增 `active_section / library_overview / library_expanded / settings_return` 与
  `ActiveSurface` 及 `enter_home / enter_library_overview / enter_library_content / open_settings /
  close_settings / toggle_settings`;`transition::cancel_all`;`title_bar` 入口按表面显隐。
- 主页简单页(欢迎区 + 最近打开最多 8 条、过滤不存在、点击切回资料库文档打开)、资料库概览占位、中英文案。
- 测试:模型单测 2 个 + layout 行为测试 4 个 + 全量既有测试绿;新增 home/library-overview 离屏页。
- 文档:ADR-0010 + ADR INDEX、合同/设计稿按实施口径更新、pages.md、architecture/02、CHANGELOG、roadmap。

## 下一步(下会话从这里开工)

1. **等所有者安排 UI 精修**参与的会话:功能方向已通过,不未经安排自行精修布局/页面视觉;若本轮就是精修轮,
   再按要求逐项调侧栏/主页/概览布局与视觉并走 standards/10 所有者目测。
2. 后续分组/权限:知识库(读写)阶段一并启用权限门禁 + 资料库只读 + 导出限制(设计稿 §2.6/§6.4);
   主页收藏细调;资料库概览统计/活跃度/最近打开;我的项目/其它仓库(另立 ADR);自定义分组(配置升版)。
3. Phase-8 收尾欠项:阶段报告 `docs/design/specs/phase-8/report.md`、50k 性能实测、侧栏键盘/焦点/无障碍
   (若精修轮不涉及可一并登记去向);Q-142 复验仍悬挂;债务清点(`briefs/` 100、`tmp/` 超限)。
4. layout.rs 偶发 flake 备忘:`translation_refills_translated_text` 全量并行偶发超时(未复现)。

## 未决问题

- Q-142 复验(见上)。
- Phase-8 布局/页面 UI 精修清单待所有者安排(功能方向通过);主页收藏形态;资料库概览数据源(延后)。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、`Switch` 硬切;滚轮滑行手感;
  阅读固定像素不随系统文本缩放。
- 门禁提醒(`check-size` 非阻断):`briefs/` 100、`tmp/` 202+,均属本地目录。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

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
- **缓存/体量/分层**:新缓存挂显式 App 状态;源文件 600 行上限;设计稿 ≤500 行/篇、账本 ≤300 行/篇;
  cpui 只在 `aimio-app`;禁 tokio;HTTP 唯一 ureq;原文仅保存写回,导出有守卫。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。

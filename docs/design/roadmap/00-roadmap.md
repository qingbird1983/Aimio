# 路线图：总览

- 状态：维护中（唯一进度看板）
- 日期：2026-12-27
- 关联：[ADR 索引](../adr/README.md) · [standards/08](../standards/08-ai-collaboration.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读：接手工作、领任务、查待办 / 轻量决策 / 活跃风险时——本表是唯一进度看板

## 看板规则（防流水账，2026-12-15 立规；2026-12-22 加强制限制）

1. **看板只回答两件事**：要实现什么 + 完成情况（结论 / 去向）。不记实现过程、文件或函数清单、
   参数与数值细节、命令输出、截图、逐项自测与验收复盘。
2. **流水账唯一去处**：`CHANGELOG.md`（用户可见进展）；过程交接在 `.agents/CONTEXT.md`；
   设计/实测证据在 `docs/design/specs/`（设计稿与阶段报告）与 git 历史。看板不复制它们。
3. **已完成项一句话**：保留日期与关键遗留去向；细节不复述。
4. **状态取值**：`未开始` / `进行中` / `✅ 完成(日期 + 一句结论)` /
   `❌ 未过验收(原因 + 去向)` / `⏳ 顺延(触发条件)` / `🚫 不做(理由)`。
5. **Backlog 按状态分类**：未实现 / 部分实现 / 顺延·阻塞 / 不做；每条只写「要做什么 + 现状/触发
   条件」；实现完成即移出 backlog（转任务看板一行结论或 CHANGELOG）。
6. **强制限制（2026-12-22）：严禁路线图总览记流水账**——本页任何表格/区块的状态格只允许
   「一句话目标 + 状态结论（+ 日期）+ 文档链接」；禁止写入实现过程、文件/函数清单、参数/数值/
   性能数据、测试条数、命令输出、截图、提交哈希、逐项自测与验收复盘。此类细节只能进
   `CHANGELOG.md`、设计稿、阶段报告、`.agents/CONTEXT.md` 或 git 历史。违反的新条目直接打回，
   下一轮开工先清理本页。

## 1. 任务看板

### 1.1 当前里程碑（`v0.1.2` / Unreleased）

**进行中**

| 范围 | 状态 / 一句话结论 |
|---|---|
| Q-231 侧栏交互改造（资料库展开/收叠只认小三角热区；展开后只列工作区名、点击进工作区详情页；详情页左栏隐藏主页/资料库、显示当前工作区文件树：根行不可折叠 + 根目录铺开 + 子目录可展开收叠） | 实现完成，待所有者实机验收（细节下一轮调）；[方案](../plans/q-231-library-chevron-and-workspace-detail-sidebar.md) |
| Q-232 左上导航按钮组（侧栏开关 / 主页 / 后退 / 前进；主页移出侧栏分区列表；后退/前进应用内页面历史；侧栏隐藏仍常显、设置页不显示） | 实现完成，待所有者实机验收（细节下一轮调）；[方案](../plans/q-232-topbar-nav-buttons-and-history.md) |

**已完成 / 已验收 · 近期（2026-12-21 ~ 29）**

| 范围 | 状态 / 一句话结论 |
|---|---|
| Q-230 修复审计 40 全部 12 条编号发现（图片缩略内存预算、typeset 缩放基准统一、update 无代理直连超时、JPEG EXIF 方向、CLI in-place 判定与段距参数、扩展名表漂移锁等护栏测试、已开放格式相对链接判定） | ✅ 2026-12-29 所有者验收通过，随 v0.1.2 发布；[调研 40](../research/40-ponytail-audit-2026-12-29.md) |
| v0.1.2 发布（版本 0.1.1→0.1.2；发布日志机制 `.github/release-notes/{tag}.md` 上线：存在时用作 Release body，按新增/修复/优化分节） | ✅ 2026-12-29 发布成功：main CI `52350886481` 全绿，tag `v0.1.2`（`f0b392f`）触发 Release `52353449424` 成功，[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)（正式版）资产 `aimio-0.1.2-setup.exe`（8,481,585 B，`sha256:e441e526…3c541`） |
| Phase-28 多格式内容查看（Q-227 格式模型与多格式浏览面 / Q-228 文本·代码只读查看器 / Q-229 图片只读查看器） | ✅ 2026-12-29 所有者验收通过，安装版已重建（0.1.1 未升）；[方案](../plans/phase-28-multi-format-viewing.md) / [设计稿](../specs/phase-28/00-multi-format-viewing.md) / [报告](../specs/phase-28/report.md) / [ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md) |
| Q-226 代码块与 Mermaid 卡片外观与交互统一（折叠 / 去底色 / 文案图标互换 / 去分隔线 / Mermaid chrome / 悬停焦点环 / Mermaid 源码同卡内联 / 横滚容器修正） | ✅ 2026-12-28 所有者验收通过，安装版已重建（0.1.1 未升）；[方案](../plans/q-226-code-block-mermaid-chrome.md) |
| Phase-27 外观 › 文档阅读偏好（Q-225-A 默认显示与字号/行距/段落间距档位；Q-225-B 文档/代码字体与代码默认规格） | ✅ 2026-12-28 验收通过，安装版已重建（0.1.1 未升）；[方案](../plans/phase-27-document-appearance-prefs.md) |
| 更新检测代理 403 修复与启动更新提示（检测短超时直连→失败回退代理；启动发现新版本 toast；下载仍走代理） | ✅ 2026-12-28 验收通过（暂不推送；安装版已重建 `dist\aimio-0.1.1-setup.exe` 8,440,380 B，0.1.1 未升）；[ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) / P-074 |
| Q-224 长函数清理（重扫勘误；6 个 ≥300 函数拆分、9 个贴顶文件外移、另拆 4 个余量；剩余 17 个 200~299 函数登记 §3.1 去向留后续 Q） | ✅ 2026-12-28 验收通过（无安装版；纯行为等价重构）；[方案](../plans/phase-26-quality-debt.md) |
| Q-223 测试并行恢复（转场快照槽线程本地化、真实后台等待判据、系统剪贴板进程锁、CI 默认并行） | ✅ 2026-12-28 验收通过（无安装版；2026-12-28 v0.1.1 main CI `52210815813` 已验证默认并行测试）；[方案](../plans/phase-26-quality-debt.md) |
| 宫格返回目录后重开同一文档预览白屏修复（离开文档页回收保留唯一活文档 `RichDoc`，只丢编辑会话） | ✅ 2026-12-28 验收通过，安装版已重建（0.1.0 未升） |
| Q-222 修复审计 39 全部发现（Must 1 安装 quit 丢子窗口未保存编辑守卫、CLI 写盘原子性/proxy 脱敏/in-place 旁路、bridge 转发失败误报与消费闸门+端到端测试、路径根匹配 key 口径、update tag 分支测试与文案、Nice 批量与未编号小项） | ✅ 2026-12-28 验收通过，安装版已重建（0.1.0 未升）；[调研 39](../research/39-ponytail-audit-2026-12-27.md) |
| Q-205-B CLI 主功能命令化（`aimio-core` 的 `edit` / `export` / `batch` 按注册表 `cli` 字段落地，默认只读、显式写盘、自描述同步） | ✅ 2026-12-27 所有者验收通过；CLI 不随 GUI 安装包分发；[方案](../plans/phase-25-action-registry.md) §7 |
| Q-206 T2 域命令（`workspace`/`translate`/`settings`）与 T3 GUI-bridge（`aimio.exe --bridge` 白名单转发、动作矩阵/CLI 命令表自动守卫） | ✅ 2026-12-27 所有者验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-25-action-registry.md) §8 |
| Q-205-A 动作注册表统一（`aimio-actions` 唯一真源、动作 id 连字符与旧配置兼容、补齐导出/块动作可录制项、T3 GUI-only 登记表） | ✅ 2026-12-27 所有者验收通过（按所有者要求暂不重建安装版）；[方案](../plans/phase-25-action-registry.md) |
| Q-221 正名 Aimio、关于页应用内更新接线、Windows CI 与 v0.1.0 测试版发布（GitHub Release prerelease；资产带 sha256 digest） | ✅ 2026-12-27 完成并发布：[Release v0.1.0](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0)；[ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) |
| Q-220 交互与视觉反馈修复（悬停气泡收口到图标按钮/特殊说明；所见即所得光标按落点字号自适应高度、源码光标/文字居中与测量修正；菜单高亮居中与下拉/列表/目录游走补齐；侧栏开关图标 16×14；根视图显示菜单隐藏文件夹优先/仅此文件夹） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/q-220-ui-interaction-polish.md) |
| Q-219 修复审计 38 全部发现（编辑页折叠块与查找高亮每帧路径优化、`modified_since` 拒绝正例、`DocumentColors` 零读清理与 5 个死导出删除、路径归一/`same_path` 单一实现、`folder_accessed` 封顶、update `.part` 清扫、bg_pool panic 留痕、`workspace_root_for*` 骨架合并；另带掉右键菜单与列表时间文本每帧分配） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[调研 38](../research/38-ponytail-audit-2026-12-27.md) |
| Q-218 修复审计 37 可删/可简化项（删留档原型与 3 个直接依赖 / `ui/motion` 收口 / `path_norm` 下沉 `aimio-workspace::path` / 死字段与测试门面清理；实测代码 -3,000 行） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[调研 37](../research/37-ponytail-audit-2026-12-27.md) |
| Q-204-K 组件阶梯逐项评估与原生控件无障碍名称收口（G-02/G-03/G-04 原生经 theme 达标、G-06 补齐空文本原生开关/下拉 `aria_label` + 语句级守卫、原生开关焦点像素断言、SideSheet 评估无使用场景不建） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-component-ladder.md) |
| Q-204-J 侧栏文件树选中高亮平滑游走（共享块内容坐标跨行滑、每行只画相交段、分组头即时） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-glide-sidebar-row.md) |
| Q-204-I 编辑器光标平滑游走（富文本与源码编辑光标 x/y 接 `motion::glide`；IME/预编辑保持即时、选区矩形不接） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-glide-editor-caret.md) |
| Q-204-H 高亮游走接入（设置页左导航与快速打开弹层选中行接 `motion::glide`） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-glide-navigation-rows.md) |
| Q-204-G 高亮游走接入（下拉弹层选中块与菜单面板活动行接 `motion::glide`） | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-glide-highlight.md) |
| Q-204-F 列表时间列截断全文 + 自绘控件 aria 标签守卫 | ✅ 2026-12-27 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-aria-time-tooltips.md) |
| Q-204-D 截断文本完整信息通道（33 处截断文本挂全文 tooltip + `truncated_text_keeps_full_tooltip` 守卫） | ✅ 2026-12-27 验收通过（所有者要求暂不重建安装版，0.1.0 未升）；[方案](../plans/phase-24-q204-truncation-tooltip-guard.md) |
| Q-204-C 颜色 token 守卫（三处裸色收口到 token/主题 owner + `ui_colors_come_from_tokens` 守卫） | ✅ 2026-12-26 验收通过（所有者要求暂不重建安装版，0.1.0 未升）；[方案](../plans/phase-24-q204-color-token-guard.md) |
| Q-204-B 动效出口收口（白名单手写 `animate_with` 迁入 `ui::motion`；守卫白名单收紧为出口自身） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-motion-outlet.md) |
| Q-204-A 面板进出动效统一（菜单面板 / 弹层列表 / 选区工具栏含本体 / 图片灯箱接 `motion::panel`；opacity + 4px 滑入、遮罩淡入、关闭先播后清、`reduce_motion` 直显） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-24-q204-panel-motion.md) |
| Q-201-B 查找替换条迁统一锚定浮层（富编辑 + 源码；贴编辑区右上角 / 外点 Esc 关闭回焦 / 无结果计数） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/q-201-unified-overlay-host.md) |
| Q-201-A 锚定输入浮层宿主与链接/Callout/代码语言迁移（编辑辅助面板不占正文流；Callout 预设下拉） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/q-201-unified-overlay-host.md) |
| Phase-23 页面边界与预览唯一基准（单一活文档 / 预览几何基准 / 编辑·译文·分栏只叠层） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；[方案](../plans/phase-23-page-boundary-and-preview-baseline.md) / [设计稿 00](../specs/phase-23/00-unified-preview-baseline.md) / [ADR-0023](../adr/ADR-0023-single-live-document-preview-baseline.md) |
| 分栏左右滚动跟随修复（回声抑制 / 同帧跟随） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升） |
| Q-217 修复审计 36 全部发现（排版崩溃 / 多窗口会话 / 侧栏目录 / HTML 实体编辑 / 导出保护 / 本地链接等） | ✅ 2026-12-26 验收通过，安装版已重建；[调研 36](../research/36-ponytail-audit-2026-12-26.md) |
| Phase-22 编辑器媒体块交互（公式 / 图表 / 图片 / 徽标 / 源码卡 / 表格与链接交互；统一媒体域） | ✅ 2026-12-26 验收通过，安装版已重建（0.1.0 未升）；ArcMD Block 4+ 示例按案例顺延；[方案](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md) |
| Q-215 修复审计 35 编号发现 + 顺手项（译文缓存清理 / 域口径 / 目录快照失效 / 宫格空文件夹卡 / 加载态与草稿覆盖） | ✅ 2026-12-25 验收通过，安装版已重建；[调研 35](../research/35-ponytail-audit-2026-12-25.md) |
| Q-216 宫格文件夹卡「N 项」改为当前层直接支持格式文件数 | ✅ 2026-12-25 验收通过，安装版已重建 |
| Q-214 缩略图首页余量/块边界与远程徽标加载 | ✅ 2026-12-25 验收通过，安装版已重建；[方案](../plans/q-214-thumb-preview-margin-and-remote-badges.md) |
| Q-213 列表/侧栏缓存映射与文件属性图标 | ✅ 2026-12-25 验收通过，安装版已重建；[方案](../plans/q-213-cache-mapped-list-and-tree.md) |
| Q-211 长文档打开的交互优先与渐进加载（预览/双栏/源码/编辑统一） | ✅ 2026-12-25 验收通过，安装版已重建；[方案](../plans/q-211-long-document-progressive-load.md) / [规范 12](../standards/12-interaction-first.md) |
| Q-212 宫格改宽缩略图冻结缩放 | ✅ 2026-12-24 验收通过，安装版已重建；[规范 12](../standards/12-interaction-first.md) |
| Phase-21 数据目录分类与清理 / 工作区移除级联 / 分层目录缓存 / 宫格进目录卡顿 | ✅ 2026-12-24 验收通过，安装版已重建；[方案](../plans/phase-21-cache-layout-and-workspace-tree.md) / [规范 12](../standards/12-interaction-first.md) |
| Q-204 统一标准体系与动效库补齐（组件/状态/面板/颜色/悬停/动效/文字/布局/图标/动作） | ✅ 2026-12-24 验收通过；面板/高亮/光标接线与 CLI 主命令仍见 §3；[组件标准](../ui/component-standards.md) / [动效标准](../ui/motion-standards.md) / [动作标准](../ui/action-standards.md) |
| Q-202 / Q-203 输入框标准 + 全局焦点环统一与组件选型标准（含面包屑、设置页下拉对齐修订） | ✅ 2026-12-24 验收通过；[组件标准](../ui/component-standards.md) / [ADR-0022](../adr/ADR-0022-ui-component-ladder-and-focus-ring.md) |
| Phase-20 编辑器强化（输入手感 / 容器与定义编辑 / 块级重排） | ✅ 2026-12-24 验收通过，安装版已重建；拖拽动效顺延 §3；[方案](../plans/phase-20-editor-strengthening.md) / [设计稿](../specs/phase-20/00-editor-strengthening.md) / [报告](../specs/phase-20/report.md) |
| Q-198 ~ Q-200 基础编辑闭环（转换回退 / 配对退出 / 编辑↔阅读同源 / 新建草稿自动编辑） | ✅ 2026-12-24 验收通过，安装版已重建；[调研 33](../research/33-ponytail-audit-2026-12-24.md) |
| Q-194 ~ Q-196 宫格即时布局 + 目录栏精修 + 图片扁平化与 SVG 完整解码 | ✅ 2026-12-23 验收通过，安装版已重建；[ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](../research/31-svg-rendering-gap.md) |
| Phase-18 纯后端内核下沉 + 核心 CLI 化 / Agent 铺垫 | ✅ 2026-12-23 验收通过，安装版已重建；[方案](../plans/phase-18-backend-core-portability.md) / [报告](../specs/phase-18/report.md) / [ADR-0019](../adr/ADR-0019-backend-core-portability.md) / [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) |
| Phase-17 主页重设计与快速打开 | ✅ 2026-12-23 验收通过，安装版已重建；[方案](../plans/phase-17-home-and-quick-open.md) / [设计稿 00](../specs/phase-17/00-home.md) / [设计稿 01](../specs/phase-17/01-quick-open.md) / [报告](../specs/phase-17/report.md) |
| Phase-8 侧栏分组与右栏强绑定（含 Q-186~Q-188 资料库根视图与侧栏定位） | ✅ 2026-12-23 验收通过；[方案](../plans/phase-8-sidebar-sections.md) / [设计稿](../specs/phase-8/00-sidebar-sections.md) / [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md) / [ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) / [设计稿 01](../specs/phase-8/01-library-roots-and-reveal.md) |
| 迁移期门面 crate 退役删除 | ✅ 2026-12-23 完成，调用方统一改用 `aimio-markdown` |
| Q-189 设置页进出场动效与导航宽度快照 | ✅ 2026-12-23 验收通过；[方案](../plans/q-189-settings-motion-and-nav-width.md) |
| Phase-16 宫格 / 列表视图与排序 | ✅ 2026-12-22 验收通过；[方案](../plans/phase-16-gallery-list-view.md) / [设计稿](../specs/phase-16/00-gallery-list-view.md) / [报告](../specs/phase-16/report.md) |
| Phase-15 后端域下沉 P2~P4（ADR-0016 收口） | ✅ 2026-12-22 验收通过；[方案](../plans/phase-15-backend-remaining.md) / [报告](../specs/phase-15/report.md) |
| Phase-14 后端域下沉 P1 `aimio-workspace` | ✅ 2026-12-22 验收通过；[方案](../plans/phase-14-workspace-backend.md) / [报告](../specs/phase-14/report.md) |
| Phase-13 统一基座上的编辑页体验回归（Q-172~Q-179）；Q-178 图片类编辑顺延 §3 | ✅ 2026-12-22 验收通过，安装版已重建；[方案](../plans/phase-13-editor-experience-restore.md) / [设计稿 00](../specs/phase-13/00-editor-experience.md) / [设计稿 01](../specs/phase-13/01-attribute-block-editing.md) / [报告](../specs/phase-13/report.md) |
| Q-185 修复审计 28 | ✅ 2026-12-22 验收通过；[调研 28](../research/28-ponytail-audit-2026-12-22.md) |
| Phase-12 统一 Markdown 排版基座 | ✅ 2026-12-21 验收通过；[分层设计](../specs/phase-12/01-md-backend-layering.md) / [M4c 报告](../specs/phase-12/m4c-report.md) / [M4d 报告](../specs/phase-12/m4d-report.md) |
| Q-166 ~ Q-171（宫格内存归还 / 布局过渡阻尼 / 窗口控制悬停 / 窗口缩放内存 / cpui 0.4.3 升级 / 修复审计 27） | ✅ 2026-12-21 验收通过；[调研 26](../research/26-cpui-0.4.3-upgrade-evaluation.md) / [调研 27](../research/27-ponytail-audit-2026-12-21.md) |

**已完成 · 更早归档（2026-12-12 ~ 20；逐项详情见 CHANGELOG 与对应阶段报告/调研）**

| 时间 | 已完成 |
|---|---|
| 2026-12-17 ~ 20 | Phase-9~11（自研源码编辑器 / 所见即所得编辑器及完善）；Q-154~Q-165（图片按显示尺寸解码与缩略图按需加载、首个可安装版本与外部打开、设置显示与格式筛选、顶栏清理、模型目录懒加载、审计 20/23/25 修复、cpui 0.4.0 升级与官方优先对齐、图片/徽标识别与圆角） |
| 2026-12-15 ~ 17 | Phase-1~7（UI 精修 / 动效标准库与布局过渡 / Markdown 能力升级 / 阅读布局与滚动 / i18n 与主题对齐 / 阅读体验精修 / 宫格矢量缩略图）；Q-118~Q-153 早期 Q 批次（审计 13/15/16/18 修复、渲染/交互/缩略图/页面转场、Mermaid 圆角、脚注/任务/高亮） |
| 2026-12-12 ~ 15 | 治理 T2 对齐与 M0~M6 基础版（初版 UI 未过验收，由 Phase-1 重做接替）；Q-079~Q-114 早期 Q 批次（宫格精修、审计 08/10 修复、交互细节、i18n/API 债务） |

### 1.2 已发布里程碑摘要

- **v0.1.2（2026-12-29）**：自 v0.1.1 以来累计交付（Phase-27 文档阅读偏好与字体切换、Q-226 代码块与 Mermaid 卡片统一、Phase-28 多格式内容查看、更新检测 403 修复与启动更新提示、Q-230 审计 40 修复 + CLI 小能力；workspace/exe 版本 0.1.2）；发布日志机制上线（`.github/release-notes/{tag}.md`，新增/修复/优化分节，所有者要求）；main CI `52350886481` 全绿，tag `v0.1.2`（`f0b392f`）触发 release run `52353449424` 成功：[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)（正式版，body 为手写发布日志）资产 `aimio-0.1.2-setup.exe`（8,481,585 B，`sha256:e441e526…3c541`）。
- **v0.1.1（2026-12-28）**：自 v0.1.0 以来累计交付整合发布（Q-205-A/B、Q-206、Q-222、同文档重开修复、Q-223、Q-224；workspace/exe 版本 0.1.1）；main CI `52210815813` 全绿（默认并行 test 首验 Q-223），tag `v0.1.1`（`df7ecae`→`7a67e3d`）触发 release run `52212161375` 成功：[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)（正式版，非 prerelease）资产 `aimio-0.1.1-setup.exe`（8,424,027 B，`sha256:ad0dd383…ba580d2e`）。
- **v0.1.0 测试版（2026-12-27）**：正名为 Aimio，应用内更新接线（发布列表接口兼容 prerelease）；CI 全绿后 tag `v0.1.0` 触发发布，[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0)（prerelease，标题「Aimio v0.1.0 测试版」）资产 `aimio-0.1.0-setup.exe`（8,414,377 B，`sha256:5226d694…95480`）。

## 2. 工作单元：双轨（判定标准，详见 [standards/08 §2](../standards/08-ai-collaboration.md)）

**判定**：满足任一 → 必须 **Phase**（架构级变更 / 高风险 / 新依赖引入 / 跨阶段影响）；其余所有者
指派任务 → 默认 **Q**。

### 2.1 Phase 轨（重流程）

1. **文档定稿**：phase 合同（`plans/phase-N-短主题.md`）与设计稿（`specs/`）定稿；满足 ADR 门槛
   的取舍写 ADR（[adr/README.md](../adr/README.md)）。
2. **实现**：遵守 `standards/02`、`05`、`06` 与「产品流程先行」（[standards/08 §3](../standards/08-ai-collaboration.md)）。
3. **验收**：逐条执行验收场景，结果写入《阶段进度报告》（`specs/phase-N/report.md`）；UI 交付过
   [standards/10](../standards/10-ui-delivery.md) 走查。
4. **收尾**：进度报告（含体量核对与 [standards/09](../standards/09-standards-review.md) 规范复查）→
   更新本看板 → CHANGELOG 里程碑条目 → tag（须授权）。

### 2.2 Q 轨（快迭代，轻流程）

- **建单**：在 §1.1 建行即任务单（一句话目标 + 交付形态 + 自验方式）；设计有变更先改文档再改码。
- **结单**：状态格只写「✅ 日期（一句结论 / 遗留去向）」，不复述过程；验收后移入已完成表；
  收获进 CHANGELOG，教训进 pitfalls。
- **每轮开工步骤 0 = 债务清点**：过一遍 §3 Backlog + CONTEXT 未决 + 上轮移交，逐条裁决本轮收或移交去向。
- **收尾**：重写 CONTEXT、沉淀 pitfalls/skills、跑 `bash scripts/check-size` 与 `bash scripts/check-secrets`。

## 3. Backlog（现役待办唯一通道；按实现状态分类，升格架构级立项先写 ADR）

> 只保留尚未实现的条目。**暂缓 ≠ 否决**：所有者说"以后再说"记 `⏳ 顺延`（附触发条件）；
> 仅明确否决才记 `🚫 不做`（附理由）。完成即移出本表。

### 3.1 未实现（待办）

| 领域 | 条目（要做什么） | 现状 / 触发条件 |
|---|---|---|
| 编辑器 | **roundtrip 长尾：特定编辑态后「空行 + 缩进子列表」导出↔重导入失真** | Q-171 fuzz 探测器发现；触发条件：parse 列表续块规则对齐 CommonMark 内容列时一并立项（动解析核心，须先设计） |
| 排版 | **行内公式段落 CJK Tok 合并与全角挤压对齐**（审计 27·18） | 审计修法与折行机制冲突；需定「合并测量 + 保断点」或「预览 wrap 对齐」方案后再做 |
| 宫格 | 卡片拖拽、40+ 卡压测 | 未实现 |
| 宫格 | 表格视图、图片瀑布流视图 | Phase-16 明确不做；多格式/查看器落地或所有者要求时再评 |
| 宫格 | 手动排序（拖拽排序） | 依赖卡片拖拽能力；当前不做 |
| 宫格 | 类型排序 | 当前仅 `.md` 无意义；多格式开放后再做 |
| 宫格 | 列表列显隐 | Phase-16 固定四列；有需要再加 |
| 宫格 | 语言代码固定卡片样式（按文件后缀识别品牌卡） | 未实现；所有者备注后期做（当前未开放其他格式显示）；先复用 Phase-7 占位卡结构 |
| 视图 | **PDF 内容查看** | 未实现；Phase-28 首轮仅文本类 + 图片类（[ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)）；下一轮独立评估系统 PDF 渲染器与依赖（Winc/plinth 参照：`Windows.Data.Pdf` 需引入 `windows` 依赖） |
| 宫格 | **我的项目 / 其它仓库分组**（仓库简介 / Git / 代码） | 未开始；Phase-8 仅预留分组与表面插槽；届时另立 ADR |
| 视图 | **知识库分组** | 未开始；落地时一并启用权限门禁与资料库只读 |
| 视图 | **用户自定义分组** | 未开始；需先定分组定义/顺序/配置迁移，另出设计稿 |
| 视图 | **主页收藏**（收藏列表 + 入口） | 未开始；Phase-17 主页重设计已预留「收藏」分组位置，数据模型与入口待另立项（[设计稿 00](../specs/phase-17/00-home.md) §7） |
| 视图 | **资料库统计/活跃度内容**（统计/活跃度/最近打开/阅读翻译统计） | 未实现；原概览占位已由资料库根视图取代，统计类内容去向随本条另行设计；须先定数据源/持久化/隐私边界 |
| 图片 | **非本地/动图 lightbox 高清补解码** | 未实现：lightbox 高清只对本地路径位图生效；远程/data URL/GIF 放大可能发虚 |
| 权限 | **两仓库类分组的权限与 Git 管理** | 未开始；Phase-8 仅预留权限扩展位，不预埋 Git 能力 |
| 治理 | i18n 宏级 CI 消费检查（未消费 key 自动发现） | 未实现；先于远端 CI 评估静态检查方案 |
| 路径 | **工作区根路径别名统一（Windows 8.3 短名 / 旧配置短名）** | `gallery::open` 已有 canonicalize 兜底（`workspace_root_for_original`）；`add_workspace`/启动配置仍保留输入写法，其它入口出现长短名失配时再统一规范 |
| 代码卫生 | **Q-224 已验收（2026-12-28）**：重扫勘误——非测试 fn≥200 行 27 个（≥300 行 7 个，最大 `tex/table.rs lookup` 488 保留既有查表豁免）、文件 ≥590 行 9 个（最高 600）；6 个 ≥300 函数已拆、9 个贴顶文件已外移（均明显低于 600）、余量另拆 4 个。**遗留去向**：剩余 17 个 200~299 函数（`quick_open::render` 290、`typeset/cache::layout` 287、`sidebar/tree::render` 283、`cli/schema/output_schema` 271、`menu_system_render::render_open` 268、`cli/edit::apply_op` 267、`boot_offscreen::offscreen` 251、`gallery::render` 242、`settings_editor::render` 237、`more_menu::render` 221、`gallery/card::card_view` 217、`richtext/render::render` 214、`app_init::new` 209、`tex/layout/accent::accent` 203、`cli/schema/input_schema` 203、`math_inline_source::collect_atom` 200、`diagram/sequence::layout_sequence` 200）留后续 Q 按「一个函数一提」分批清理（细节见[调研 33](../research/33-ponytail-audit-2026-12-24.md) 与 [Phase-26 方案](../plans/phase-26-quality-debt.md)） |
| 编辑器 | **Q-204 统一标准后续项（余项，已全部验收闭环）**：菜单/下拉/三点/右键菜单面板高亮游走、高亮/光标接 `motion::glide`、组件阶梯逐项评估（设置页原生控件/弹层按钮）；SideSheet 评估无使用场景不建 | 标准已立（[组件标准](../ui/component-standards.md) / [动效标准](../ui/motion-standards.md)）；面板进出统一 Q-204-A 已于 2026-12-26 验收（见 §1；[方案](../plans/phase-24-q204-panel-motion.md)）；白名单手写迁移 Q-204-B 已于 2026-12-26 验收（见 §1；[方案](../plans/phase-24-q204-motion-outlet.md)）；颜色 token 守卫 Q-204-C 已于 2026-12-26 验收（见 §1；[方案](../plans/phase-24-q204-color-token-guard.md)）；截断 tooltip 守卫 Q-204-D 已于 2026-12-27 验收（见 §1；[方案](../plans/phase-24-q204-truncation-tooltip-guard.md)）；余项 Q-204-F~K 已于 2026-12-27 全部验收（见 §1；安装版已重建、0.1.0 未升）：F 列表时间列截断全文与 aria 标签守卫（[方案](../plans/phase-24-q204-aria-time-tooltips.md)）、G 下拉弹层与菜单面板高亮游走（[方案](../plans/phase-24-q204-glide-highlight.md)）、H 设置页左导航与快速打开弹层选中块高亮游走（[方案](../plans/phase-24-q204-glide-navigation-rows.md)）、I 编辑器光标平滑游走（[方案](../plans/phase-24-q204-glide-editor-caret.md)）、J 侧栏文件树选中高亮游走（[方案](../plans/phase-24-q204-glide-sidebar-row.md)）、K 组件阶梯逐项评估与原生控件无障碍名称收口（[方案](../plans/phase-24-q204-component-ladder.md)）；SideSheet 评估无使用场景不建、G-03/G-04 尺寸/状态回归测试留测试债务；统一浮层宿主 G-01 维持只收锚定输入浮层（2026-12-26 评估不并入菜单/下拉/模态） |
| 清理 | Phase-1 §10 卸载式清理核验（安装/卸载残留） | 未验证：安装版已落地（Q-155），待安排实机卸载/重装核验 |
| UI | **cpui 官方语法对齐（报告 32 / Q-197）** | 基础原子层严格官方语法；复杂组件保持自研但按 `widgets.md` 自定义组件写法重写，视觉尽量不变；清单见 [Q-197](../plans/q-197-cpui-syntax-compliance.md)；先做侧栏文件树样板（B1）待所有者目测 |

### 3.2 部分实现（已有基础，缺后续）

| 领域 | 条目（要做什么） | 现状 / 缺口 |
|---|---|---|
| 宫格 | 缩略缓存状态机/预取线程去 App 字段（`ThumbStore`/`PrefetchState`） | Phase-15 P4 已下沉卡片装配/预算/规划/缩放；渲染会话与预取线程仍持 `App`/`RichDoc`/`LayoutCache` 句柄，后续再拆 |
| 宫格 | 快照管线精修（预取策略 / 多页快照 / 缩放过场动效） | 初版已交付（首屏单页 + 哈希缓存）；精修未做 |
| 宫格 | 转场三向一致（Switch 硬切） | Enter/Exit 有离屏快照；树行 press 不可达，Switch 降级硬切 |
| 性能 | 窗口化滚动锚定 | 折行宽度已固定并消除高度回填振荡；剩余：离屏块估算对 HTML/表格/图片粗估，编辑/跳转时的锚定未做 |

### 3.3 顺延 / 阻塞

| 领域 | 条目（要做什么） | 触发条件 / 说明 |
|---|---|---|
| 编辑器 | **图片编辑表单（alt/url）** | ⏳ 另开版：所有者 2026-12-22 决定暂全部跳过、按单独要求实现；Phase-22 已完成图片/徽标/表格图的展示、源码与链接交互，表单编辑仍待另开版（[设计稿 01 §3.4](../specs/phase-13/01-attribute-block-editing.md) 草案仅参考） |
| 编辑器 | 所见即所得高阶交互：多选块、属性面板 | ⏳ 顺延：Phase-11 范围外（2026-12-19 所有者确认）；块手柄/拖拽排序已纳入 Phase-20，多选与属性面板实际需要时再立项 |
| 编辑器 | 块拖拽动效（被拖块跟随指针的浮卡、落位让位/弹簧动画） | ⏳ 顺延：Phase-20 M4 验收通过时所有者确认「后期再加」；当前拖拽只显示落点指示线 + 边缘自动滚动（[设计稿 §6](../specs/phase-20/00-editor-strengthening.md)） |
| 编辑器 | 表格增强：合并单元格、列宽拖拽写回、底色、表格区域粘贴铺开 | ⏳ 顺延：GFM 无法表达，需先定非 GFM 表现法并写 ADR |
| 编辑器 | 系统富 HTML 剪贴板双向（复制/粘贴富文本） | ⏳ 顺延：cpui 只暴露纯文本剪贴板，需平台层或上游能力；Markdown/TSV 文本层闭环已完成 |
| 编辑器 | 所见即所得内容增强：图片宽度拖拽缩放与独立题注、HTML 块样式预览、编辑页远程图加载/GIF 播放 | ⏳ 顺延：Phase-11 范围外（2026-12-19 所有者确认）；其余与图片类编辑另开版同区，届时再评 |
| 编辑器 | 1MB 编辑页性能优化：块级增量 `rebuild`、导入复用后台 `source_doc`、每帧 O(n) 布局/表格扫描 | ⏳ 顺延：可打开/可滚动已达标；常编辑大文档时再做 |
| 设置 | 模型配置 / 添加模型商面板大尺寸重构 | ⏳ 顺延：所有者 2026-12-18 裁决暂不重构；有需要再立项，备选见 [Q-161 方案](../plans/q-161-cpui-official-alignment.md) §3 |
| 编辑器 | 源码编辑器增强：列表/引用续行、自动配对、查找增强（正则/大小写/全词/计数）、软折行开关 | ⏳ 顺延：2026-12-18 Phase-9 grilling 所有者未选；实际需要时再立项 |
| 编辑器 | 超 1MB 大文件输入帧耗优化（layout 增量重排） | ⏳ 顺延：Phase-9 输入帧耗实测达标；文档常超 1MB 且连续输入时再做 |
| 视图 | 每个工作区独立的滚动容器 | ⏳ 顺延：工作区多到一棵树滚动不够用时实现 |
| 权限 | 分组权限能力集与资料库只读模式（含导出译文限制） | ⏳ 顺延：所有者 2026-12-17 决定只读暂不生效、导出译文不限制，等知识库阶段一起落地；设计见 [Q-156 方案 §6](../plans/q-156-section-display-filter.md) |
| 视图 | 源码页滚动条贴页边 | ⏳ 顺延：cpui TextInput 没有内部 padding 接口；需上游支持或自绘编辑器（Phase-4 W2 结论） |
| 阅读 | 正文滚轮滑行手感（更长惯性/滑行） | ⏳ 顺延：应用层 offset 已连续；cpui 内置 wheel glide 无惯性尾，需上游可调或自绘滚动（Phase-4 实机反馈） |
| 渲染 | 嵌套有序列表第二层起字母编号 | ⏳ 顺延：需要对齐原版 gpui-kit 行为时再评估（当前保留数字编号） |
| 动效 | 读取 Windows 系统「减少动画」偏好（`SPI_GETCLIENTAREAANIMATION`） | ⏳ 顺延：应用内 `reduce_motion` 开关已验收，触发后再评估系统偏好 |
| 渲染 | Mermaid 其余图类型（gantt / mindmap / journey / timeline / gitGraph 等） | ⏳ 顺延：当前超出范围回退源码；实际文档出现时再评 |
| 渲染 | 表格复制 Markdown 源格式 | ⏳ 顺延：Phase-6 只做 TSV（所有者 Q4 未选源码格式） |
| 渲染 | 代码块交通灯与高度控件 | ⏳ 顺延：折叠已由 Q-226 承接（见 §1）；交通灯与高度拖拽仍为 ArcMD 编辑态能力，需要时再评 |
| 排版 | 阅读偏好扩展（整页缩放 / 纸张预设 / `style.json` 自定义热加载 / 列宽连续滑杆） | ⏳ 顺延：Phase-6 只做正文字号/行距滑杆与窄档 680 列宽；字体族切换（文档/代码字体）由 Phase-27 承接（见 §1） |
| 工作区 | 外部目录变化实时监听（`ReadDirectoryChangesW` / 窗口聚焦节流重扫） | ⏳ 顺延：分层目录节点按需读取，外部改动由手动重扫/快速打开按需全量扫描兜底；触发：需要即时感知外部改动 |

### 3.4 不做（明确排除）

| 领域 | 条目 | 理由 |
|---|---|---|
| 性能 | 原版 GPUI FPS HUD 不复刻 | cpui 无 frame trace，应用层只能测帧间隔；性能改用离屏基准 + 预览窗口化（所有者 2026-12-13 判定） |
| 缓存 | Q-076 旧缓存布局迁移 | 无发布版本与中间形态用户数据；历史散落文件由清理兼容（2026-12-13 决策） |

### 3.5 已知限制 / 外部约束（非本仓待办）

- cpui `ui.image` 在转场首帧不渲染（框架行为，等 cpui 升级窗口）；目录面板停靠布局需窗口宽 ≥1660；
  `models.dev` 首次无缓存为空（设计：不自动联网，设置页手动更新）。
- 本地工作区卫生：`briefs/` 超软上限由所有者管理；`tmp/` 为本地临时产物（截图/日志/样本），
  按需清理、不入库；安装版构建后清理仓库 `target/` 构建缓存（下次构建重新拉取/编译）。

## 4. 轻量决策日志（仅保留现行有效、未够 ADR 门槛的小决策）

> 架构级 / 难逆转决策统一在 **[ADR 索引](../adr/README.md)** 维护；早已落地的阶段范围细节在设计稿与
> CHANGELOG，不在本表复述。

| 日期 | 决策 | 理由 |
|---|---|---|
| 2026-12-29 | **Q-232 左上导航按钮组**（所有者要求，[方案](../plans/q-232-topbar-nav-buttons-and-history.md)）：侧栏顶部左上固定排布改为 侧栏开关 / 主页 / 后退 / 前进；主页从侧栏分区列表移出；后退/前进为应用内页面历史（瞬态、不持久化，未保存确认挂起时延后推进游标）；导航按钮常显（设置页不显示，设置页不入历史）；三个新动作登记 `aimio-actions`（默认未绑定、可录制） | 所有者 2026-12-29 要求（设置页不显示）；页面历史依赖窗口导航状态，归 `aimio-app` UI 瞬态（ADR-0016）；主页/后退/前进属用户可执行动作，按 action-standards 注册并接入全局分发 |
| 2026-12-29 | **Q-231 侧栏交互改造**（所有者两条要求，[方案](../plans/q-231-library-chevron-and-workspace-detail-sidebar.md)）：资料库展开/收叠只认首列小三角热区，点行本体只进资料库根视图；资料库展开后只列工作区名（文件树移除），点工作区名进详情页（同宫格卡片点击逻辑）；进入详情页时左栏切当前工作区文件树（隐藏主页/资料库、根行不可折叠、根目录铺开、子目录可展开收叠），回根视图/切主页/跨工作区时退出；未决细节下一轮调 | 所有者 2026-12-29 要求（含补充：展开后仅工作区名、点击进详情）先按此设计改造、细节下一轮再调；`workspace_detail` 为 UI 瞬态不落配置，行模型纯逻辑归 `aimio-workspace::sidebar`（ADR-0016） |
| 2026-12-28 | **Phase-28 多格式内容查看立项**（所有者五项按推荐确认，[方案](../plans/phase-28-multi-format-viewing.md) / [设计稿](../specs/phase-28/00-multi-format-viewing.md) / [ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)）：首轮开放文本类（.txt/.text/.log/.rst/.adoc/.org 与常见代码/配置/数据扩展名）+ 图片类（png/jpg/jpeg/webp/gif/svg），PDF 拆下一轮；文本/代码只读查看器（复用源码编辑器只读视图与高亮）；图片卡显示缩略图、文本/代码用类型占位卡；新格式默认不勾选（全新与旧配置均只默认 .md）；设置 › 显示升为按钮 + 弹窗按文档类/代码类/图片类勾选；格式按类别建模（配置值 md/txt/code/image） | 所有者 2026-12-28 选定方向并五项确认；Q-156 预留的多格式与弹窗分类列表触发条件已到达；只读查看不扩大写回边界、零新依赖；PDF 需系统渲染器与依赖决策另评 |
| 2026-12-28 | **Phase-27 外观 › 文档阅读偏好**（所有者 grilling 定稿，[方案](../plans/phase-27-document-appearance-prefs.md)）：文档默认显示增「编辑」（所见即所得）且默认改「预览」；字号档位 小13/标准15/大17/特大19（默认标准15，缩放基准改 `z = 字号/15`）；行距 紧凑1.2/标准1.4/宽松1.6（默认标准1.4）；新增段落间距 紧凑4/标准8/宽松12（默认标准8=现状）；三项均可切「自定义」，点自定义不改值、下方滑出 `− 数值 +` 显示当前生效值；配置版本升 8，旧默认 split/16/1.625 迁到新默认，其它值保留；文档字体与代码字体各为系统字体下拉（默认跟随主题；限高滚动+搜索，等宽标注），作用面分别限正文类文本与行内代码/代码块；字体热切换沿用 Winc/plinth 的 `FontSystem::set_fonts` 原地换字并即时重排（cpui 高层补桥接、`MAX_STACKS` 8→10，快照记录+上游候选）；代码默认规格参照 quiet-md，13/20/字重350、行内代码仍 0.875×正文 | 所有者 2026-12-28 确认「按推荐」并补充：旧默认直接移除、自定义初始值=当前使用值、代码字体参照 quiet-md、热切换参照 Winc/plinth；设置页按 默认显示→文档字体→代码字体→字号→行距→段落间距→正文宽度→其余 排序 |
| 2026-12-27 | **Q-206 T2 域命令与 GUI-bridge**（[方案](../plans/phase-25-action-registry.md) §8）：`workspace`/`translate`/`settings` 只读无网络域命令（`translate` 收口译文派生文件、`settings` 脱敏且只读）；T3 仅窗口瞬态六动作经 `aimio-platform` IPC 单向 bridge；守卫锁注册表 Core 命令已实现、动作矩阵与注册表一致 | 动作标准「主要动作可 CLI 或登记 T3」落地；`Config::load` 旧版本会落盘迁移，故新增 `load_read_only` 供校验；GUI-bridge 不收对话框/写盘/文档会话动作 |
| 2026-12-27 | 正名 Aimio（应用名 / `aimio.exe` / `%APPDATA%\Aimio` / `AIMIO_*` / `installer\aimio.iss`）；关于页接通应用内更新；CI 改 Windows、tag 触发发布 v0.1.0 测试版（[ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md)） | 原 Aimio 已停止维护，所有者要求正名并发布；旧 `%APPDATA%\Aimio-MD` 不迁移 |
| 2026-12-27 | **Q-205 拆两轮 + 动作注册表口径**（[方案](../plans/phase-25-action-registry.md)，所有者两轮 grilling 确认）：新建零依赖 `aimio-actions` 作动作唯一真源；唯一 id 用连字符、读取旧 `Config.shortcuts` 下划线键归一兼容；本轮 Q-205-A 只做注册表同源与可录制补齐（导出译文/导出到/删除块/复制 Markdown 默认空），CLI `edit`/`export`/`batch` 留 Q-205-B；`cli` 字段本轮填 T1 目标或 T3 `GuiOnly(reason)`；文件右键菜单动作不纳入 | 同源要求 app 与 CLI 共用真源但 CLI 不能依赖 app；注册表先定 `cli` 字段下一轮 CLI 才有真源；单轮体量过大分两轮验收 |
| 2026-12-12 | 离屏渲染采用 cpui-test Harness（[ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md)）：shot 自检 + 宫格真快照管线 | cpui 官方测试 crate 无窗口渲染；接触面收在 aimio-app |
| 2026-12-12 | UI 交付先行设计文档、按 [standards/10](../standards/10-ui-delivery.md) 分级验收 | 复刻口径是逐项对照原版实物；教训入 [P-001](../../../.agents/pitfalls/P-001-复刻UI直用框架默认样式停在L0.md) |
| 2026-12-12 | 治理体系 T2 装机；编译门禁四件套 + check-size + check-secrets 作提交前置 | 「检查绿 ≠ 完成」立为硬规则 |
| 2026-12-13 | 宫格卡片视觉规格以 plinth 为像素基准，行为语义按原版；转场按 plinth 双向变换 | 所有者裁决「哪家好用哪家」 |
| 2026-12-13 | Q-076 旧缓存布局不做启动迁移 | 无发布前用户数据；历史散落文件由清缓存兼容 |
| 2026-12-15 | 看板防流水账规则（本页顶部；2026-12-22 加强制限制） | 路线图不是详细流水账；过程证据归 CHANGELOG / 设计稿 / CONTEXT / git；经验见 [P-057](../../../.agents/pitfalls/P-057-roadmap-overview-no-chronicle.md) |
| 2026-12-15 | 渲染升级走自研/适配（[ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md)）；阅读纸面基准切为 ArcMD；体验增强五项（代码默认软折行、表格富文本+宽表横滚、图片 lightbox、高亮、GIF 播放） | 减少依赖、保留可改性；所有者在范围题选定并逐项规定 |
| 2026-12-15 | `reduce_motion` 用应用内可见开关（外观页），不读 Windows 系统偏好 | 补齐宫格弹簧不受 `theme.motion` 影响的缺口；系统偏好顺延 |
| 2026-12-15 | 删除无调用方的 `node_at` / `block_at` 等 API；将来按消费者加回 | 保持 API 最小、避免测试覆盖的孤立接口 |
| 2026-12-16 | i18n 自建 `aimio-i18n`（[ADR-0008](../adr/ADR-0008-i18n-crate-aligned-with-winc-plinth.md)）；主题走官方 `Appearance`（[ADR-0006](../adr/ADR-0006-theme-via-cpui-appearance.md)）；表格采用 Trove 智能列宽（≤5 列铺满、>5 列横滚） | 所有者确认；文案按区域拆 fluent 文件、新格式随查看能力扩展 |
| 2026-12-16 | AI 自测体系：自测义务入 [standards/07](../standards/07-testing.md) §6/§7，`tests/common` + `cargo xtask selfcheck` 收口；默认不启像素金图门禁 | AI 开发占主，降低测试门槛；金图维护成本高 |
| 2026-12-18 | 验收后主动构建安装版（`cargo build --release` → ISCC → `dist/aimio-md-{版本}-setup.exe`）；默认不升版本号 | 所有者要求；写入根 `AGENTS.md` 与 [standards/05](../standards/05-git-workflow.md) §3 |
| 2026-12-18 | cpui 快照保持上游原样（0 补丁），定制走应用层自研；后续升级 = 替换快照 + 门禁 | 原补丁需求已由应用层组件承接，快照可随上游更新 |
| 2026-12-18 | 阅读折行/表格/代码宽度使用 `ReadingStyle.content_width`，不依赖 `ui.available_width()` 首 pass | 避免窗口化高度回填振荡（跳页/到底回弹） |
| 2026-12-18 | 所见即所得编辑器采用富文档模型 + Markdown 往返编解码（[ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md)）；一把锁分阅读/编辑两态，源码/分栏移入更多菜单 | 所有者 grilling 确认；阅读锁态复用现有预览/译文管线，编辑页建统一基座上的覆盖层 |
| 2026-12-19 | Phase-11 所见即所得编辑器完善按「写作闭环 + 轻量体验」立项；高风险/非 GFM 项单独立项顺延 | 所有者 grilling 一轮确认；日常写作闭环缺口优先（[方案](../plans/phase-11-wysiwyg-writing-flow.md)） |
| 2026-12-21 | Markdown 后端收归总分组/总后端 crate `aimio-markdown`（parse/document/semantic/render/typeset/scene/query/ports 分层；[ADR-0015](../adr/ADR-0015-independent-markdown-core.md)） | 同一语义多表示、同规则多入口、UI 出口分散；核心迁出 app 成唯一基座（[分层设计](../specs/phase-12/01-md-backend-layering.md)） |
| 2026-12-21 | **UI 层零纯逻辑**：`aimio-app` 只留 UI/适配/瞬态状态/编排，与 UI 无关的能力归后端域并暴露唯一入口（[ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) / [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)） | 所有者：app 做的越多界面越复杂，层级分明、谁调用谁可循；其余域下沉按 backlog 排期 |
| 2026-12-21 | **编辑页显示层统一走基座渲染**（[ADR-0017](../adr/ADR-0017-editor-display-uses-base.md)）：删除编辑专用 `edit/` 与 app 自造排版/绘制/几何；属性块编辑态用 `DisplayOptions.editing` + `UiState` 表达 | 所有者指出编辑页视觉与预览漂移是方法错误：基座显示什么样编辑页就应一比一，编辑器只提供编辑能力 |
| 2026-12-21 | cpui 0.4.3 升级（Q-170）：按调研 26 替换快照（0 本地补丁），同步 `Cargo.lock`/来源与依赖登记 | 公开 API 只增不改；升级 = 替换快照 + 全门禁（[调研](../research/26-cpui-0.4.3-upgrade-evaluation.md)） |
| 2026-12-22 | 图片类编辑暂全部跳过（编辑页图片只保持原图渲染，另开版按所有者单独要求实现） | 所有者 2026-12-22：含图 HTML 不能退化成源码框；图片类编辑单独立项 |
| 2026-12-22 | 路线图总览新增**强制限制：严禁记流水账**（顶部规则第 6 条 + standards/06 §4 同步） | 看板再次堆积过程/文件/数值/逐批复盘；细节只归 CHANGELOG/设计稿/报告/CONTEXT/git（[P-057](../../../.agents/pitfalls/P-057-roadmap-overview-no-chronicle.md)） |
| 2026-12-22 | Phase-16 宫格/列表视图与排序：列表与宫格共用数据/点击/菜单/转场，仅跳过弹簧布局动效与缩略图（点击转场动效保留）；列表切即释放缩略图；排序字段=标题/创建时间/最近修改时间/最近访问（应用内打开记录）；每文件夹覆盖完整排序规则；视图模式全局记忆；列表点击/右键/「⋯」与宫格共用 | 所有者 grilling 确认；宫格缩放跟手以列表作妥协，表格/瀑布流/拖拽/类型/列显隐顺延 backlog（[方案](../plans/phase-16-gallery-list-view.md) / [设计稿](../specs/phase-16/00-gallery-list-view.md)） |
| 2026-12-22 | 资料库根视图 + 右栏→侧栏联动分档 + 菜单「定位到侧栏」（[ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) / [设计稿 01](../specs/phase-8/01-library-roots-and-reveal.md)，Q-186~Q-188）：点「资料库」分组右栏显示工作区文件夹卡片宫格/列表（无单文档卡片）取代概览占位；`sync_to`/开文档联动以 `library_expanded` 为前置（收起不联动、展开保持现状）；定位=开面板+展开分组+祖先链+选中+滚动，不收起其他项、右栏不跳转 | 所有者 2026-12-22 口径裁定；机制思路参考 Winc `RevealActiveInTree`/plinth `reveal_active`（Winc 只读），宫格/列表入口形态自研 |
| 2026-12-23 | Q-189 设置页进出场接入「页面转场」+ 宽度快照：术语与术语表对齐（页面转场=宫格页 Enter/Exit 那套，非 Presence）；设置页接入 `gallery/transition.rs` 骨架（Enter 进入 / Exit 返回，设置页不做快照走 Live 淡出/淡入与 Snapshot 进场降级，`reduce_motion` 直切），移除占位联动旧侧滑；左导航/返回入口宽度=进入时主侧栏宽度快照（[方案](../plans/q-189-settings-motion-and-nav-width.md)） | 所有者 2026-12-23 要求；设置页进出要复用宫格页在用的页面转场组件；现状侧滑系 `root` 占位宽随 `presence("sidebar")` 收放顺带拖动，非专门组件；固定 280/252 与拖宽后的主侧栏脱节 |
| 2026-12-23 | 页面转场快照按当前页面取样：资料库根视图与工作区共用 `snapshot_state`，按当前宫格/列表取卡片或列表行；宫格补当前滚动窗口，列表保留滚动窗口；文档/设置页仍不拍快照走 Live 降级 | Q-189 实机验收反馈；列表模式往返设置页/进退目录误播宫格卡片快照，根因是根视图分支写死卡片 |
| 2026-12-23 | 宫格移除 W3 布局过渡、改即时重排（Q-194；参照 quiet-md `folder_page::page_grid`）：去掉卡宽弹簧/槽位滑入滑出/类型交叉淡化/滞后带，每帧按可用宽即时算列数/卡宽/行高；悬停弹簧与页面转场保留 | 所有者反馈窗口/侧栏拉宽拉窄时宫格慢半拍、一跳一跳——弹簧追赶滞后且断点过渡叠加 |
| 2026-12-23 | **Phase-17 主页重设计**：单列 720 居中偏上；标识区（`Aimio-MD`+版本+副标题）、快速打开入口、四行动作（新建文档/打开文件/添加文件夹/设置，右侧快捷键）；最近区文档+工作区混排（最多 8 条、清空、失效过滤）；新建文档无目录兜底（活动工作区 → 最近工作区 → 选文件夹并自动添加工作区）；最近工作区新增 `config.recent_workspaces` 与 `aimio-workspace::recent` 合并装配；**收藏不进本轮**（留 backlog，预留位置） | 所有者 2026-12-23 两轮 grilling「按推荐」确认；参考截图（Winc/plinth）仅作思路，不照搬克隆仓库/多窗口/品牌图/胶囊键帽（**同日重排版改按 `briefs/222` 落地 logo/胶囊/窄列，见下条**；[方案](../plans/phase-17-home-and-quick-open.md) / [设计稿 00](../specs/phase-17/00-home.md)） |
| 2026-12-23 | **Phase-17 快速打开**：新动作 `quick_open` 默认 `Ctrl+P`（设置可录制）+ 主页入口；范围 = 已添加工作区的 `.md`/`.markdown` 文档 + 工作区根；空查询显示与主页同源的最近分组（最多 8），非空查询空格分词 AND、大小写不敏感、文件名优先/连续优先、限 50 条 + 截断提示；不做全文搜索/命令面板/拼音；弹层居中偏上宽 640、`theme.scrim` 轻遮罩 + 120ms 淡入，键盘导航、IME 组合期 Enter 不触发；匹配排序纯逻辑归 `aimio-workspace::quick_open` | 所有者 2026-12-23 两轮 grilling 确认；参考 Winc/plinth 弹层思路，按本仓单窗口与规范收敛（[设计稿 01](../specs/phase-17/01-quick-open.md)） |
| 2026-12-23 | **Phase-17 主页重排版（按所有者反馈对照 `briefs/222`）**：内容窄列净宽 420 左对齐居中偏上；加应用图标 logo 44 + `Aimio-MD` 20 + 版本 11（移除副标题）；「开始」「最近」分组题 11 灰；行高 32 整行悬停、图标 16 居中 x=18、文字左缘 x=36；快捷键改胶囊（h20/内边距 7/`secondary` 底）；最近路径 11 灰紧随名称（不做右对齐）；快速打开入口行移到最近区下方（Search 图标 + 文案 + `Ctrl+P` 胶囊） | 所有者 2026-12-23 实机走查前反馈「参考此截图，排版重排，保持左对齐，行距，文字大小，全部重排，搜索按钮放最近打开的下面，图标 logo 要加上」；布局节奏学 Winc/Plinth 起始页，字号仍守 typography 11/13/20，颜色/圆角走 theme token（[设计稿 00 §3](../specs/phase-17/00-home.md)） |
| 2026-12-23 | **图片扁平化 + SVG 完整解码（Q-196）**：图片去掉阴影/底色；删除自研 SVG 子集，改用 `resvg 0.49` 后台光栅成位图交官方 `ui.image` 显示（[ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](../research/31-svg-rendering-gap.md)） | 所有者实机反馈自绘阴影透底并要求扁平；真实徽章/贡献墙/图表 SVG 超出旧子集能力，CPUI 官方图片路径为 `ui.image(&Bitmap)`；当前 GPL plinth 只读思路不复制 |
| 2026-12-24 | **Phase-20 收尾**：M1~M4 全部所有者实机验收通过（M4「算通过」，拖拽动效顺延 backlog）；块拖拽只做落点指示线 + 边缘自动滚动 + 取消/一步撤销，被拖块浮卡与让位动效后续再做；覆盖层性能口径（固定 widget id P-059）与拖拽手势事件帧口径（P-060）沉淀 pitfalls；[报告](../specs/phase-20/report.md) | 所有者 2026-12-24 实机验收；Phase-20 收口，拖拽动效属打磨顺延 |
| 2026-12-25 | **Phase-22 编辑器媒体块交互**（所有者「先按推荐做出来我看」确认 D1~D8；二轮按验收反馈修订）：公式 / Mermaid / 独占图片编辑态默认折叠源码，统一源码卡按 `source_reveal` 进度裁剪展开、复制对号/关闭；全部媒体登记 `MediaSlot`（含 HTML `<img>`/`<picture>`/行内 `<a><img>`/表格图），按钮与代码/表格/源码卡胶囊为静态 `BlockChrome`，场景按瞬态 `UiState` 发射、悬停零重排（修预览代码块/表格复制钮悬停卡顿）；1px 像素对齐发丝焦点环（公式/图表全内容列宽）、按钮放不下居中、移除链接同底色；点击源码/放大不跳文首、滚轮缩放保持滚动；HTML 图片链接 `(DocPos, index)` 编辑/移除（行内 run 配对、`<picture>` 保留、转义/实体解码）；`preview::lightbox` 图片/图表共用 viewer；`media_link` 锚定「编辑链接」浮层；表格内图片仅环+放大、相对链接不出 Link | 所有者 2026-12-25 确认按推荐实施；当轮验收反馈（点击跳文首/按钮不可见/焦点环与全宽/悬停卡顿/图片形态统一）+ 统一媒体域要求；三轮验收反馈（点击图片顶部裸态编辑条取消、源码卡距原图 8px 且去卡头分隔线、源码框点击激活蓝色焦点环）；三轮曾临时锁定 HTML 图片/徽标/行内图/表格无源码卡（四轮已按案例改写 HTML 块级与独占图规则）；待所有者实机验收；[方案](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md) |
| 2026-12-25 | **Phase-22 四轮：ArcMD README 逐块案例 Block 1/2**（所有者「不行，换个方法吧」→ 改为以其 README 为验收案例逐块实现，先做前两块）：Block 1 HTML 图片块默认渲染外观，块行悬停右侧源码钮展开完整 raw（只读卡），图片悬停按钮组「放大→源码」展开解析后 `<img>` 标签（去外层 `<p>`）；Block 2 HTML 属性文本块默认渲染居中粗体，块行右侧源码钮展开完整 raw 且可编辑（写回 `HtmlBlock.raw`，一步撤销，Esc 收起移出）；所有源码卡默认折叠、点击渲染文本不自动展开；核心 `BlockUiState.source_media` 互斥目标 + `LaidBlock.block_source` + `LayoutBlock.image_tag`/`document::html_image_tag`，沿用统一 `MediaSlot`/`BlockChrome`/`motion::fold`；Block 3+ 按案例续做（[方案 §10](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 验收反馈；四轮 Block 1/2 已实现，全量测试通过，未重建安装版；待所有者按 ArcMD README 实机验收 |
| 2026-12-25 | **Phase-22 五轮：Block 1/2 验收反馈 5 项**：① 编辑态文档顶留 `8z` 焦点环余量（首块媒体焦点环不裁）；② 源码卡取消固定卡头，按钮右上与首行同行、首行避让换行（`first_line_width`）；③ 全页单源码框（`source_open: Option` + `source_fading`，换块立即替换、显式关闭保留渐退）；④ 只读卡禁光标编辑（含图 `source_context` None、`source_active` 仅可编辑）；⑤ 所有源码卡统一 `height + 8z * progress` 卡位（删 `content_bottom`）；新增 4 条回归（core 2 + app 2），`tests_m1c` 工具栏断言适配（[方案 §11](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 Block 1/2 实机验收反馈；五轮已实现，全量测试通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 六轮：取消全局源码只读锁定 + 悬停胶囊不透明底**：① 全部 HTML 块级 raw（含含图 / `<table>` 表格块如 Kestray 表格）与 HTML `<img>` 标签源码可编辑（`html_image_tag_at` + `LayoutBlock.image_tag_offset` + `MediaSlot.source_offset` + `synthetic_text_at` 映射整块 raw 偏移，`toggle_source` 光标落目标起点）；② 渲染外观不可落光标（编辑态 HTML 渲染 spans 模型置 `Synthetic`，`LaidLine.source_card` 标记源码卡行，`hit_editable_pos` 仅接受源码卡行）；③ 媒体悬停按钮与块级源码钮底色用不透明 `code_fill` / `code_border_hover` 防徽标透底；核心新增 2 条回归、app 新增 2 条（含 Kestray 表格写回）（[方案 §12](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「不要全局锁只读」「悬停图表底色不透明」；六轮已实现，全量测试通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 七轮：统一链接浮层 + 徽标链接识别**：① 编辑页点击任意可编辑链接（Markdown/GFM 文字链接、行内 RawHtml `<a href>` 文本链接、HtmlBlock raw 文本链接含表格正文、图片/徽标本体）都弹同一 `media_link`「编辑链接」浮层，本地相对/锚点与网络链接同一标准（`LinkEditTarget::{Text, InlineHtml, HtmlText}` + `HitPayload::Link.edit` + `ImageLinkOpen`；主画布 `hits::{hit_link_target, link_cursor, handle_link_click}` 消费，不遮右键菜单；`Action` 按钮优先；`Ctrl+K` 顶部条保留且链接浮层打开时可用）；② 徽标链接识别修复：`linked_url` 放开本地相对/绝对/网络全部非空 URL；混合段落/表格 Markdown 徽标补 `FlatInline.link`；HTML 表格内图片接入 `LayoutCell.image_ordinals` 整块 raw 全图序（`image_link_html` 不跳过表格图），表格徽标可编辑/移除；③ 新增 `document::html_text_link_{context,set,remove}`（HtmlBlock 文本链接，ordinal 含空文本 `<a>` 占位）与 `inline_html_link_{context,set,remove}`（行内 RawHtml 文本链接，`image_link_runs` run 配对）；`InlineNode::Link.{anchor, raw_html}` 布局元字段经 `to_semantic` 剥离保持语义归一；④ 测试：核心 `phase22_links.rs` 6 条 + app `tests_phase22_links.rs` 4 条；`phase22_html_media` 本地徽标断言、`structure_guard` 随 `hits.rs` 拆分更新；全量 **1168 通过 0 失败 1 ignored**（[方案 §13](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「第 3 块链接点击弹浮层，本地/网络一致，全局文字/图片/徽标同一标准」+「徽标有的链接识别不出，源码几乎每个都有链接」；七轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 八轮：编辑态独占图片恢复 alt 题注（与预览页一致）**：所有者截图对比预览页有 "Listed on Awesome MyGo"、编辑页消失（质疑「编辑页又自造基座了吗」）。根因：三轮为源码卡距图片本体 8px，在 `typeset/source_box.rs::layout_image_editing` 把 `layout_image_block` 的 `show_caption` 传 `false`（阅读态 `true`），两态分叉；修复：改传 `true`，独占图（含链接包图徽标、HTML 独占图块）与阅读态同排 alt 题注，媒体槽/环仍围绕图片本体，题注计入块内容高，源码卡沿用统一卡位在内容（含题注）下 8px；测试：`m4_edit_display` 改断言、`phase22_source_card::image_source_card_sits_8px_below_caption_and_accents_when_active` 改断言、新增 `linked_badge_caption_shows_in_editing_like_reading`（全量 **1169 通过 0 失败 1 ignored**）（[方案 §14](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈编辑页缺预览页的 alt 题注；八轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 九轮：两页同坐标 + 图片/徽标默认对齐跟随文档**：① 删除五轮为焦点环加的编辑态顶留 `media_card::top_inset`（`LayoutCache::layout` 的 `running_y` 两态都从 0 起），编辑与阅读共用 `tops`/`total_height`（环负 y 由共用 `page.top=48px` 与不裁剪自身的画布容纳）；② `layout_flow.rs` 段落图片流、`layout_html_group` 连续 HTML 图片组、`layout.rs`/`source_box.rs` 独占 `ImageBlock` 共五处 `unwrap_or(Align::Center)` 改 `block.align.unwrap_or(env.align)`，`layout_image_block` 题注对齐跟随 `align`；无 align 文档（gpui-kit README）徽标左对齐，显式 `<div align=center>`/`<p align=center>` 仍居中且闭合不泄漏；③ 统一基座边界复查后确认两处编辑页专用破口（八轮 `show_caption=false`、九轮 `top_inset`）均收敛，新增 `tests/phase22_align.rs::editing_and_reading_share_block_heights_for_baseline_blocks` 逐块守卫编辑/阅读同高同顶；④ `phase22_align.rs` 共 4 条；`m3_image_pipeline` 流断言改左对齐；`phase22_source_card` 顶留测试改两态同顶；⑤ 记坑 P-062（编辑/阅读共用排版坐标，chrome 不进排版起点）、P-063（默认对齐跟随文档不硬编码 Center）；全量 **1173 通过 0 失败 1 ignored**（[方案 §15](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「编辑页为焦点环把整页下移而预览没动导致切换不在同一高度」「无 align 文档徽标被统一居中（gpui-kit README）」并要求记坑；九轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十轮：移除链接浮层 + Ctrl 点击/气泡 + 行内徽标源码卡**：① 链接文字/徽标/图片反复点击浮层乱跳/光标滞留（七轮多目标浮层遮罩只认胶囊、主画布 early-return、refocus 旧光标）→ 按要求整体移除浮层（删 `media_link.rs`、`image_link_edit`、胶囊 Link 按钮；`point_on_action` 只留 Action）；② 新交互：普通点击链接照常落光标编辑；悬停气泡（链接地址 + `richtext-link-ctrl-hint` 小字「按住 Ctrl 键可点击进入链接的地址」）；Ctrl/Command 悬停变 Pointer、点击打开（`open_in_browser` 白名单 / 本地 `handle_link_click`）；`Ctrl+K` 顶部条保留；③ 行内徽标/图片只读源码卡：`source_scan::markdown_image_sources` 从段落原文提取 Markdown 图片/链接包图/引用式/行内 `<a><img></a>` 片段（`RowSource`、`source_editable=false`）；HTML 块 `<img>` 标签保持可编辑；`is_source_fold_block`/`media_reveals` 放行 Paragraph/Table；同段多徽标共用块下卡位按 `source_media` 切换内容、位置与块高不变；④ 测试：核心 `phase22_badge_sources` 2 + `source_scan` 1 + `phase22_media_blocks` 更新；app `tests_phase22_links` 重写 3 条（气泡/普通点击编辑/Ctrl 点击本地打开；徽标源码按钮共用卡位按槽切换；普通文本落光标），删旧浮层用例；全量 **1173 通过 0 失败 1 ignored**；⑤ 记坑 P-064（[方案 §16](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈链接浮层在文字/徽标/图片间冲突、要求去掉浮层改 Ctrl 点击并给徽标加源码按钮/源码框；十轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十一轮：编辑页 Ctrl+点击本地 md 新窗口 / 其它本地文件系统默认程序**：① 后端纯逻辑 `aimio_workspace::links::{OpenTarget, open_target(raw, Option<&Path>)}` 分类 `Url` 白名单 / `Anchor` / `Document`（存在的相对 md）/ `LocalFile`（存在的其它本地文件，含 `#fragment`、百分号解码）/ `Ignored`；② `open_in_default_app(path)`（Windows FFI `ShellExecuteW("open")` 不经 shell，macOS `open`，Linux `xdg-open`）；③ 多窗口独立会话 `crates/aimio-app/src/doc_windows.rs`：Ctrl+点击只 `queue(path, anchor)`，主窗口帧末 `ui.open_window(Window::named(("doc", n)))` + 子 `App::new(None, mock, config.clone(), None, None, provider.clone())`（`config_file=None` 不写盘、`startup_done=true`、`open_document(path)`、`layout=Preview`、`pending_anchor`、`offscreen_unlock=true` 解析就绪自动解锁编辑页）；`App::ui` 按 `ui.window()` 分派子会话、`App::update` 回收已关窗口、`close_requested(window)` 按窗口分派未保存确认（`ui.request_close()` 只关当前窗口）；`hits::open_link_at` 改按 `open_target` 分派；`doc_windows::new_document_session` 构造子会话；④ 测试：workspace 新增 `open_target_classifies_urls_markdown_and_local_files`、app `tests_phase22_links` 新增 `ctrl_click_local_markdown_opens_new_window_editing_without_touching_current_editor` 并更新本地徽标 Ctrl+点击用例（新窗口独立会话驱动进入编辑页，主窗口文档/内容不变）；全量 **1175 通过 0 失败 1 ignored**；⑤ 文档：设计稿 §1/§7/§9/§10、方案 §17、checklist C02、CHANGELOG、CONTEXT；记坑 P-065（[方案 §17](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 要求编辑页 Ctrl 打开本地 md 弹出新窗口不影响当前编辑、其它格式（PDF 等）调用本机默认关联软件打开、网址用本地浏览器；十一轮已实现并已验收通过（2026-12-25）、安装版已重建 `dist\aimio-md-0.1.0-setup.exe` 8,321,305 B |
| 2026-12-25 | **Phase-22 十二轮：图片 / 徽标蓝色焦点环贴合媒体本体**：所有者反馈图片蓝色焦点环比图片大一圈、要求环跟着图片大小。根因：二轮统一媒体域时 `typeset/media_card.rs::register_media` 对非公式/图表媒体 `ring_rect = chrome_rect` 四边外扩 `RING_PAD * z`（8z）且 `ring_radius = max(spec.radius, 8z)`；图片槽 `chrome_rect == rect`（图片本体）。修复：图片 / 徽标 / 表格图 `ring_rect = spec.chrome_rect`（不外扩），`ring_radius = spec.radius`（图片圆角 `image_corner_radius`，小徽标随短边缩放；公式/图表 `spec.radius = 8z` 不变），删 `RING_RADIUS`；公式 / 图表环（内容列全宽 + 上下 8z）与按钮组位置不变；`hit_rect` 收紧为媒体本体 ∪ 按钮，`media_hover_at` 第 3 步对图片无外扩容差；测试更新 `phase22_source_card::editing_and_reading_share_same_top_without_ring_inset`（图片环 `ring_rect == rect`、`ring_radius == Item::Image.radius`、不再上溢）、`phase22_badge_sources` 行内徽标环贴体断言；全量 **1175 通过 0 失败 1 ignored**（[方案 §18](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「这些图片的蓝色焦点环为什么要比图片一圈大出来啊，跟着图片大小就可以了」；十二轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十三轮：公式 / 图表焦点环上下外扩 8z → 4z**：所有者反馈公式/图表环上下外扩 8z 太大，环下边与展开源码卡上边（内容底 + 8z）重叠致两条边叠粗，要求上下外扩 4、与源码框留 4 间距。改动：`typeset/media_card.rs` 新增 `FORMULA_RING_PAD = 4.0`（z 尺度），`register_media` 对 `MediaKind::Math | MediaKind::Mermaid` 的 `ring_rect` 上下 pad 由 `RING_PAD * z` 改 `FORMULA_RING_PAD * z`（环底 = 内容底 + 4z、环顶 = 内容顶 - 4z、横向仍内容列全宽、圆角仍 8z）；`RING_PAD = 8.0` 仍用于按钮组内缩与源码卡最小高，不动；源码卡间距 8z 不变 → 环底与卡顶留 4z 缝；`media_hover_at` 第 3 步对公式/图表上下容差随之 4z。测试：`phase22_media_blocks` 公式槽加 `ring_rect.y = chrome_rect.y - 4`、`ring_rect.height = chrome_rect.height + 8`，源码卡测试断言 `ring_bottom = math_bottom + 4` 且 `border.y - ring_bottom = 4`；全量 **1175 通过 0 失败 1 ignored**（[方案 §19](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「公式 图表类的 上下外扩4就够了，这样正好跟源码框间距4 本来两个边重叠了，导致视觉边很粗」；十三轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十四轮：展开源码框内源码加语法高亮**：所有者要求源码框源码有语法高亮。① 语言表新增 `MERMAID`（图类型/关键字/方向 builtin/`%%` 注释）与 `LATEX`（`\cmd` 命令、`%` 注释、`backslash_commands`、`\%` 转义防误判）；`ALL` 末尾追加不改既有索引，`mmd` 别名；未知语言回退纯文本。② `FlatInline` 新增 `color: Option<Color>`；`synthetic_highlighted_at` 用 `highlight_source` 按 token 切带色原子（`TokenKind::Text`/间隙 = `code_text`，其余 `SyntaxColors::of`；`SourcePiece` 偏移连续，行末含换行、空行保留换行）；`text_atom_style` 在 kbd/link/code 后用 `atom.color` 覆盖基础色。③ `layout_source_card` 新增语言参数：公式 → LaTeX、Mermaid → Mermaid、HTML 块 raw → HTML、图片槽按 `<` 开头判 HTML（`<img>`/`<a><img>`）否则 Markdown（`![alt](url)`/徽标源码）；高亮只改 `Item::Text` 颜色，文本/模型偏移/spans/leaves/编辑选区撤销写回不变；颜色随亮暗主题 `DocumentColors.syntax`。④ 测试：新增 `phase22_media_blocks::source_cards_highlight_syntax_with_theme_colors`（公式 keyword/comment、Mermaid keyword/comment、HTML 非单色）；`phase22_source_card` 展开态语法色断言；`render::highlight::common_languages_produce_tokens` 更新 Mermaid/LaTeX 词法与未知语言回退；全量 **1176 通过 0 失败 1 ignored**（[方案 §20](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 要求「然后展开的源码框里的源码要加上源码语法高亮」；十四轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十五轮：公式 / 图表焦点环上下外扩 4z → 2z**：所有者要求公式/图表环再改小到 2。`typeset/media_card.rs` 的 `FORMULA_RING_PAD` 4.0 → 2.0（z 尺度）；公式 / 图表 `ring_rect` 上下各外扩 2z（环底 = 内容底 + 2z、环顶 = 内容顶 - 2z），横向仍内容列全宽、圆角 8z；源码卡顶仍内容底 + 8z → 留 6z 缝不叠边；图片/徽标环仍贴合本体（十二轮）；`RING_PAD = 8.0` 仍用于按钮组内缩与源码卡最小高；`media_hover_at` 第 3 步对公式/图表上下容差随之 2z。测试更新：`phase22_media_blocks` 公式槽 `ring_rect.y = chrome_rect.y - 2`、`ring_rect.height = chrome_rect.height + 4`，源码卡测试 `ring_bottom = math_bottom + 2`、`border.y - ring_bottom = 6`；全量 **1176 通过 0 失败 1 ignored**（[方案 §21](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「公式/图表还要改小，改成2」；十五轮已实现，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十六轮：表外操作列 + HTML 表格图片源码与文字原地编辑**：所有者给完整 Kestray HTML `<table>` 要求：最外层表格右上角的复制/源码按钮移到表格右边以外，复制去掉文字，图标与源码上下排列在表格右上边外；表格内的徽标与小头像图片加源码按钮，表格内文字可编辑；表外复制按钮适用所有表格（常规 + 阅读页）避免与表头/标题重叠。① **复制图标外移**：`blocks_table.rs` 的 `TableCopy` 改为 24×24 纯图标（`text` 空、底 `code_fill`/悬停 `code_border_hover`），位置 `x = origin_x + min(total,width) + 4z`、`y = origin_y`（GFM/HTML、编辑/阅读统一）；`media_card.rs::push_block_source_chrome` 发现本块 `TableCopy` 时把 HTML 表源码钮放其正下方同列；`table_tsv` 迁 `typeset/table.rs::tsv` 守 600 行。② **悬停/命中**：`query::interactive_block_at_inner` 放宽到 `width.max(chrome 最右缘)` 并识别 chrome 命中（含低于短块高度的堆叠源码钮）；阅读态 `interactive_block_at` 对带 chrome 的表/HTML 表返回块（阅读页 HTML 表可悬停显复制图标并复制）。③ **HTML 表格图片源码**：`LayoutCell.image_tags` 由 `html_table_to_layout(raw, ...)` 用 `html_image_tag_at(raw, ordinal)` 取得；`layout_table` 传 `RowSource{ editable:true }` 并令槽 `source_x=表 origin_x/source_width=width`（整表宽源码卡落表下）；展开显示可编辑 `<img>` 标签源码（HTML 高亮，光标落标签 raw 偏移）。④ **HTML 表格文字原地编辑**：`semantic/html/parse.rs` 新增 `TextNode{text, source}` + `decode_text(raw, base)`（实体逐段 raw 偏移）；`tree::Piece.source` 在空白折叠时逐字保留偏移（合成空格 None），`flush_runs` 同步裁源；`html_table_to_layout` 单元格 `path=PlacePath::Text`、`inlines` 用 `table_pieces_to_sourced` 保留嵌套链接 `Children` 映射；`layout_table` 给单元格文本 `LaidLine.html_table=true`（新增字段；HTML 空单元格不造锚点行）；`layout_html_group` 编辑态仅把非 `html_table` 行 spans 置 `Synthetic`；`hit_editable_pos` 接受 `source_card || html_table` 行；点击/键入/撤销经既有 `source_context` + `edit_source_block` 写回整块 raw（非表格 HTML 渲染文字仍不可落光标）。⑤ **测试**：核心新增 `phase22_table_actions.rs` 3 条（表外纯图标堆叠与越列悬停；GFM 表外复制/阅读悬停/copied 名；HTML 表格嵌套链接与实体逐字 raw 映射且非表格 HTML 不可落光标）；`phase22_html_source` 改断言表格文字可落光标；`phase22_html_media` 改断言 HTML 表格图可编辑 `<img>` 源码槽/整表宽卡/源码钮；app `tests_phase22_html_edit` 新 `kestray_table_text_edits_in_place_and_images_and_outside_buttons_work`（完整 Kestray 表表外图标、文字键入撤销、头像/徽标源码卡）；`reading_base/tests.rs` 新 `base_html_table_copy_icon_outside_table_still_copies_in_reading`；全量 **1181 通过 0 失败 1 ignored**。⑥ **文档**：设计稿 §1/§2/§4/§5/§6/§7/§9/§10、方案 §22、roadmap、checklist D06/D07/D08/D09/D14、CHANGELOG、CONTEXT 同步（[方案 §22](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md)） | 所有者 2026-12-25 反馈「最外层的表格右上角复制按钮和源码按钮移动到表格右边以外，复制按钮文字去掉，图标和源码上下排列在表格右上边外；表格内徽标和小头像图片加源码按钮，表格内文字需可编辑；表外复制按钮适应所有图表（常规图表和阅读页图表），表内放会和图表标题重叠必须移到表外」；十六轮已实现，门禁通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十七轮：验收反馈修复（表格链接后文字可编辑 + 表外图标真实绘制）**：所有者十六轮复验反馈「表格内 Kestray 这个链接文字之前的可以激活光标编辑，链接之后的文字无法点击进光标；表格外的复制和源码按钮也有气泡、可点击功能，但是不显示图标。其它没问题通过」。① **链接后文字不可点**：根因 `<br>` 在 `semantic/html/table.rs::cell_pieces` 生成合成空格 Piece（source 空），`tree.rs::push_text` 合并同样式 Piece 时未给缺额补 `SourcePiece` → `Piece.text.len() != source 总长` → `inline_spans::source_pieces` 整段退化为 `None`/`Synthetic`；且 `layout_flow.rs` 编辑态清理对跨行折行 span 要求整段落入单行 `html_table` 行，跨行 span 整段落 `Synthetic`（Kestray `<br>` 后正文恰好跨行）。修复：`table.rs::push_space` 合成空格带 `SourcePiece { len: 1, offset: None }`；`tree.rs::push_text` 合并前补齐 `last.text.len() - covered` 的 `None` 占位；`layout_flow.rs` 对 spans 按 `html_table` 行逐段覆盖判断（非表格行仍 `Synthetic`）。② **表外图标不显示**：编辑页/阅读页绘制 canvas 宽等于内容列宽（`geo.column` / `width`），cpui 绘制 clip 到节点 rect；表外复制/源码图标 x = 列右缘 + 4z 被整块裁剪（命中与 tooltip 正常）。修复：`typeset/types.rs::LaidDoc::chrome_overhang(column)` 求块级 chrome 右缘超列最大值；编辑页 `richtext/mod.rs` 与阅读页 `reading_base/mod.rs` 以 `width + overhang.min(side_space)` 作为 `PaintConfig.width` 与 `ui.canvas` 宽度（向右延伸进页边留白、限幅不超 pane），`render_document` 新增 `side_space` 参数由 `panes.rs` / `translate_base.rs` 传 `geo.side_space()`。③ **测试**：核心 `phase22_table_actions` 新增 `html_table_br_separated_text_keeps_raw_mapping_across_wrapped_lines`；app `kestray_table_...` 加 `<br>` 后正文点击写回撤销 + 悬停复制图标快照中心 16×16 深色像素断言（已反向验证不扩宽时 0 像素失败）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 加同款像素断言（反向验证有效）；全量 **1182 通过 0 失败 1 ignored**，fmt/clippy/check-size/check-secrets 通过。④ **文档**：设计稿、方案 §23、roadmap、checklist、CHANGELOG、CONTEXT、markdown README 同步；未重建安装版，待复验（[方案 §23](../plans/phase-22-editor-media-blocks.md)） | 所有者 2026-12-25 复验反馈；十七轮已实现，门禁通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十八轮：四页全宽/窄窗页边固定 24 + 滚动槽预留 + 表外图标不碰滚动条**：所有者复验十七轮通过，仅反馈「全宽状态下左右页边距留 24 的目的就是放图标；现在窗口拉窄/正文压到极限或全宽时图标和滚动条打架，页边距留少了；页边距调到 24，预览页/双栏页/编辑页/翻译页都要同步」。根因：文档滚动容器未启用官方滚动槽，竖向滚动条出现时 cpui 给 scroll 内容加 `padding.right = GUTTER 14`，而 `geometry(pane)` 仍按 `pane - 48` 算列宽并在 `pane - 14` 内居中 → 全宽/窄窗侧留白由 24 变 17，表外图标（列右 +4z 起 28px）既超 24 又压滚动条。改动：① `render/reading.rs` 新增 `SCROLLBAR_GUTTER = 14.`，`geometry()` 先 `usable = pane - 14` 再分页边与列宽，`side_space = ((pane - 14 - column)/2).max(margin)`；② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 的 `ui.scroll()` 加 `.scrollbar_gutter()` 始终预留 14 槽（显隐不跳动），预览/双栏右栏/编辑/翻译（共用 `reading_scroll_shell` 与 `panes` 的 `geo`）同步；③ `blocks_table.rs` 表复制图标 `btn_x = right_edge`（去 +4z；24 宽按钮正好占满 24 页边，图标 16 居中自带视觉 4），HTML 表源码钮同列堆叠；④ 不动 `Typography::scaled`（仅缩略图内部用）与源码编辑器页。测试：core `geometry_tests` 更新扣槽期望（标准 1400 side 283、full 1400 col 1338/side 24、窄 600 col 538、split 700 col 638）；`phase22_table_actions` 断言贴表右缘且右缘 ≤ 列宽+24；app Kestray 增 `BodyWidth::Full` 后 `col_x == 24`、复制右缘 ≤ `col_w + 24`；阅读窄窗测试增复制右缘 ≤ 窗宽 − 14（反证：去掉 `scrollbar_gutter` 时 993 > 986 失败已恢复）；全量 **1182 通过 0 失败 1 ignored**（gallery 转场快照 flaky 一条重跑通过），fmt/clippy/check-size/check-secrets 通过；文档设计稿 §1/§2/§5/§9/§10、方案 §24、roadmap、checklist D08/D14、`layout-standards.md` §3、CHANGELOG、CONTEXT 同步；未重建安装版，待复验（[方案 §24](../plans/phase-22-editor-media-blocks.md)） | 所有者 2026-12-25 复验反馈「窗口拉窄、正文压到极限或全宽时图标和滚动条打架；页边距调到 24，预览/双栏/编辑/翻译页同步」；十八轮已实现，门禁通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 十九轮：撤回滚动槽让位，页边左右对称 24**：所有者复验十八轮反馈「还是不行，左小右大，不对称，你只计算右边滚动条让位。实际上不用计算滚动条，只给左右数值一样」。根因：十八轮 `.scrollbar_gutter()` 在滚动内容右侧固定加 14 padding，列居中于 `pane − 14` 且 `geometry` 扣 14 → 列左到 pane 左 24、列右到 pane 右 38。改动：① `render/reading.rs` 删除 `SCROLLBAR_GUTTER`，`geometry()` 恢复 `available = pane − margin×2`、`side_space = ((pane − column)/2).max(margin)`（不扣滚动条；全宽/窄窗左右各 24）；② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 移除 `.scrollbar_gutter()`（滚动条 overlay 不参与列居中；预览/双栏右栏/编辑/翻译共用壳与 `geo` 四页同步）；③ 保留表外复制/HTML 表源码图标贴表右缘（24 宽占满右 24 页边）；④ 不动 `Typography::scaled` 与源码编辑器页。测试：core `geometry_tests` 恢复不扣槽期望（标准 1400 side 290、full 1400 col 1352/side 24、窄 600 col 552、split 700 col 652）并增 `2*side_space + column == pane` 对称断言；app Kestray 全宽段增 `2*col_x + col_w == 窗口宽 − 侧栏宽`（带槽时差 14 会失败）；阅读窄窗测试去掉槽左断言、改断言复制图标不越出窗口右缘；全量 **1182 通过 0 失败 1 ignored**，fmt/clippy/check-size/check-secrets 通过；文档设计稿 §1/§2/§5/§9/§10、方案 §25、roadmap、checklist D08/D14、`layout-standards.md` §3、CHANGELOG、CONTEXT、markdown README 同步；滚动条 overlay 显示时可能与右 24 页边图标轻微重叠（按所有者口径接受，不为滚动条让位）；未重建安装版，待复验（[方案 §25](../plans/phase-22-editor-media-blocks.md)） | 所有者 2026-12-25 复验反馈「左小右大不对称；不用计算滚动条，只给左右数值一样」；十九轮已实现，门禁通过，未重建安装版，待复验 |
| 2026-12-25 | **Phase-22 二十轮：页边 38（24 图标 + 12 滚动条极限 + 2 保险）左右对称**：所有者复验十九轮反馈「忘了你图标底色就是 24×24 的了。这样计算就是 24 加滚动条极限 12 预留保险余量 2 等于 38，左右都留 38。你之前右边留对了，左边小了。之前最早定 24 是按 18 小图标 4 滚动条的。现在滚动条用默认图标又加大到 24 了，所以页边距也要加的」。改动：① `render/reading.rs` 新增 `SCROLLBAR_OVERLAY = 14.`（条最宽 10 + 距边 2 = 12 + 保险 2）与 `PAGE_MARGIN_X = 38.`（24 + 14）；`geometry()` 取 `margin = typo.page.margin_x.max(PAGE_MARGIN_X)`，`available = pane − margin×2`、`side_space = ((pane − column)/2).max(margin)`（全宽/窄窗左右各 38，不扣滚动槽；`typography` 基础 `page.margin_x` 仍 24，缩略图 `scaled` 不动）；② 不启用 `.scrollbar_gutter()`（滚动条 overlay 不参与列居中）；表外复制/HTML 表源码图标仍贴表右缘，24 宽占右 38 内侧 24，外侧 14 留给滚动条 overlay 与保险；③ 预览/双栏右栏/编辑/翻译四页共用 `geometry` 与滚动壳同步；不动 `Typography::scaled` 与源码编辑器页。测试：core `geometry_tests` 更新为 38 口径（标准 1400 side 290 且对称、full 1400 列 1324/side 38、窄 600 列 524/side 38、split 700 列 624/side 38、小 pane side 38）；app Kestray 全宽段断言 `PAGE_MARGIN_X == 38`、`col_x == 38`、`2*col_x + col_w == 窗口宽 − 侧栏宽`、复制右缘 ≤ `col_w + 24`；阅读窄窗测试断言 `SCROLLBAR_OVERLAY == 14`、复制右缘 ≤ `窗宽 − 14`（margin 回 24 时 copy 右缘 = 窗宽失败）；全量 **1182 通过 0 失败 1 ignored**，fmt/clippy/check-size/check-secrets 通过；文档设计稿 §1/§2/§5/§9/§10、方案 §26、roadmap、checklist D08/D14、`layout-standards.md` §3、`visual-baseline.md` 页面框口径、CHANGELOG、CONTEXT、markdown README 同步；未重建安装版，待复验（[方案 §26](../plans/phase-22-editor-media-blocks.md)） | 所有者 2026-12-25 复验反馈「图标底色 24×24；24 + 滚动条极限 12 + 保险 2 = 38，左右都留 38」；二十轮已实现，门禁通过，未重建安装版，待复验 |
| 2026-12-24 | **Q-211 长文档渐进加载与后台内存回收**（[规范 12](../standards/12-interaction-first.md) 落地）：四类文档页（预览/双栏/源码/编辑）动作帧只出骨架，后台读盘 + 32KB 安全前缀先出首屏再整篇替换；排版骨架按视口增量实排；本地/data/远程图全后台解码 + 64MB 图片预算；长文档编辑会话后台导入；离开文档页释放工作集；侧栏树仅展开且可见时加载、目录节点缓存上限 32；宫格缩略图只排可见行 + 下一行任务 | 所有者 2026-12-24 要求四类页面同逻辑、页面切换先骨架最小数据、后台逐步处理、保持绝对流畅与最小内存；实测 1MB 文档首屏 1.5s→29ms、滚动换视口 38ms→1–2ms；[方案](../plans/q-211-long-document-progressive-load.md) |
| 2026-12-24 | **Q-212 宫格改宽缩略图冻结缩放**（[规范 12](../standards/12-interaction-first.md) 落地）：窗口/侧栏拉宽拉窄（网格体宽变化）时缩略图沿用上次稳定 `ThumbScale` 不重排，外层用 cpui 官方 `Container::scale(factor)` 随卡片整体缩放；停止约 120ms 后每帧预算 2 张逐批按新尺寸重排；悬停/风格变化仍即时刷新 | 所有者 2026-12-24 提出拉宽拉窄窗口/侧栏时缩略图内容先冻结跟随缩放、停止后再后台更新；官方 `.scale()` 支持缩放子树且文本按缩放尺寸清晰光栅化，无需位图快照 |
| 2026-12-24 | **交互优先与渐进加载规则（[规范 12](../standards/12-interaction-first.md)）**：用户动作第一供应——检测到用户动作时后台写盘/加载/预取/解析/解码暂停让位；先搭要显示的页面骨架，数据后台回填（重活留在后台线程，UI 帧不做 import/解码/写盘）；转场期间延迟缩略图绘制；长文档打开先首屏内容 → 首屏图片/徽标/网络图片/链接回填 → 下半按视口懒加载（不做整篇一次加载/排版）；Q-211 立项落地 | 所有者 2026-12-24 验收 Phase-21“丝滑秒进”后定调：来自 cc-haha 进入卡顿案例（同步读完整子目录节点+多文件写盘、整树过滤、转场每帧重绘缩略图、UI 线程 import）并要求覆盖长文档/图片/网络图打开 |
| 2026-12-24 | **Phase-21 数据目录分类 · 工作区移除级联 · 分层目录缓存 · 宫格进目录卡顿**（一轮 grilling「按推荐」确认；目录缓存与侧栏联动按所有者当日反馈修订）：保持 `%APPDATA%\Aimio-MD` 单根，分 `config.json` / `data/workspaces/<ws-hash>/<dir-hash>.json` 每目录节点 / `cache/{translation,remote-images,models-dev.json}`；译文缓存按工作区桶 `cache/translation/ws-<hash>/{free,model}/`（非工作区 `_loose/{free,model}/`；免费源与大模型质量不同，物理分域互不混用/回退），移除工作区删桶目录 + `recent` 前缀 + 该工作区节点目录 + 既有排序/访问记录；旧平铺缓存与旧整树快照一次性清理不迁移；设置页「存储与清理」分类占用/清除 + 译文缓存 90 天/200MB LRU，远程图片沿用 30 天/200MB；目录缓存改为每目录独立节点文件、节点自带直接子目录轻量摘要（目录数/文档数/首文档名），任意深度进入只读该目录自己的节点、缺失时只读本层+子目录摘要（不读子目录完整列表/孙层）、启动/添加不深扫、侧栏展开按需加载、文件操作增量刷新节点与父层摘要、快速打开/手动重扫按需全量扫描；宫格/列表页操作不联动侧栏（侧栏保持静止不刷新），侧栏操作仍联动宫格/文档；宫格卡顿先计时实测再修，转场期间实时页延迟缩略图并暂停预取、统一模型导入移后台线程 | 所有者 2026-12-24 反馈移除工作区后 `recent` 残留与缓存膨胀、整树快照方案深目录仍卡顿（改为按层读取）与宫格操作联动侧栏导致侧栏刷新；二次反馈进入仍停顿（同步读完整子目录节点+多文件写盘、可见树整树重过滤、转场每帧重绘矢量缩略图、缩略图导入在 UI 线程）；[方案](../plans/phase-21-cache-layout-and-workspace-tree.md) |
| 2026-12-24 | **Phase-20 编辑器强化**（三轮 grilling 按推荐确认）：M1 输入手感（定界符自动转换 `**粗**`/`*斜*`/`~~删~~`/`==高亮==`/`` `代码` ``、自动配对 `(` `[` `` ` `` `"` `'` `*` `_` `~` `=`、智能标点仅 `--`→`—` 与 `...`→`…`，链接与引号不转换；代码块/源码框仅括号配对；粘贴/IME/全角不触发；核心单事务一步撤销；`Config.input_assist` 总开关默认开放 设置›外观›文档）；M2 嵌套容器（列表项/引用/callout/脚注）内斜杠菜单与转换为/插入（核心可用性扩局部容器作用域、不脱出容器、不含容器内块级输入规则）+ `Definition` 编辑态按原文位置源码框（阅读保持隐藏）；M3 顶层块手柄/块菜单（上移/下移/复制 Markdown/删除块）/`Alt+↑/↓` 可录制，一步撤销；M4 顶层块拖拽排序（落点指示线/边缘自动滚动/Esc 取消/不可拖进容器）；**不做**：图片类编辑与 HTML 样式预览/远程图 GIF（随图片另开版）、多选块、属性面板、源码编辑器增强、1MB 性能、表格增强；决策记 [方案](../plans/phase-20-editor-strengthening.md) / [设计稿](../specs/phase-20/00-editor-strengthening.md) | 所有者 2026-12-24 三轮 grilling「按推荐」；编辑页基础（Phase-13）已闭环，本轮补写作手感、容器与定义缺口及块级重排 |
| 2026-12-23 | **Q-195 目录栏精修（所有者验收通过）**：头部三按钮升 `toolbar_button` 32 档（图标外框 18）；内容左右留白 18、取消标题层级缩进统一左对齐；默认 `muted_foreground`、仅当前项 `foreground`；滚动跟随改 200ms easeOutCubic 平滑（帧时钟驱动、用户滚动让位、`reduce_motion` 直落）；字号/行高随正文字号 `z` 与行距比缩放；悬浮面板阴影改应用层紧贴圆角自绘微影（cpui 元素 shadow 的 covered 角落方块在底角留方形残影；快照 0 补丁不改上游；实机反馈后由大扩散多层收紧为 2 层紧贴微影） | 所有者 2026-12-23 七项反馈；`Covered::span` 取证见 [方案](../plans/q-195-outline-panel-polish.md) §2/§3 |
| 2026-12-26 | **Q-201 拆分为 A/B 两轮 + 锚定输入浮层口径**：Q-201-A 落统一锚定输入浮层宿主并迁链接编辑/Callout 头部/代码语言三条；外点/Esc = 取消关闭并回焦编辑器，外点不穿透正文，提交失败保持打开，动效走 `panel`/`reduce_motion` 直显；只收锚定输入浮层，菜单/下拉/右键/模态留 Q-204；Q-201-B 紧接迁富编辑与源码共享的查找替换条（贴编辑区右上角） | 调研 34 F-01/F-02 + 现状核对（行内图片编辑条已在 Phase-22 取消、链接浮层已移除）；与现有数学浮层退出协议一致，避免各面板各造宿主；[Q-201 方案](../plans/q-201-unified-overlay-host.md) |
| 2026-12-26 | **Q-204-A 面板进出动效统一立项**（Phase 24 方案；两轮 grilling 按推荐确认）：本轮只收面板进入退出——菜单面板 / 弹层列表 / 选区工具栏 / 自绘模态接 `motion::panel`（opacity + 4px `slot` 滑入、模态遮罩淡入、关闭反向先播后清、`reduce_motion` 直显），不改指针与键盘语义；统一浮层宿主 G-01 评估为暂不并入（只收锚定输入浮层；菜单 / 下拉 / 模态保留各自状态、共享动效预设）；glide 高亮与光标、侧滑面板、白名单手写迁移、组件阶梯与守卫留 §3.1 backlog | 标准已立但面板仍瞬显、`slot` 仍为死代码；先取接入点集中、风险低、可目测的一类闭环；[方案](../plans/phase-24-q204-panel-motion.md) |
| 2026-12-26 | **Q-204-A 实现要点**：`motion::panel` 进度驱动 `opacity` + `slot(4px)`；关闭先播后清、淡出中禁输入、`is_open` 立即 false；cpui `animate_with` 首次见键即落 target，进场需先以 0 预热键（`entered` 标记 / 关闭态每帧预热）；静帧 `shot` 不适用动效，以 Harness 虚拟时间断言自验 | 实现中核对 cpui 源码得出；方案 §7 记实现落点 | [方案](../plans/phase-24-q204-panel-motion.md) |
| 2026-12-26 | **Q-204-B 动效出口收口立项**（Phase 24 方案）：把结构守卫白名单里最后三处手写 `animate_with`（侧栏树折叠、大纲跟随、阅读滚动）迁入 `ui::motion` 出口，守卫白名单收紧为出口自身；行为（时长 / 曲线 / 打断 / `reduce_motion`）不变；glide、SideSheet、组件阶梯、守卫扩展留 §3.1 backlog | 动效标准要求所有动效只经 `ui::motion`，但白名单仍豁免三个业务文件，时长 / 曲线散落；先收口出口、风险低、可自验；[方案](../plans/phase-24-q204-motion-outlet.md) |
| 2026-12-26 | **Q-204-B 实现要点**：`ui::motion` 增 `scroll_jump` / `scroll_follow` / `snap` 与 `SCROLL_FOLLOW_SECONDS`，共用 easeOutCubic 贝塞尔；三处调用方改走出口；删 `JUMP_DURATION`；守卫白名单只剩 `ui/motion/mod.rs`；Harness 虚拟时间断言时长档与中间值；门禁见 CHANGELOG | 行为逐字等价、出口唯一真源；方案 §6 记实现落点 | [方案](../plans/phase-24-q204-motion-outlet.md) |
| 2026-12-26 | **Q-204-C 颜色 token 守卫立项**（Phase 24 方案）：三处界面裸色收口——图片灯箱遮罩/前景进 `ui/tokens.rs`（`lightbox_scrim` / `lightbox_fg`）、查找当前命中色进 `preview/document_theme.rs`（`FIND_HIGHLIGHT_CURRENT`）；新增结构守卫 `ui_colors_come_from_tokens` 禁止页面/控件 `Color::hex` / `rgb` / `rgba`（白名单 token/主题/品牌/既有定稿装饰 owner，测试文件跳过）；SideSheet、`glide`、组件阶梯、截断 tooltip/aria 标签守卫留 backlog | 组件标准 §6 已立规则但三处业务文件仍裸色、§10 颜色守卫一直待补；接入点集中、风险低、可自验；SideSheet 无使用场景且官方 Sheet 路径已顺延 | [方案](../plans/phase-24-q204-color-token-guard.md) |
| 2026-12-27 | **Q-204-D 截断文本完整信息通道立项**（Phase 24 方案）：15 个文件 33 处 `.truncate()` 补全文 tooltip——纯展示文本链式 `.tooltip(...)`；交互覆盖层行（透明画布承接点击 + 兄弟文本：侧栏、大纲、标题栏路径段、面包屑根名/返回段、宫格列表行、自研下拉选项）改挂真实命中响应 `ui.tooltip(&hit/&response, …)`，文本只截断（首轮全挂文本被 cpui 当指针装饰截走点击路由，见方案 §7）；代理测试结果行保留 `tip` 非空时的结果提示覆盖；新增结构守卫 `truncated_text_keeps_full_tooltip`（语句含 `.truncate()` 必须含 `.tooltip(`，跳过测试文件与注释行，覆盖层文件列 `OVERLAY_OWNERS` 豁免）；SideSheet、`glide`、组件阶梯、`aria_label` 覆盖检查留 backlog | 组件标准 §3 已立「可截断文本保留完整信息通道」但 33 处截断多数无 tooltip、§10 截断 tooltip 守卫一直待补；提示层不改视觉、风险低、可自验；覆盖层回归用 Harness 点击类测试兜住 | [方案](../plans/phase-24-q204-truncation-tooltip-guard.md) |
| 2026-12-27 | **Q-204-F 列表时间列截断全文 + aria 标签守卫立项**（Phase 24 方案）：宫格列表整行唯一响应 tooltip 按指针所在列切换为修改/创建/访问完整时间（`time_texts`/`time_tip`，与显示共用 `time_label`，不拆覆盖层、不新增响应）；新增结构守卫 `focusable_controls_have_aria_labels`（`.focusable()` 同句必须含 `.aria_label(`，三处跨语句绑定白名单带原因）；SideSheet、`glide`、菜单高亮游走、组件阶梯评估留 §3.1 余项 | 关闭 Q-204-D 登记的时间列缺口与 §10 待补的 aria 覆盖检查；不新增响应、不改点击路由与视觉，风险低、可静态断言 | [方案](../plans/phase-24-q204-aria-time-tooltips.md) |
| 2026-12-27 | **Q-204-H 设置导航与快速打开高亮游走立项**（Phase 24 方案）：设置页左导航 `nav_row` 拆出共享高亮块（`settings-nav-highlight`，行内只留未选中悬停底色），快速打开弹层选中行改为共享块（`quick-open-highlight`，无结果 `snap_glide` 清零）；官方分段/tab 自带滑条不重复接入；新增 `sidebar_standard::settings_nav_highlight_glides_between_rows` 中帧断言；分段/tab/列表选中、编辑器光标与选区手柄、SideSheet、组件阶梯评估留 §3.1 余项 | 高亮游走第二批接入点；共享块沿用 Q-204-G 模式，不新增响应层、不改点击路由 | [方案](../plans/phase-24-q204-glide-navigation-rows.md) |
| 2026-12-26 | **Q-204-C 实现要点**：色值/alpha/使用点逐字搬移（视觉零变化）；守卫扫描 `src/**/*.rs` 跳过 `tests*.rs` / `*_tests.rs` 与注释行；白名单 = `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、前缀 `gallery/card/` | 与组件标准 §6 白名单逐项对应、不误伤测试断言；方案 §6 记实现落点 | [方案](../plans/phase-24-q204-color-token-guard.md) |
| 2026-12-27 | **Q-204-I 编辑器光标平滑游走立项**（Phase 24 方案）：富文本编辑页光标与源码编辑器光标 x/y 接 `motion::glide`（`richtext-caret-x`/`y`、`source-caret-x`/`y`）；IME 定位 `ime_caret` 与预编辑光标保持即时；选区矩形不接（无单一滑动端点）；`reduce_motion` 直达目标；补单测与像素级中间帧断言 | 统一动效标准 §3 光标平滑游走仍为待接入；先取编辑器光标（绘制层缓存坐标，不改命中/输入/几何），选区手柄无独立绘制点 | [方案](../plans/phase-24-q204-glide-editor-caret.md) |
| 2026-12-27 | **Q-204-I 实现要点**：`overlay.rs` 计算即时 `caret_anchor` 传给 `paint_caret`，平滑 `shown` 仅用于竖条绘制、`p.ime_caret` 用即时坐标；`editor/view/paint.rs` 抽出 `width_with`/`caret_target`，`paint_editor`/`paint_caret` 增平滑坐标；源码侧 `ui.font_system().measure` 与画布同口径；`app.editor_was_focused` 记录上一帧聚焦（`source_editor.focused` 每帧开头清零、绘制期恒 false，`editor_response` 是滚动容器响应不可用作聚焦判断） | 调试中实测首轮像素测试中间帧恒为终点，定位到聚焦态清零时序；方案 §2/§3 记实现落点 | [方案](../plans/phase-24-q204-glide-editor-caret.md) |
| 2026-12-27 | **Q-204-J 侧栏文件树选中高亮平滑游走立项**（Phase 24 方案）：侧栏文件树行选中高亮改共享块接 `motion::glide`（`sidebar-selected-block`），块在内容坐标系跨行滑、每行只画与本行相交的段（被行容器裁剪、不拦指针），随行滚动无需滚轮补偿；分组头（主页/资料库）当前分组底色保持即时；新增像素级中间帧测试断言旧行仍有段、新行未满、settle 后落新行 | 统一动效标准 §3 高亮行、§6 列表选中待办；Q-204 余项只剩 SideSheet 与组件阶梯评估 | [方案](../plans/phase-24-q204-glide-sidebar-row.md) |
| 2026-12-27 | **Q-204-J 实现要点**：`paint.rs` 增 `RowSelection { top, height }`，`render_row` 只画相交段（整块在行内才带圆角，跨行段直角）、悬停底色只在 `hovered && !row.selected` 时画、`selection.is_none() && row.selected` 分组头即时；`tree.rs` 用 `ui.local_mut("sidebar-row-heights")` 记上一帧行高求前缀和，选中索引只取 `Workspace`/`Entry` 行（根视图下「资料库」头先于树行命中），每帧写回本帧不可见行高为 `row_height` | 调试发现首个 `row.selected` 命中分组头导致块停顶；改为只追踪文件树行 | [方案](../plans/phase-24-q204-glide-sidebar-row.md) |
| 2026-12-27 | **Q-204-K 组件阶梯逐项评估与原生控件无障碍名称收口立项**（Phase 24 方案）：逐项评估 G-02 焦点环 / G-03 行布局 / G-04 按钮 / G-06 无障碍名称并落结论；补齐设置页空文本原生开关/下拉的 `.aria_label` 与语句级守卫；新增原生开关键盘焦点像素断言；SideSheet 评估当前无使用场景不建 | 组件标准 §9 多项长期标「评估中」、§10 无障碍标签待补；SideSheet 无调用方且官方 Sheet 路径已顺延；原生控件经 theme 达标、仅缺读屏名称，改动集中可静态断言；[方案](../plans/phase-24-q204-component-ladder.md) |
| 2026-12-27 | **Q-204-K 实现要点**：5 个设置文件为空文本 `ui.switch`/`ui.select` 补 `aria_label`（语言 select、hide-sidebar/reduce-motion/scroll-sync/status-bar 开关、模型开关、供应商开关、代理开关、翻译 select 与 disable-reasoning 开关）；守卫 `settings_native_controls_have_accessible_names` 扫 `src/settings` 语句；`input_focus_style` 加原生开关 1px accent 发丝环断言；SideSheet 评估不建（§5 记结论）、按钮不另造包装入口、G-03/G-04 尺寸状态测试留测试债务 | 视觉与交互语义零变化；方案 §2/§3 记结论与落点 | [方案](../plans/phase-24-q204-component-ladder.md) |

| 2026-12-27 | **Q-204-F ~ K 验收通过并重建安装版**：所有者全部验收通过；安装版重建 `dist\aimio-md-0.1.0-setup.exe` 8,384,366 B（0.1.0 未升）；Q-204 余项全部闭环，下一项按 §3.1 顺序取 | 所有者 2026-12-27 通知验收通过并要求构建安装版 | — |

| 2026-12-27 | **Q-218 修复审计 37 可删/可简化项**：编号 1–11 + 未编号小项清理（删 `examples/wysiwyg_lab` 与 `motion_lab`、`diagram_theme`、`style_key`、两个 `version` 字段；app 直接依赖 -3；`ui/motion` 包装收口；`path_norm` 下沉 `aimio-workspace::path`；`normalize_config_paths` 抽 `dedupe_paths`；`OpenMenu` 抽 `opened`；`anchor_overlay` 枚举 Hash 去 `motion_key`；nav 循环直取 `section.label()`；`quick_open` 去 allow；`links` 归约）；编号 12（`projection.rs` 参数 struct，Nice/可选）未做留待单独 Q | 无行为变化、无新增依赖；fmt/clippy/test/门禁通过，实现完成待所有者验收 | [调研 37](../research/37-ponytail-audit-2026-12-27.md) |

| 2026-12-27 | **Q-218 验收通过并重建安装版**：所有者 2026-12-27 通知验收通过；release 构建（3m56s）→ ISCC（4.539s）→ `dist\aimio-md-0.1.0-setup.exe` 8,378,659 B（0.1.0 未升）；Q-218 封存，编号 12（`projection.rs` 参数 struct，可选）留作后续 Q | 所有者 2026-12-27 通知验收通过 | [调研 37](../research/37-ponytail-audit-2026-12-27.md) |

| 2026-12-27 | **Q-219 修复审计 38 全部发现**：编号 1–10 全做（折叠源码块判断去循环内全树查找、查找高亮按块几何视口预筛、`modified_since` 拒绝正例测试、`DocumentColors` 零读字段清理、死导出删除、路径归一/折叠与 `same_path_resolved` 单一实现（依赖方向 workspace→translate，实现在 translate、workspace 重导出）、`folder_accessed` 过期与条数封顶、update `.part` 清扫、`bg_pool` panic 留痕、`workspace_root_for*` 骨架合并） | 无 UI/行为变更、无新增依赖；fmt/clippy/test/门禁通过，实现完成待所有者验收 | [调研 38](../research/38-ponytail-audit-2026-12-27.md) |

| 2026-12-27 | **Q-219 验收通过并重建安装版**：所有者 2026-12-27 通知验收通过；release 构建（3m51s）→ ISCC（4.589s）→ `dist\aimio-md-0.1.0-setup.exe` 8,382,070 B（0.1.0 未升）；Q-219 封存 | 所有者 2026-12-27 通知验收通过 | [调研 38](../research/38-ponytail-audit-2026-12-27.md) |

| 2026-12-27 | **Q-220 验收通过并重建安装版**：所有者 2026-12-27 通知验收通过（含补齐所见即所得光标按落点字号自适应高度）；release 构建（3m46s）→ ISCC（4.16s）→ `dist\aimio-md-0.1.0-setup.exe` 8,384,761 B（0.1.0 未升）；Q-220 封存 | 所有者 2026-12-27 通知验收通过 | [方案](../plans/q-220-ui-interaction-polish.md) |
| 2026-12-28 | **Phase-26 质量债轮定项**（两轮 grilling 按推荐确认）：拆两轮 **Q-223 测试并行恢复 → Q-224 长函数清理**；Q-223 验收 = 本地与 CI 全量测试默认并行（去 `--test-threads=1`）+ 连续多次并行全绿；Q-224 范围 = 冒头优先（最长函数与贴门禁顶文件）再余量按「一个函数一提」分批、收不完登记去向；两项不改用户可见行为、验收后不重建安装版 | 承接 CONTEXT 移交与 Phase-25 不做清单；并行恢复降低后续每轮全量验证固定成本，长函数清理消除门禁贴顶压力；拆两轮便于独立验收与控体量（[方案](../plans/phase-26-quality-debt.md)） | — |
| 2026-12-28 | **Q-224 实现完成待验收**：重扫勘误 27 个 200+ 函数 / 7 个 300+ / 9 个 ≥590 文件；拆完 6 个 ≥300 函数（`lookup` 保留查表豁免）、外移 9 个贴顶文件、另拆 4 个余量函数；未清 17 个 200~299 登记 §3.1 去向 | 纯行为等价重构，不改 UI/CLI 行为、无新依赖；按方案不重建安装版（[方案](../plans/phase-26-quality-debt.md)） | — |
| 2026-12-28 | **Q-224 验收通过**：所有者 2026-12-28 通知验收通过；封存（无安装版，0.1.0 未升）；Phase-26 质量债轮收口（Q-223/Q-224 均验收） | 所有者 2026-12-28 通知验收通过 | [方案](../plans/phase-26-quality-debt.md) |
| 2026-12-28 | **更新检测代理 403 修复与启动更新提示（所有者验收通过；暂不推送；安装版已重建）**：`aimio-update` 新增 `fetch_latest_resilient`（短超时直连优先 → 失败且配置代理时回退代理；避开共享代理出口的 `api.github.com` 匿名限流 403），`settings_update::start_check` 改用；下载仍走 `effective_proxy`；启动自动检查发现新版本改为 toast 提示（无更新/失败仍静默），i18n 文案同步；单测 `resilient_fetch_prefers_direct_then_falls_back_to_proxy`、`newer_release_is_offered` 更新；提交 `551c315`（仅本地，未推送）；版本号仍 0.1.1（未另升）；验收后安装版重建 `dist\aimio-0.1.1-setup.exe` 8,440,380 B（2026-12-28 11:25:22）；经验 P-074 | 所有者反馈：开代理检测更新 403、关代理下载不动、需手工切换代理妥协；并询问启动自动检测是否存在（已有但此前静默 + 403 失败不可见）；2026-12-28 通知验收通过并要求暂不推送 | [ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) |
| 2026-12-28 | **Phase-27 文档阅读偏好验收通过并重建安装版**：所有者 2026-12-28 实机验收通过；Q-225-A/B 全部落地（默认显示/排版档位与自定义步进器/段落间距/文档与代码字体下拉与即时热切换/代码默认 13-20-350/配置 v8 迁移/设置页顺序调整）；cpui 快照运行时换字体桥接与上游候选已记快照说明；自动验证全绿（fmt/clippy/全量测试/check-size/check-secrets/govern verify）；安装版重建 `dist\aimio-0.1.1-setup.exe` 8,490,647 B（版本 0.1.1 未升；仅本地，未推送） | 所有者 2026-12-28 实机验收通过（指示不升版本、暂不推送） | [方案](../plans/phase-27-document-appearance-prefs.md) |
| 2026-12-28 | **Q-226 实现完成待验收**：代码块折叠（统一 `motion::fold`）与顶栏去常态底/去分隔线/文案图标互换、代码家族悬停焦点环、Mermaid 统一卡片（含横滚与放大）；方案 §7 开放问题按默认执行、仍待确认；门禁全绿，待所有者实机验收后重建安装版（0.1.1 未升；未推送） | 按所有者 6 条要求落地；后端优先、无新依赖；细节在 CHANGELOG | [方案](../plans/q-226-code-block-mermaid-chrome.md) |
| 2026-12-28 | **Q-226 验收通过并重建安装版**：所有者实机验收通过（含反馈修正：编辑页 Mermaid 源码同卡内联展开、代码块/宽表横滚容器贴块底）；自动验证全绿；release 构建（4m03s）→ ISCC（5.093s）→ `dist\aimio-0.1.1-setup.exe` 8,501,150 B（0.1.1 未升；仅本地，未推送）；Q-226 封存 | 所有者 2026-12-28 通知验收通过 | [方案](../plans/q-226-code-block-mermaid-chrome.md) |
| 2026-12-29 | **Phase-28 多格式内容查看验收通过并重建安装版**：所有者 2026-12-29 实机验收通过；Q-227~Q-229 全部落地（格式模型/设置显示弹窗/多格式浏览面与图片缩略图/文本·代码只读查看器/图片只读查看器/只读门控）；自动验证全绿（fmt/clippy/全量 117 targets 1357 passed/check-size/check-secrets/govern verify）；release 构建（3m55s）→ ISCC（4.229s）→ `dist\aimio-0.1.1-setup.exe` 8,497,720 B（0.1.1 未升；仅本地，未推送）；Phase-28 封存 | 所有者 2026-12-29 通知验收通过（指示不升版本、未要求推送） | [方案](../plans/phase-28-multi-format-viewing.md) / [报告](../specs/phase-28/report.md) |
| 2026-12-28 | **v0.1.1 发布**：所有者要求推送并发布 v0.1.1；workspace 版本 0.1.0→0.1.1（`Cargo.toml`/`Cargo.lock`/exe 资源 0.1.1）；修复首轮 CI 暴露的 `aimio-workspace` 8.3 短名 TEMP 测试假设（`7a67e3d`，P-073）；main CI `52210815813` 全绿（默认并行 test 首验 Q-223）；tag `v0.1.1` 触发 Release `52212161375` 成功，发布 [Aimio v0.1.1](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)（正式版）资产 `aimio-0.1.1-setup.exe` 8,424,027 B，`sha256:ad0dd383…ba580d2e` | 所有者 2026-12-28 明确要求推送并发布 v0.1.1（版本号升级经所有者明确通知） | — |
| 2026-12-29 | **v0.1.2 发布与发布日志机制上线**：所有者验收 Q-230 通过后要求推送、CI 绿后打 tag 发布 v0.1.2；workspace 版本 0.1.1→0.1.2（`Cargo.toml`/`Cargo.lock`/exe 资源 0.1.2）；**发布日志机制**（所有者要求：以后每版发布编写发布日志，新增项/修复项/优化项分节、按实际取舍）——`release.yml` 存在 `.github/release-notes/{tag}.md` 时用作 Release body、否则回落 `--generate-notes`；本地门禁全绿（1385 passed）+ 本地安装版 `dist\aimio-0.1.2-setup.exe` 8,501,318 B（0.1.2）；main CI `52350886481` 全绿；tag `v0.1.2`（`f0b392f`）触发 Release `52353449424` 成功（10m52s），发布 [Aimio v0.1.2](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)（正式版，body 为手写发布日志）资产 8,481,585 B，`sha256:e441e526…3c541`；推送经本机代理 7897（直连 reset） | 所有者 2026-12-29 通知 Q-230 验收通过并明确要求推送、CI 绿后打 tag 发布 v0.1.2（版本号升级经所有者明确通知） | — |

## 5. 风险登记簿（仅保留活跃风险）

| 风险 | 等级 | 对策 |
|---|---|---|
| cpui 0.x 迭代快、API 可能破坏（当前 path 快照 0.4.3、0 补丁） | 高 | 接触面收在 `aimio-app` 一层；升级 = 替换 `third_party/cpui` + 门禁 + 独立提交；关键用法以官方 doctest 为准并沉淀 pitfalls |
| 自绘画布宽度依赖 `available_width` 首 pass 回退（窗口化高度回填振荡） | 中 | 折行/表格/代码宽度显式用 `content_width`，新增画布先评估窗口化回填稳定性；回归在 `workspace/panes_tests.rs` |
| 长文档窗口化高度粗估（HTML/表格/图片） | 中 | 内容哈希缓存 + 后台线程 + `ui.waker()`；编辑/跳转锚定优化在 §3.2；长文档 perf 基准守卫 16.7ms |
| 大代码块编辑重排接近帧预算（85KB `wysiwyg_code` type p95 ~13.4ms / 16.7ms） | 中 | 行级增量高亮 + 代码行单行快路径已落地；编辑热路径改动必须跑 `cargo xtask selfcheck --perf`；更大代码块或慢机再评估块内窗口化（[P-056](../../../.agents/pitfalls/P-056-large-code-block-edit-frame-budget.md)） |
| 自研源码编辑器维护面（输入法/选区/撤销/虚拟滚动/性能） | 中 | 模型/排版/着色纯逻辑单测 + Harness 行为测试 + 性能基准；范围外功能顺延 backlog |
| 所见即所得：富模型↔Markdown 往返保真/覆盖与编辑层复杂度 | 高 | ADR-0013：顶层块原字节保留 + 编辑块规范化序列化；W0 语料往返门先行；块级缓存/窗口化；Harness/布局/性能基准；不通过先报所有者再调整 |
| 统一排版基座（触及阅读/翻译/编辑/缩略图核心路径） | 中（已迁移完成） | ADR-0015/0016/0017 与结构守卫固化：旧预览回退与编辑专用排版层已删除；后续新能力只经基座命中/查询/事务接入（[M4d 报告](../specs/phase-12/m4d-report.md)） |
| 所见即所得新交互依赖 cpui 浮层、裁剪与输入能力 | 中 | 新交互前核对 cpui 官方能力并优先现成机制；不成立先报所有者再定退化方案并登记边界；每批 Harness + 200KB perf 回归 |
| 自研覆盖度与质量（高亮/TeX/Mermaid/SVG 子集） | 中 | 设计稿定子集边界、子集外回退、样本覆盖、按批适配并测试；扩展按 backlog |
| cpui 能力缺口影响复刻保真度 | 中 | [ADR-0001](../adr/ADR-0001-cpui-replatform.md) 登记降级形态与收敛条件；渲染升级参考 plinth（Winc 只读） |
| 许可合规（plinth Apache-2.0、Winc GPL-3.0 只读、KaTeX 字体 OFL） | 中 | 按 [standards/03](../standards/03-security.md) 登记声明文件；提交前人工复核来源与 check-secrets |
| 逻辑层与原版漂移（双仓并行演化） | 低 | 迁入即冻结；跨仓同步走显式 diff；漂移处登记 ADR |
| 快速打开全量内存匹配（每工作区扫描上限 50k 条）超 8ms/次预算；IME 组合输入 Enter 误触发 | 中 | `aimio-workspace::quick_open` 纯函数单测 + 50k 实测；复用 cpui TextInput 并按官方组合态跳过 Enter；超预算先缓存/索引再考虑后台线程（[Phase-17 风险](../plans/phase-17-home-and-quick-open.md) §6） |
| Phase-20 输入自动辅助误触发 / 嵌套容器转换往返保真 / 块拖拽依赖 cpui 指针与长文档估算 | 中 | 已随 M1~M4 收口：仅 ASCII 单字符键入触发并排除代码/源码框 + 总开关；M2 核心可用性矩阵与往返语料通过；拖拽核对 cpui `ui.grab`/指针事件并按 `LaidDoc` tops 落点、边缘自动滚动（[Phase-20 风险](../plans/phase-20-editor-strengthening.md) §6） |
| Phase-20 覆盖层大文档滚动余量（`wysiwyg_1m` heavy 约 48~49ms / 阈值 50ms） | 中低 | 覆盖层按钮/指示线固定 widget id（P-059），菜单与 tooltip 仅需要时调用；新增每帧覆盖层前先跑 1MB 基准；若后续做拖拽动效浮卡须先复核该基准 |
| Phase-28 多格式查看：格式范围放宽触碰扫描/过滤/目录缓存/计数/纸源/只读门控与图片缩略内存 | 中 | 格式表单一真源（`aimio-config`）+ 与 `file_kind` 对齐测试；`dir_view` 节点版本升 5；图片缩略后台解码、限可见行、代次失效；只读门控集中谓词与行为测试；未开放格式不扫描不显示（[ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)） |
| Phase-21 分层目录节点缓存漂移 / 缓存路径口径切换 | 中 | 远程/外部改动由手动重扫与快速打开按需全量扫描兜底并作废旧两层缓存；旧平铺译文缓存与旧整树快照一次性清理（可重建）；仅含子目录的目录按可能含文档保守显示，子目录首文档按名称序；转场期间缩略图延迟到转场结束后淡入；外部监听顺延 backlog |

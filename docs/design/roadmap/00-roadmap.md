# 路线图：总览

- 状态：维护中（唯一进度看板）
- 日期：2026-12-31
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
6. **强制限制（2026-12-22）**：本页任何表格/区块的状态格只允许「一句话目标 + 状态结论（+ 日期）+
   文档链接」；禁止写入实现过程、文件/函数清单、参数/数值/性能数据、测试条数、命令输出、截图、
   提交哈希、逐项自测与验收复盘。细节只能进 `CHANGELOG.md`、设计稿、阶段报告、`.agents/CONTEXT.md`
   或 git 历史。违反的新条目直接打回，下一轮开工先清理本页。

## 1. 任务看板

### 1.1 当前里程碑（`v0.1.6`）

**进行中**

| 编号 | 任务（一句话目标） | 交付形态 | 自验方式 |
|---|---|---|---|
| — | （暂无） | — | — |

**已完成 / 已验收 · 近期（2026-12-21 ~ 2027-01-01）**

| 日期 | 范围 / 一句话结论 | 文档 |
|---|---|---|
| 2027-01-02 | Q-253 升级 cpui 快照 `v0.4.3` → `v0.5.0`（快照替换、本地补丁重放、lock 与文档同步、测试适配）；门禁全绿、自检图重拍目视正常，实机走查待所有者确认 | [调研 48](../research/48-cpui-0.5.0-upgrade-evaluation.md) / [快照说明](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md) |
| 2027-01-02 | **v0.1.6 发布**（0.1.5→0.1.6；含 Phase-30 Markdown 笔记方言与 CJK 定界符、启动链路 WikiLink 扫描修复；完整见发布日志） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.6) / [发布日志](../../../.github/release-notes/v0.1.6.md) |
| 2027-01-01 | 启动链路修复：打开文档首帧不再递归扫描文档所在目录（WikiLink 回归）；所有者实机验收通过 | — |
| 2027-01-01 | Phase-30 Markdown 笔记方言与 CJK 定界符（WikiLink、Obsidian 图片嵌入、行内标签、`[TOC]`、CJK A3 补齐）；所有者验收通过，随 v0.1.6 发布 | [方案](../plans/phase-30-markdown-dialects.md) / [设计稿 00](../specs/phase-30/00-markdown-dialects.md) / [阶段报告](../specs/phase-30/report.md) |
| 2027-01-01 | **v0.1.5 发布**（0.1.4→0.1.5；含 Phase-29 源码单一真源与统一编辑坐标、Q-252 审计 47 修复；完整见发布日志） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5) / [发布日志](../../../.github/release-notes/v0.1.5.md) |
| 2027-01-01 | Phase-29 源码单一真源与统一编辑坐标（M1~M4 + 验收后修复：双击展开不跳与 fold 动效、取消不可编辑对象单击环）；所有者验收通过，随 v0.1.5 发布 | [方案](../plans/phase-29-unified-source-truth.md) / [设计稿 00](../specs/phase-29/00-unified-source-truth.md) / [ADR-0026](../adr/ADR-0026-source-text-single-truth.md) |
| 2027-01-01 | Q-252 修复审计 47 全部 14 条发现（5 Must / 6 Should / 3 Nice）；所有者验收通过，安装版已重建 | [调研 47](../research/47-ponytail-audit-2027-01-01.md) |
| 2026-12-31 | Q-251 文件夹卡片盖板（玻璃前片）透明渐变修复；所有者实机验收通过 | [gallery-cards](../ui/gallery-cards.md) |
| 2026-12-31 | Q-247 ~ Q-250 修复审计 45 全部 44 条发现（6 Must / 12 Should / 2 Nice + 附录 24）；所有者验收通过 | [调研 45](../research/45-ponytail-audit-2026-12-30.md) |
| 2026-12-31 | **v0.1.4 发布**（0.1.3→0.1.4；手动发布，GitHub Actions runner 队列阻塞） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.4) / [发布日志](../../../.github/release-notes/v0.1.4.md) |
| 2026-12-30 | Q-240 / Q-241 Markdown 语法覆盖修复批与验收反馈二批；验收通过（遗留：`![[...]]`/`<details>`、笔记方言 B2~B8、D2 维护入口待裁决） | [调研 44](../research/44-syntax-coverage-inventory.md) |
| 2026-12-30 | Q-242 双栏源码编辑 → 预览同步；验收通过 | [方案](../plans/q-242-split-source-preview-sync.md) |
| 2026-12-30 | Q-243 含大量 SVG 的文件夹宫格缩略卡片闪烁修复（随 Q-244 统一管线收口）；验收通过 | — |
| 2026-12-30 | Q-244 宫格缩略图统一低清管线；验收通过 | [方案](../plans/q-244-gallery-thumb-pipeline.md) |
| 2026-12-30 | Q-245 预览页图片交互、放大查看器升级与预览右键菜单；验收通过（批注拆 Q-246 待确认） | [方案](../plans/q-245-preview-image-viewer-and-context-menu.md) |
| 2026-12-30 | Q-239 修复审计 43 全部 44 条发现；验收通过 | [调研 43](../research/43-ponytail-audit-2026-12-30.md) |
| 2026-12-30 | 侧栏微调：详情首行首字母彩标与下方文件夹图标竖向对齐；验收通过 | — |
| 2026-12-30 | Q-238 预览 / 编辑体验修复批次；验收通过，随 v0.1.3 发布 | [方案](../plans/q-238-preview-edit-bugfix.md) |
| 2026-12-30 | **v0.1.3 发布**（0.1.2→0.1.3） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.3) / [发布日志](../../../.github/release-notes/v0.1.3.md) |
| 2026-12-29 | Q-237 侧栏滚动容器化与树区头部留白；验收通过 | [方案](../plans/q-237-sidebar-scroll-container.md) |
| 2026-12-29 | Q-236 顶栏与侧栏视觉微调（含胶囊压线修复、刷新只扫当前工作区）；验收通过 | — |
| 2026-12-29 | Q-235 图标体系统一·第一步（含审计 41 收口）；验收通过 | [icon-system](../ui/icon-system.md) / [调研 41](../research/41-ponytail-audit-2026-12-29.md) |
| 2026-12-29 | Q-234 工作区详情首行调整；验收通过 | [方案](../plans/q-234-workspace-detail-header-pill-toolbar.md) |
| 2026-12-29 | Q-233 工作区彩色标识与切换下拉；验收通过 | [方案](../plans/q-233-workspace-color-badges-and-switcher.md) |
| 2026-12-29 | Q-232 左上导航按钮组与页面历史；验收通过 | [方案](../plans/q-232-topbar-nav-buttons-and-history.md) |
| 2026-12-29 | Q-231 侧栏交互改造；验收通过 | [方案](../plans/q-231-library-chevron-and-workspace-detail-sidebar.md) |
| 2026-12-29 | Q-230 修复审计 40 全部 12 条发现；验收通过，随 v0.1.2 发布 | [调研 40](../research/40-ponytail-audit-2026-12-29.md) |
| 2026-12-29 | Phase-28 多格式内容查看（Q-227 ~ Q-229）；验收通过 | [方案](../plans/phase-28-multi-format-viewing.md) / [报告](../specs/phase-28/report.md) / [ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md) |
| 2026-12-29 | 调研 42 PDF 内容查看方案评估定稿；立项 ⏳ 顺延 | [调研 42](../research/42-pdf-viewing-evaluation.md) |
| 2026-12-29 | **v0.1.2 发布**（0.1.1→0.1.2；发布日志机制上线） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2) / [发布日志](../../../.github/release-notes/v0.1.2.md) |
| 2026-12-28 | Q-226 代码块与 Mermaid 卡片外观与交互统一；验收通过 | [方案](../plans/q-226-code-block-mermaid-chrome.md) |
| 2026-12-28 | Phase-27 外观 › 文档阅读偏好（Q-225-A/B）；验收通过 | [方案](../plans/phase-27-document-appearance-prefs.md) |
| 2026-12-28 | 更新检测代理 403 修复与启动更新提示；验收通过 | [ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) / [P-074](../../../.agents/pitfalls/P-074-github-api-anonymous-ip-rate-limit-behind-proxy.md) |
| 2026-12-28 | Q-224 长函数清理（Phase-26）；验收通过，余项见 §3.1 | [方案](../plans/phase-26-quality-debt.md) / [调研 33](../research/33-ponytail-audit-2026-12-24.md) |
| 2026-12-28 | Q-223 测试并行恢复（Phase-26）；验收通过 | [方案](../plans/phase-26-quality-debt.md) |
| 2026-12-28 | 宫格返回目录后重开同一文档预览白屏修复；验收通过 | — |
| 2026-12-28 | Q-222 修复审计 39 全部发现；验收通过 | [调研 39](../research/39-ponytail-audit-2026-12-27.md) |
| 2026-12-28 | **v0.1.1 发布**（0.1.0→0.1.1） | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1) |
| 2026-12-27 | Q-204-A ~ K 统一标准体系、动效/高亮/光标/截断/无障碍护栏；验收通过 | [组件标准](../ui/component-standards.md) / [动效标准](../ui/motion-standards.md) / [动作标准](../ui/action-standards.md) |
| 2026-12-27 | Q-201-A/B 锚定输入浮层宿主与查找替换条迁入；验收通过 | [方案](../plans/q-201-unified-overlay-host.md) |
| 2026-12-27 | Q-220 交互与视觉反馈修复；验收通过 | [方案](../plans/q-220-ui-interaction-polish.md) |
| 2026-12-27 | Q-219 / Q-218 / Q-217 修复审计 38 / 37 / 36；验收通过 | [调研 38](../research/38-ponytail-audit-2026-12-27.md) / [调研 37](../research/37-ponytail-audit-2026-12-27.md) / [调研 36](../research/36-ponytail-audit-2026-12-26.md) |
| 2026-12-27 | Q-206 T2 域命令与 T3 GUI-bridge、Q-205-A/B 动作注册表统一与 CLI 主功能命令化；验收通过 | [方案](../plans/phase-25-action-registry.md) |
| 2026-12-27 | Q-221 正名 Aimio、应用内更新接线、Windows CI 与 v0.1.0 测试版发布；完成并发布 | [GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0) / [ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) |
| 2026-12-26 | Phase-23 页面边界与预览唯一基准、分栏左右滚动跟随修复；验收通过 | [方案](../plans/phase-23-page-boundary-and-preview-baseline.md) / [设计稿 00](../specs/phase-23/00-unified-preview-baseline.md) / [ADR-0023](../adr/ADR-0023-single-live-document-preview-baseline.md) |
| 2026-12-26 | Phase-22 编辑器媒体块交互；验收通过 | [方案](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md) |
| 2026-12-25 | Q-215 修复审计 35 + 顺手项、Q-216 文件夹卡计数、Q-214 缩略首页余量与远程徽标、Q-213 缓存映射列表与属性图标、Q-211 长文档渐进加载、Q-212 改宽缩略图冻结缩放；验收通过 | [调研 35](../research/35-ponytail-audit-2026-12-25.md) / [方案 q-211](../plans/q-211-long-document-progressive-load.md) / [方案 q-214](../plans/q-214-thumb-preview-margin-and-remote-badges.md) / [方案 q-213](../plans/q-213-cache-mapped-list-and-tree.md) |
| 2026-12-24 | Phase-21 数据目录分类与清理 / 工作区移除级联 / 分层目录缓存 / 宫格进目录卡顿、Phase-20 编辑器强化、Q-198 ~ Q-200 基础编辑闭环、Q-204 统一标准体系；验收通过 | [方案 Phase-21](../plans/phase-21-cache-layout-and-workspace-tree.md) / [方案 Phase-20](../plans/phase-20-editor-strengthening.md) / [调研 33](../research/33-ponytail-audit-2026-12-24.md) |
| 2026-12-23 | Q-194 ~ Q-196 宫格即时布局 + 目录栏精修 + 图片扁平化与 SVG 完整解码、Phase-18 纯后端内核下沉 + 核心 CLI 化、Phase-17 主页重设计与快速打开、Phase-8 侧栏分组与右栏强绑定（含 Q-186 ~ Q-188）、门面 crate 退役、Q-189 设置页动效；验收通过 | [ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](../research/31-svg-rendering-gap.md) / [方案 Phase-18](../plans/phase-18-backend-core-portability.md) / [报告](../specs/phase-18/report.md) / [ADR-0019](../adr/ADR-0019-backend-core-portability.md) / [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) / [方案 Phase-17](../plans/phase-17-home-and-quick-open.md) / [设计稿 00](../specs/phase-17/00-home.md) / [设计稿 01](../specs/phase-17/01-quick-open.md) / [方案 Phase-8](../plans/phase-8-sidebar-sections.md) / [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md) / [ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) / [方案 Q-189](../plans/q-189-settings-motion-and-nav-width.md) |
| 2026-12-22 | Phase-16 宫格 / 列表视图与排序、Phase-15 后端域下沉 P2~P4、Phase-14 `aimio-workspace`、Phase-13 统一基座上的编辑页体验回归、Q-185 修复审计 28；验收通过 | [方案 Phase-16](../plans/phase-16-gallery-list-view.md) / [报告](../specs/phase-16/report.md) / [方案 Phase-15](../plans/phase-15-backend-remaining.md) / [报告](../specs/phase-15/report.md) / [方案 Phase-14](../plans/phase-14-workspace-backend.md) / [报告](../specs/phase-14/report.md) / [方案 Phase-13](../plans/phase-13-editor-experience-restore.md) / [报告](../specs/phase-13/report.md) / [调研 28](../research/28-ponytail-audit-2026-12-22.md) |
| 2026-12-21 | Phase-12 统一 Markdown 排版基座、Q-166 ~ Q-171（含 cpui 0.4.3 升级、审计 27）；验收通过 | [分层设计](../specs/phase-12/01-md-backend-layering.md) / [M4c 报告](../specs/phase-12/m4c-report.md) / [M4d 报告](../specs/phase-12/m4d-report.md) / [调研 26](../research/26-cpui-0.4.3-upgrade-evaluation.md) / [调研 27](../research/27-ponytail-audit-2026-12-21.md) |

**已完成 · 更早归档（2026-12-12 ~ 20；逐项详情见 CHANGELOG 与对应阶段报告/调研）**

| 时间 | 已完成 |
|---|---|
| 2026-12-17 ~ 20 | Phase-9 ~ 11（自研源码编辑器 / 所见即所得编辑器及完善）；Q-154 ~ Q-165（图片按显示尺寸解码与缩略图按需加载、首个可安装版本与外部打开、设置显示与格式筛选、顶栏清理、模型目录懒加载、审计 20/23/25 修复、cpui 0.4.0 升级与官方优先对齐、图片/徽标识别与圆角） |
| 2026-12-15 ~ 17 | Phase-1 ~ 7（UI 精修 / 动效标准库与布局过渡 / Markdown 能力升级 / 阅读布局与滚动 / i18n 与主题对齐 / 阅读体验精修 / 宫格矢量缩略图）；Q-118 ~ Q-153 早期 Q 批次（审计 13/15/16/18 修复、渲染/交互/缩略图/页面转场、Mermaid 圆角、脚注/任务/高亮） |
| 2026-12-12 ~ 15 | 治理 T2 对齐与 M0 ~ M6 基础版（初版 UI 未过验收，由 Phase-1 重做接替）；Q-079 ~ Q-114 早期 Q 批次（宫格精修、审计 08/10 修复、交互细节、i18n/API 债务） |

### 1.2 已发布里程碑摘要

- **v0.1.6（2027-01-02）**：自 v0.1.5 以来的累计交付（Phase-30 Markdown 笔记方言：WikiLink 双链、Obsidian 图片嵌入、行内标签、`[TOC]` 目录块、CJK 括号边界强调、导出与往返保留方言；启动链路修复：无 WikiLink 文档不再递归扫描目录、文件表按根缓存）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.6)、[发布日志](../../../.github/release-notes/v0.1.6.md)。
- **v0.1.5（2027-01-01）**：自 v0.1.4 以来的累计交付（Phase-29 源码单一真源与统一编辑坐标：统一 `TextDoc`/源字节坐标/源码卡展开与 fold 动效/手势收敛/语法标记固定/分栏选区同步/增量重解析；Q-252 审计 47 全部 14 条修复）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5)、[发布日志](../../../.github/release-notes/v0.1.5.md)。
- **v0.1.4（2026-12-31）**：自 v0.1.3 以来累计交付（Markdown 语法覆盖 Q-240 / Q-241、双栏源码→预览同步 Q-242、宫格缩略图统一管线 Q-243 / Q-244、预览图片交互与放大查看器 Q-245、审计 43 全部发现、审计 45 全部 44 条 Q-247 ~ Q-250）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.4)、[发布日志](../../../.github/release-notes/v0.1.4.md)。
- **v0.1.3（2026-12-30）**：自 v0.1.2 以来的累计交付（侧栏与工作区导航改造 Q-231 ~ Q-234、图标体系统一第一步、顶栏与侧栏微调、侧栏滚动容器化、预览 / 编辑体验修复批次、译文缓存写失败修复）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.3)、[发布日志](../../../.github/release-notes/v0.1.3.md)。
- **v0.1.2（2026-12-29）**：自 v0.1.1 以来的累计交付（Phase-27 文档阅读偏好与字体切换、Q-226 代码块与 Mermaid 卡片统一、Phase-28 多格式内容查看、更新检测 403 修复与启动更新提示、Q-230 审计 40 修复 + CLI 小能力；发布日志机制上线）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)、[发布日志](../../../.github/release-notes/v0.1.2.md)。
- **v0.1.1（2026-12-28）**：自 v0.1.0 以来的累计交付整合发布（Q-205-A/B、Q-206、Q-222、同文档重开修复、Q-223、Q-224）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)。
- **v0.1.0 测试版（2026-12-27）**：正名为 Aimio，应用内更新接线（发布列表接口兼容 prerelease）；[GitHub Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0)（prerelease）。

## 2. 工作单元：双轨（判定标准，详见 [standards/08 §2](../standards/08-ai-collaboration.md)）

**判定**：满足任一 → 必须 **Phase**（架构级变更 / 高风险 / 新依赖引入 / 跨阶段影响）；其余所有者
指派任务 → 默认 **Q**。

### 2.1 Phase 轨（重流程）

1. **文档定稿**：phase 合同与设计稿定稿；满足 ADR 门槛的取舍写 ADR（[adr/README.md](../adr/README.md)）。
2. **实现**：遵守 `standards/02`、`05`、`06` 与「产品流程先行」（[standards/08 §3](../standards/08-ai-collaboration.md)）。
3. **验收**：逐条执行验收场景，结果写入《阶段进度报告》；UI 交付过 [standards/10](../standards/10-ui-delivery.md) 走查。
4. **收尾**：进度报告（含体量核对与 [standards/09](../standards/09-standards-review.md) 规范复查）→ 更新本看板 → CHANGELOG 里程碑条目 → tag（须授权）。

### 2.2 Q 轨（快迭代，轻流程）

- **建单**：在 §1.1 建行即任务单（一句话目标 + 交付形态 + 自验方式）；设计有变更先改文档再改码。
- **结单**：验收后移入已完成表，状态格只写结论与去向；收获进 CHANGELOG，教训进 pitfalls。
- **每轮开工步骤 0 = 债务清点**：过一遍 §3 Backlog + CONTEXT 未决 + 上轮移交，逐条裁决本轮收或移交去向。
- **收尾**：重写 CONTEXT、沉淀 pitfalls/skills、跑 `bash scripts/check-size` 与 `bash scripts/check-secrets`。

## 3. Backlog（现役待办唯一通道；按实现状态分类，升格架构级立项先写 ADR）

> 只保留尚未实现的条目。**暂缓 ≠ 否决**：所有者说"以后再说"记 `⏳ 顺延`（附触发条件）；
> 仅明确否决才记 `🚫 不做`（附理由）。完成即移出本表。

### 3.1 未实现（待办）

| 领域 | 条目（要做什么） | 现状 / 触发条件 |
|---|---|---|
| UI 图标 | **MingCute Icons 双变体接入（图标第二步·方案 B）**：打包 MingCute（Apache-2.0，2263 图标 × regular/filled，24 网格）、应用层 SVG→路径矢量渲染、图标入口加变体参数与「智能填充」三态 | ⏳ 顺延：所有者 2026-12-29 裁决暂不评估，后期实际需要时立项；替换面约 257 处，混合期风格需方案设计 |
| 编辑器 | **roundtrip 长尾：特定编辑态后「空行 + 缩进子列表」导出↔重导入失真** | 未实现；parse 列表续块规则对齐 CommonMark 内容列时一并立项（动解析核心，须先设计） |
| 排版 | **行内公式段落 CJK Tok 合并与全角挤压对齐**（审计 27·18） | 未实现；需定「合并测量 + 保断点」或「预览 wrap 对齐」方案后再做 |
| 宫格 | 卡片拖拽、40+ 卡压测 | 未实现 |
| 宫格 | 表格视图、图片瀑布流视图 | Phase-16 明确不做；多格式/查看器落地或所有者要求时再评 |
| 宫格 | 手动排序（拖拽排序） | 依赖卡片拖拽能力；当前不做 |
| 宫格 | 类型排序 | 当前仅 `.md` 无意义；多格式开放后再做 |
| 宫格 | 列表列显隐 | Phase-16 固定四列；有需要再加 |
| 宫格 | 语言代码固定卡片样式（按后缀识别品牌卡） | 未实现；先复用 Phase-7 占位卡结构 |
| 视图 | **PDF 内容查看** | ⏳ 顺延：调研 42 已定稿（推荐 `Windows.Data.Pdf`，可直接立项），所有者裁决「先记录着，向后缓」，按其安排启动（[调研 42](../research/42-pdf-viewing-evaluation.md)） |
| 宫格 | **我的项目 / 其它仓库分组**（仓库简介 / Git / 代码） | 未开始；Phase-8 仅预留分组与表面插槽；届时另立 ADR |
| 视图 | **知识库分组** | 未开始；落地时一并启用权限门禁与资料库只读 |
| 视图 | **用户自定义分组** | 未开始；需先定分组定义/顺序/配置迁移，另出设计稿 |
| 视图 | **主页收藏**（收藏列表 + 入口） | 未开始；Phase-17 已预留「收藏」分组位置（[设计稿 00](../specs/phase-17/00-home.md) §7） |
| 视图 | **资料库统计/活跃度内容** | 未实现；须先定数据源/持久化/隐私边界 |
| 图片 | **非本地/动图 lightbox 高清补解码** | 未实现：lightbox 高清只对本地路径位图生效；远程/data URL/GIF 放大可能发虚 |
| 权限 | **两仓库类分组的权限与 Git 管理** | 未开始；Phase-8 仅预留权限扩展位，不预埋 Git 能力 |
| 治理 | i18n 宏级 CI 消费检查（未消费 key 自动发现） | 未实现；先于远端 CI 评估静态检查方案 |
| 路径 | **工作区根路径别名统一（Windows 8.3 短名 / 旧配置短名）** | `gallery::open` 已有 canonicalize 兜底；其它入口出现长短名失配时再统一规范 |
| 代码卫生 | 长函数清理余项：17 个 200~299 行非测试函数分批清理（一个函数一提） | Q-224 验收遗留（[Phase-26 方案](../plans/phase-26-quality-debt.md) / [调研 33](../research/33-ponytail-audit-2026-12-24.md)） |
| 清理 | Phase-1 §10 卸载式清理核验（安装/卸载残留） | 未验证：安装版已落地，待安排实机卸载/重装核验 |
| UI | **cpui 官方语法对齐（报告 32 / Q-197）** | 基础原子层严格官方语法；复杂组件保持自研但按 `widgets.md` 自定义组件写法重写，视觉尽量不变；清单见 [Q-197](../plans/q-197-cpui-syntax-compliance.md)；先做侧栏文件树样板（B1）待所有者目测 |
| Markdown | **笔记方言批剩余项**：`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8 | ⏳ 顺延：B2 `[TOC]`、B4 WikiLink、B5 图片嵌入、B6 行内标签已并入 Phase-30；B7 上下标已由 Q-241 实现；剩余项按需再裁决（[调研 44](../research/44-syntax-coverage-inventory.md)） |
| CLI | **`export --to html` 出口完善**（引用式链接/图片解析、HTML 注释过滤） | 未实现：仅影响 CLI/Agent 消费者，UI 渲染正常（[调研 44](../research/44-syntax-coverage-inventory.md) C3）；低优先 |

### 3.2 部分实现（已有基础，缺后续）

| 领域 | 条目（要做什么） | 现状 / 缺口 |
|---|---|---|
| 宫格 | 缩略缓存状态机/预取线程去 App 字段（`ThumbStore`/`PrefetchState`） | Phase-15 P4 已下沉卡片装配/预算/规划/缩放；渲染会话与预取线程仍持 `App`/`RichDoc`/`LayoutCache` 句柄，后续再拆 |
| 宫格 | 快照管线精修（预取策略 / 多页快照 / 缩放过场动效） | 初版已交付（首屏单页 + 哈希缓存）；精修未做 |
| 宫格 | 转场三向一致（Switch 硬切） | Enter/Exit 有离屏快照；树行 press 不可达，Switch 降级硬切 |
| 性能 | 窗口化滚动锚定 | 折行宽度已固定；剩余：离屏块估算对 HTML/表格/图片粗估，编辑/跳转时的锚定未做 |
| Markdown | **转义 `\#tag` 标签误识别**（shortcut） | L1/L2 在已去反斜杠的 `RichText` 文本上识别 `#tag`，暂无法区分转义；待源字节映射方案时修正（`note_dialect.rs` 已有 shortcut 注记） |
| 性能 | **WikiLink 文件表后台扫描**（无已扫描工作区 / 大根目录） | 文档首次含 WikiLink 时仍同步扫描文档所在目录一次（`workspace/wiki.rs::sync_wiki_links`）；点击 WikiLink 的 `wiki_click_target` 仍实时扫描保最新。后续将扫描移后台线程经 waker 回灌（空链接跳过与按根缓存已落地，2027-01-01） |

### 3.3 顺延 / 阻塞

| 领域 | 条目（要做什么） | 触发条件 / 说明 |
|---|---|---|
| 编辑器 | **图片编辑表单（alt/url）** | ⏳ 另开版：所有者 2026-12-22 决定暂全部跳过、按单独要求实现（[设计稿 01 §3.4](../specs/phase-13/01-attribute-block-editing.md) 草案仅参考） |
| 编辑器 | 所见即所得高阶交互：多选块、属性面板 | ⏳ 顺延：Phase-11 范围外（2026-12-19 所有者确认）；实际需要时再立项 |
| 编辑器 | 块拖拽动效（被拖块跟随指针的浮卡、落位让位/弹簧动画） | ⏳ 顺延：Phase-20 M4 验收确认「后期再加」；当前仅落点指示线 + 边缘自动滚动 |
| 编辑器 | 表格增强：合并单元格、列宽拖拽写回、底色、表格区域粘贴铺开 | ⏳ 顺延：GFM 无法表达，需先定表现法并写 ADR |
| 编辑器 | 系统富 HTML 剪贴板双向（复制/粘贴富文本） | ⏳ 顺延：cpui 只暴露纯文本剪贴板，需平台层或上游能力 |
| 编辑器 | 所见即所得内容增强：图片宽度拖拽缩放与独立题注、HTML 块样式预览、编辑页远程图加载/GIF 播放 | ⏳ 顺延：Phase-11 范围外；与图片类编辑另开版同区，届时再评 |
| 编辑器 | 1MB 编辑页性能优化：块级增量 `rebuild`、导入复用后台 `source_doc`、每帧 O(n) 布局/表格扫描 | ⏳ 顺延：可打开/可滚动已达标；常编辑大文档时再做 |
| 设置 | 模型配置 / 添加模型商面板大尺寸重构 | ⏳ 顺延：所有者 2026-12-18 裁决暂不重构；备选见 [Q-161 方案](../plans/q-161-cpui-official-alignment.md) §3 |
| 编辑器 | 源码编辑器增强：列表/引用续行、自动配对、查找增强（正则/大小写/全词/计数）、软折行开关 | ⏳ 顺延：2026-12-18 Phase-9 grilling 所有者未选；实际需要时再立项 |
| 编辑器 | 超 1MB 大文件输入帧耗优化（layout 增量重排） | ⏳ 顺延：Phase-9 输入帧耗实测达标；常超 1MB 且连续输入时再做 |
| 视图 | 每个工作区独立的滚动容器 | ⏳ 顺延：工作区多到一棵树滚动不够用时实现 |
| 权限 | 分组权限能力集与资料库只读模式（含导出译文限制） | ⏳ 顺延：所有者 2026-12-17 决定只读暂不生效、导出译文不限制，等知识库阶段一起落地；设计见 [Q-156 方案 §6](../plans/q-156-section-display-filter.md) |
| 视图 | 源码页滚动条贴页边 | ⏳ 顺延：cpui TextInput 无内部 padding 接口；需上游支持或自绘编辑器 |
| 阅读 | 正文滚轮滑行手感（更长惯性/滑行） | ⏳ 顺延：应用层 offset 已连续；cpui 内置 wheel glide 无惯性尾，需上游可调或自绘滚动 |
| 渲染 | 嵌套有序列表第二层起字母编号 | ⏳ 顺延：需要对齐原版 gpui-kit 行为时再评估 |
| 动效 | 读取 Windows 系统「减少动画」偏好（`SPI_GETCLIENTAREAANIMATION`） | ⏳ 顺延：应用内 `reduce_motion` 开关已验收，触发后再评估系统偏好 |
| 渲染 | Mermaid 其余图类型（gantt / mindmap / journey / timeline / gitGraph 等） | ⏳ 顺延：当前超出范围回退源码；实际文档出现时再评 |
| 渲染 | 表格复制 Markdown 源格式 | ⏳ 顺延：Phase-6 只做 TSV（所有者 Q4 未选源码格式） |
| 渲染 | 代码块交通灯与高度控件 | ⏳ 顺延：折叠已由 Q-226 承接；交通灯与高度拖拽仍为 ArcMD 编辑态能力，需要时再评 |
| 排版 | 阅读偏好扩展（整页缩放 / 纸张预设 / `style.json` 自定义热加载 / 列宽连续滑杆） | ⏳ 顺延：Phase-6/27 只做现行档位与字体切换，需要时再扩 |
| 工作区 | 外部目录变化实时监听（`ReadDirectoryChangesW` / 窗口聚焦节流重扫） | ⏳ 顺延：外部改动由手动重扫/快速打开按需全量扫描兜底；触发：需要即时感知外部改动 |

### 3.4 不做（明确排除）

| 领域 | 条目 | 理由 |
|---|---|---|
| 性能 | 原版 GPUI FPS HUD 不复刻 | cpui 无 frame trace；性能改用离屏基准 + 预览窗口化（所有者 2026-12-13 判定） |
| 缓存 | Q-076 旧缓存布局迁移 | 无发布版本与中间形态用户数据；历史散落文件由清理兼容（2026-12-13 决策） |

### 3.5 已知限制 / 外部约束（非本仓待办）

- cpui `ui.image` 在转场首帧不渲染（框架行为，等 cpui 升级窗口）；目录面板停靠布局需窗口宽 ≥1660；
  `models.dev` 首次无缓存为空（设计：不自动联网，设置页手动更新）。
- 本地工作区卫生：`briefs/` 由所有者本人管理（AI 不清理不提醒）；`tmp/` 为本地临时产物（截图/日志/样本，不入库），
  **授权 AI 自行打理**——何时清理由 AI 安排（`check-size` 的 tmp 提醒由 AI 消化，不转给所有者）；安装版构建后清理仓库 `target/` 构建缓存。

## 4. 轻量决策日志（仅保留现行有效、未够 ADR 门槛的小决策）

> 架构级 / 难逆转决策统一在 **[ADR 索引](../adr/README.md)** 维护；早已落地的阶段范围细节在设计稿与
> CHANGELOG，不在本表复述。

| 日期 | 决策 | 理由 |
|---|---|---|
| 2027-01-01 | **Phase-30 M5 CJK 括号边界强调重切**：`parse/cjk_emphasis.rs` 在方言配对后对标准同型 Strong/Emphasis 按源码定界符重切——标准嵌套（`**（括号边界）**与**[方括号边界]**`）交替重配为并列组；悬空链（尾随正文把外层定界符留成兄弟文本）按「前文本悬空定界符 + 同型强调节点 + 后文本闭合定界符」同规则重配；切分条件沿用 A2 `is_cjk_punct`（闭合定界符紧贴 CJK 标点、后跟非空白）；内容段非空/单行/首尾非空白/不含未配对星号 | 调研 44 A3 与 A2 同族口径；小实验后全量等价矩阵 1612/0/1 无既有回归，破坏面可接受；设计稿 §2.5 |
| 2027-01-01 | **Phase-30 M4 WikiLink 交互与解析表注入**：`document::collect_wiki_links` 提取普通文本（含表格）WikiLink；`workspace::links::{parse_wiki_href,is_wiki_href,resolve_wiki_href}` 解析场景 href，`scan::{collect_files,scanned_files}` 供文件表；App `workspace/wiki.rs` 按文档/解析/扫描代次与工作区/文档路径缓存解析表注入 `UiState.wiki`，点击按当前文件表现解析；无工作区时以文档所在目录为解析根；缺失/锚点未命中仅 toast「未找到」不建文件；修复新文档带锚点打开被视口回顶清除、首帧滚动范围未量出导致钳到 0 | 复用后端纯函数与 Phase-29 手势；缺失态契约 M3 已定；设计稿 §2.1/§2.4 |
| 2027-01-01 | **Phase-30 M3 缺失态/命中契约**：WikiLink 解析结果表挂 `UiState.wiki`（键 `wiki_link_href` 编码 `[[target#anchor]]`，默认 `Resolved`），缓存键增 `BlockCacheKey.wiki`/`EstimateKey.wiki` 与窗口 `ui_signature`；场景沿用 `HitRegion::Link`（内部链接 url 编码 `[[...]]`，TOC 为 `#slug`），不新增命中枚举；缺失态仅换前景 token `wiki_missing` | 与 `UiState` 同模式最小契约，App M4 仅注入解析表并分流 `[[` 前缀；设计稿 §2.1/§2.4 |
| 2027-01-01 | **Phase-30 Markdown 笔记方言与 CJK 定界符立项**：WikiLink（工作区内解析/Ctrl+单击/缺失态不新建）、Obsidian 图片嵌入（仅图片）、行内标签（仅样式）、`[TOC]`（独占段落任意位置/点击滚动）；CJK 定界符补齐 A3（A2 已 Q-241）；完整闭环 + Phase 轨；不做 B3/B8/文档嵌入；发布收尾先行（合并 phase-29 → main、0.1.4→0.1.5 发布 v0.1.5） | 所有者三轮 grilling 定稿；[方案](../plans/phase-30-markdown-dialects.md) / [设计稿 00](../specs/phase-30/00-markdown-dialects.md) / [调研 44](../research/44-syntax-coverage-inventory.md) |
| 2026-12-31 | **Phase-29 源码单一真源与统一编辑坐标立项**：`TextDoc` 源码唯一真源 / 源字节统一坐标 / 唯一文本编辑内核 / `SourceDisplay` 共享显示状态（单开源码块 + 标记显隐）；所见即所得手势总表（单击可编辑区落光标、不可编辑区仅选中、双击任意块下方展开单开源码块、源码块外单击收叠、Ctrl+单击链接、公式/Mermaid 浮层统一并入、行号同源码页、设置页 `editor_expand_kinds` 块类开关） | 所有者多轮定稿并要求开分支实施；[ADR-0026](../adr/ADR-0026-source-text-single-truth.md) / [方案](../plans/phase-29-unified-source-truth.md) / [设计稿 00](../specs/phase-29/00-unified-source-truth.md) / [调研 46](../research/46-winc-unified-editor-refactor-evaluation.md) |
| 2026-12-30 | **Q-241 D2 定义行两态零高隐藏**（GitHub 口径；几何以块表同构保留 ADR-0023，`edit_source_block` 事务模型级保留）；**遗留**：所见即所得页内定义维护入口待所有者表态（备选 Frontmatter 式折叠摘要行） | 所有者验收反馈要求不显示定义行，与 Phase-20 M2 冲突时以新口径为准 |
| 2026-12-29 | **图标体系改造分两步**：Q-235 修执行（三态色板 / 悬停变色 / 尺寸收敛 / 自绘收编）；第二步（§3.1）MingCute 双变体 + 智能填充 ⏳ 顺延 | 先治执行漂移再上观感升级；图标入口留变体位 |
| 2026-12-29 | **plinth 参考边界降级为与 Winc 同级（GPL-3.0 只读禁抄）**；MingCute Icons 资产（Apache-2.0）可取用 | 上游许可证变更（v0.0.8 后换证）；见 `THIRD-PARTY-NOTICES.md` |
| 2026-12-29 | **Q-231 ~ Q-234 侧栏 / 导航 / 工作区详情改造**：资料库只认小三角展开并只列工作区名、点工作区进详情页；左上导航按钮组与页面历史；工作区颜色标识与切换下拉；详情首行胶囊与刷新/折叠/三点工具区 | 所有者走查要求；行模型/颜色归后端，页面历史为 UI 瞬态（ADR-0016）；[q-231](../plans/q-231-library-chevron-and-workspace-detail-sidebar.md) / [q-232](../plans/q-232-topbar-nav-buttons-and-history.md) / [q-233](../plans/q-233-workspace-color-badges-and-switcher.md) / [q-234](../plans/q-234-workspace-detail-header-pill-toolbar.md) |
| 2026-12-28 | **Phase-28 多格式内容查看**：首轮文本/代码 + 图片只读查看，新格式默认不勾选，PDF 拆下一轮 | 不扩大写回边界、零新依赖；[ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md) / [方案](../plans/phase-28-multi-format-viewing.md) |
| 2026-12-28 | **Phase-27 文档阅读偏好**：默认显示默认「预览」；字号 13/15/17/19、行距 1.2/1.4/1.6、段落间距 4/8/12，均可自定义；文档/代码字体系统字体下拉热切换；配置版本升 8 | 所有者 grilling 定稿；[方案](../plans/phase-27-document-appearance-prefs.md) |
| 2026-12-28 | **Phase-26 拆两轮**：Q-223 测试并行恢复 → Q-224 长函数清理；不改用户可见行为、验收后不重建安装版 | 降低全量验证固定成本，消除门禁贴顶压力；[方案](../plans/phase-26-quality-debt.md) |
| 2026-12-28 | 更新检测直连优先、失败回退代理（避开共享代理出口 403），启动发现新版本改 toast；下载仍走代理 | 所有者反馈；[ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) / [P-074](../../../.agents/pitfalls/P-074-github-api-anonymous-ip-rate-limit-behind-proxy.md) |
| 2026-12-27 | **动作注册表 `aimio-actions` 为唯一真源 + CLI 主功能命令化 + T2 域命令与 T3 GUI-bridge**（窗口瞬态动作经 `aimio-platform` IPC 单向转发） | 动作标准落地；CLI 不依赖 app，bridge 不收对话框/写盘/文档会话动作；[方案](../plans/phase-25-action-registry.md) |
| 2026-12-27 | **正名 Aimio**（应用名 / `aimio.exe` / `%APPDATA%\Aimio` / `AIMIO_*` / `installer\aimio.iss`；旧 `%APPDATA%\Aimio-MD` 不迁移）；tag `v*` 触发 Windows CI 构建并发布 GitHub Release | 所有者要求；[ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md) |
| 2026-12-27 | Q-218 清理可删/可简化项：删留档原型/3 个直接依赖/死字段与测试门面；`path_norm` 下沉 `aimio-workspace::path`；`ui/motion` 收口 | 无行为变化；[调研 37](../research/37-ponytail-audit-2026-12-27.md) |
| 2026-12-26 | **Q-201 锚定输入浮层统一宿主**：链接编辑 / Callout 头 / 代码语言 / 查找替换条；外点/Esc 取消并回焦；只收锚定输入浮层，菜单/下拉/模态共享动效预设 | 避免各面板各造宿主；[方案](../plans/q-201-unified-overlay-host.md) |
| 2026-12-26 | **Q-204 统一标准体系与护栏**：动效只经 `ui::motion`、颜色 token 守卫、截断全文 tooltip、焦点控件 aria、面板进出统一 `motion::panel`、高亮/光标 `motion::glide` | 标准落地并固化自动守卫；[组件标准](../ui/component-standards.md) / [动效标准](../ui/motion-standards.md) / [动作标准](../ui/action-standards.md) |
| 2026-12-25 | **Phase-22 媒体域统一**：公式 / Mermaid / 图片 / 徽标 / 源码卡 / 表格与链接交互；媒体槽 + 焦点环贴合本体、源码卡统一卡位、表格复制钮移表外、编辑/阅读同坐标同高；页边左右对称 38px（24 图标 + 14 滚动条预留） | 所有者逐块案例走查；[方案](../plans/phase-22-editor-media-blocks.md) / [设计稿 00](../specs/phase-22/00-media-blocks.md) |
| 2026-12-24 | **交互优先与渐进加载（规范 12）+ Q-211 / Q-212**：用户动作优先、骨架先行、后台回填、长文档懒加载；宫格宽变先贴图后后台重排 | 所有者 2026-12-24 定调；[规范 12](../standards/12-interaction-first.md) / [方案 q-211](../plans/q-211-long-document-progressive-load.md) |
| 2026-12-24 | **Phase-21 数据目录分类**：保持单根（`%APPDATA%\Aimio-MD`，正名后 `%APPDATA%\Aimio`）分 config/data/cache；译文缓存按工作区桶、移除工作区级联清理；目录节点独立缓存文件按需读取、增量刷新 | 解决缓存膨胀与深目录卡顿；旧缓存清理不迁移；[方案](../plans/phase-21-cache-layout-and-workspace-tree.md) |
| 2026-12-24 | **Phase-20 编辑器强化**（输入手感 / 嵌套容器 / 块手柄与 Alt+↑↓ / 块拖拽）；不做图片编辑、多选、属性面板、源码编辑器增强、1MB 性能、表格增强 | 所有者三轮 grilling 定稿；[方案](../plans/phase-20-editor-strengthening.md) / [设计稿](../specs/phase-20/00-editor-strengthening.md) |
| 2026-12-23 | **资料库根视图 + 侧栏同步分档 + 定位到侧栏**；宫格改即时重排（移除弹簧布局过渡）；Q-189 设置页接页面转场与宽度快照 | 所有者裁定；[ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) / [设计稿 01](../specs/phase-8/01-library-roots-and-reveal.md) / [方案 q-189](../plans/q-189-settings-motion-and-nav-width.md) |
| 2026-12-23 | **Phase-17 主页与快速打开**：主页单列居中偏上（窄列 420 左对齐）；`Ctrl+P` 快速打开为轻量匹配（不做全文搜索/命令面板/拼音）；收藏不进本轮（留 §3.1） | 所有者 grilling 与 `briefs/222` 重排版确认；[方案](../plans/phase-17-home-and-quick-open.md) / [设计稿 00](../specs/phase-17/00-home.md) / [设计稿 01](../specs/phase-17/01-quick-open.md) |
| 2026-12-23 | **图片扁平化（去阴影/底色）+ 删除自研 SVG 子集**，改 `resvg 0.49` 后台光栅成位图交官方 `ui.image`；Q-195 目录栏精修 | 真实 SVG 超出旧子集能力；[ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](../research/31-svg-rendering-gap.md) / [方案 q-195](../plans/q-195-outline-panel-polish.md) |
| 2026-12-22 | **Phase-16 宫格/列表**共用数据/点击/菜单/转场，列表跳过缩略图；排序字段=标题/创建/最近修改/最近访问，每文件夹覆盖，视图模式全局记忆；表格/瀑布流/拖拽/类型/列显隐顺延 | 所有者 grilling；[方案](../plans/phase-16-gallery-list-view.md) / [设计稿](../specs/phase-16/00-gallery-list-view.md) |
| 2026-12-22 | 图片类编辑暂全部跳过（另开版按所有者要求实现）；路线图新增严禁流水账强制限制 | 所有者裁定；[P-057](../../../.agents/pitfalls/P-057-roadmap-overview-no-chronicle.md) |
| 2026-12-21 | **Markdown 后端收归 `aimio-markdown`**（parse/document/semantic/render/typeset/scene/query/ports 分层）；**`aimio-app` 零纯逻辑**；**编辑页显示层统一走基座渲染** | 单一语义基座与清晰分层；[ADR-0015](../adr/ADR-0015-independent-markdown-core.md) / [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) / [ADR-0017](../adr/ADR-0017-editor-display-uses-base.md) / [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md) |
| 2026-12-19 | **Phase-11 所见即所得编辑器完善**按「写作闭环 + 轻量体验」立项；高阶非 GFM 项单独立项顺延 | 所有者 grilling 确认；[方案](../plans/phase-11-wysiwyg-writing-flow.md) |
| 2026-12-18 | 验收后主动构建 Inno Setup 安装版；默认不升版本号，升级须所有者明确通知；**cpui 快照 0 补丁**；折行/表格/代码宽度显式用 `ReadingStyle.content_width` | 所有者要求；快照可随上游更新、避免窗口化回填振荡；[standards/05](../standards/05-git-workflow.md) §3 |
| 2026-12-18 | **所见即所得编辑器采用富文档模型 + Markdown 往返编解码**（一把锁分阅读/编辑两态，源码/分栏移入更多菜单） | 所有者 grilling；[ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md) |
| 2026-12-16 | i18n 自建 `aimio-i18n`（Fluent）；主题走官方 `Appearance`；表格 Trove 智能列宽（≤5 列铺满、>5 列横滚）；AI 自测体系（`tests/common` + `xtask selfcheck`，默认不启像素金图门禁） | 所有者确认；[ADR-0008](../adr/ADR-0008-i18n-crate-aligned-with-winc-plinth.md) / [ADR-0006](../adr/ADR-0006-theme-via-cpui-appearance.md) / [standards/07](../standards/07-testing.md) |
| 2026-12-15 | 渲染升级走自研/适配；`reduce_motion` 用应用内可见开关；删除无调用 API；看板防流水账规则 | 自研可改性；避免覆盖面缺口与孤立接口；[ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) |
| 2026-12-13 | 宫格卡片视觉规格以 plinth 为像素基准，行为语义按原版；转场按 plinth 双向变换 | 所有者裁决「哪家好用哪家」 |
| 2026-12-12 | 离屏渲染采用 cpui-test Harness；UI 交付先行设计文档按 standards/10 分级验收；治理 T2 装机 + 门禁四件套 + check-size / check-secrets | 接触面收在 app；检查绿 ≠ 完成；[ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md) / [standards/10](../standards/10-ui-delivery.md) |

## 5. 风险登记簿（仅保留活跃风险）

| 风险 | 等级 | 对策 |
|---|---|---|
| cpui 0.x 迭代快、API 可能破坏（当前 path 快照 0.5.0、2 组本地补丁） | 高 | 接触面收在 `aimio-app`；升级 = 替换快照 + 门禁；关键用法以官方文档/pitfalls 固化 |
| 所见即所得：富模型↔Markdown 往返保真 / 覆盖与编辑层复杂度 | 高 | ADR-0013 原字节保留 + 编辑块规范化序列化；W0 语料往返门先行；块级缓存/窗口化；不通过先报所有者 |
| 自绘画布宽度依赖 `available_width` 首 pass 回退（窗口化高度回填振荡） | 中 | 折行/表格/代码宽度显式用 `content_width`；回归在 `workspace/panes_tests.rs` |
| 长文档窗口化高度粗估（HTML/表格/图片） | 中 | 内容哈希缓存 + 后台线程 + `ui.waker()`；编辑/跳转锚定优化见 §3.2 |
| 大代码块编辑重排接近帧预算（85KB `wysiwyg_code` type p95 ~13.4ms） | 中 | 行级增量高亮 + 代码行单行快路径；改动跑 `cargo xtask selfcheck --perf`；更大块再评估窗口化（[P-056](../../../.agents/pitfalls/P-056-large-code-block-edit-frame-budget.md)） |
| 自研源码编辑器维护面（输入法/选区/撤销/虚拟滚动/性能） | 中 | 模型/排版/着色纯逻辑单测 + Harness 行为测试 + 性能基准；范围外功能顺延 |
| 统一排版基座（触及阅读/翻译/编辑/缩略图核心路径） | 中（已迁移完成） | ADR-0015/0016/0017 与结构守卫固化；后续能力只经基座命中/查询/事务接入 |
| 所见即所得新交互依赖 cpui 浮层、裁剪与输入能力 | 中 | 新交互前核对 cpui 官方能力并优先现成机制；不成立先报所有者再定退化方案；每批 Harness + 200KB perf 回归 |
| 自研覆盖度与质量（高亮/TeX/Mermaid/SVG 子集） | 中 | 设计稿定子集边界与回退策略、样本覆盖；扩展按 backlog |
| cpui 能力缺口影响复刻保真度 | 中 | [ADR-0001](../adr/ADR-0001-cpui-replatform.md) 登记降级形态与收敛条件 |
| 许可合规（Winc GPL-3.0 只读、plinth GPL-3.0 只读、KaTeX 字体 OFL） | 中 | 按 [standards/03](../standards/03-security.md) 登记声明；提交前人工复核来源与 check-secrets |
| 快速打开全量内存匹配（每工作区扫描上限 50k 条）超 8ms/次预算；IME 组合输入 Enter 误触发 | 中 | `aimio-workspace::quick_open` 纯函数单测 + 50k 实测；超预算先缓存/索引再后台线程（[Phase-17 风险](../plans/phase-17-home-and-quick-open.md) §6） |
| Phase-20 覆盖层大文档滚动余量（`wysiwyg_1m` heavy 接近阈值） | 中低 | 覆盖层按钮/指示线固定 widget id（P-059）；新增每帧覆盖层先跑 1MB 基准 |
| Phase-28 多格式查看格式范围放宽触碰扫描/过滤/目录缓存/计数/只读门控 | 中 | 格式表单一真源（`aimio-config`）+ 对齐测试；目录节点版本控制；只读门控集中谓词；未开放格式不扫描（[ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)） |
| Phase-21 分层目录节点缓存漂移 / 缓存路径口径切换 | 中 | 外部改动由手动重扫与快速打开按需全量扫描兜底并作废旧两层缓存；缓存可重建；仅含子目录的目录保守显示；外部监听顺延 |
| 逻辑层与原版漂移（双仓并行演化） | 低 | 迁入即冻结；跨仓同步走显式 diff；漂移处登记 ADR |

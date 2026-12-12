# adr —— 架构决策记录（ADR）（账本类，只增）

- 状态：定稿
- 日期：2026-12-08
- 关联：[docs/design/README.md](../README.md) · [standards/04 §2.2](../standards/04-size-control.md) · [roadmap §4](../roadmap/00-roadmap.md)
- 何时读：查“为什么这么设计”、准备做难逆转或跨阶段决策、或需要推翻既有架构承诺时

## 是什么

ADR 记录**一次重大决策**的背景、决定、理由与后果——回答"为什么这么做"。它不是设计文档（设计在
`docs/architecture/` 与 `docs/design/`），只装决策本身。ADR 是**账本类文档**：只增不减、不计篇数上限
（[standards/04 §2.2](../standards/04-size-control.md)），靠本页 INDEX 索引与立项门槛管理。

## 规则

1. **命名**：`ADR-NNNN-短主题.md`，四位编号从 `0001` 递增（`ADR-0000-template.md` 是模板）。
2. **只增不改**：定稿后的 ADR 不修改正文；推翻旧决策 = 写新 ADR，并在两篇头部注明"取代 / 被取代"关系；
   被取代篇顶部加 `> **已被 ADR-NNNN 取代（YYYY-MM-DD）**` 横幅（属元数据更新，不属改正文）。
3. **一篇一个决策**：单篇 ≤ 100 行；装不下说明决策该拆。
4. **登记**：新增 ADR 必须同步本页 INDEX 表 + CHANGELOG。
5. **状态字段**：`提议 → 生效`；被取代时改状态为 `已被 ADR-NNNN 取代`（只改状态行与横幅）。

## 立项门槛（治 ADR 通胀——满足任一才写，否则记设计稿"取舍"节或 roadmap 决策日志）

1. **难逆转**：反悔的成本高（对外格式/协议、数据迁移、对外承诺）。
2. **跨阶段影响**：影响后续多个阶段或多模块的架构方向。
3. **资源·安全相关**：涉及依赖引入、钱、数据安全、信任边界。
4. **否决了备选**：存在像样的备选方案且他人可能质疑取舍。

> 可逆的小决策写进设计稿的"取舍"节或 roadmap 决策日志即可。
> 判断技巧：想象三个月后有人问"为什么这么做"——答案一句话能说清且不改架构的，不写 ADR。

## INDEX（强制维护；新增 ADR 必须在本表登记一行）

| 编号 | 日期 | 标题 | 状态 | 一行结论 |
|---|---|---|---|---|
| [ADR-0001](ADR-0001-clean-room-no-gpl.md) | 2026-12-04 | 核心代码自研与外部代码许可证红线 | 生效 | 禁复制 GPL 与商业图标；允许保留声明移植 MIT 高复杂子系统（公式/Mermaid） |
| [ADR-0002](ADR-0002-gpui-kit-ui-stack.md) | 2026-12-04 | 桌面 UI 技术栈定为 gpui-kit ^0.12 且禁引 tokio 运行时 | 生效 | 锁 gpui-kit ^0.12、应用层禁 tokio（网络用后台线程 + ureq）、dev 依赖开 O3 |
| [ADR-0003](ADR-0003-markdown-parser-mdast.md) | 2026-12-04 | Markdown 解析层选型 markdown-rs 与后台异步解析 | 生效 | 解析用 markdown ^1.0.0 + `catch_unwind`，整篇解析移出 UI 线程 |
| [ADR-0004](ADR-0004-translation-unit-and-cache-format.md) | 2026-12-04 | 原文只读边界、翻译单元粒度与用户目录作用域缓存 | 生效 | 译/导不改原文、整表为一单元、原子写、缓存按 scope 存用户目录 |
| [ADR-0005](ADR-0005-windowed-translation-and-editor-lock.md) | 2026-12-05 | 窗口化翻译语义与布局/翻译分离状态机 | 生效 | 布局与翻译解耦、视口优先窗口化翻译、翻译与编辑互斥 |
| [ADR-0006](ADR-0006-config-and-provider-base-separation.md) | 2026-12-04 | 用户目录 JSON 配置与模型基座/功能配置分离 | 生效 | `%APPDATA%\Aimio\config.json`、多实例 Provider/Model 与功能配置分离（v6） |
| [ADR-0007](ADR-0007-zero-dep-i18n.md) | 2026-12-04 | 界面多语言采用零依赖类型安全文案表 | 生效 | `aimio-i18n` 用零依赖枚举文案表，否决 fluent-bundle |
| [ADR-0008](ADR-0008-product-scope-and-single-source-ui.md) | 2026-12-05 | 阅读翻译工具边界与 UI 单一真源规范 | 生效 | 守住阅读翻译定位；自绘顶栏/设置页复用主页；侧栏与宫格菜单单一真源 |
| [ADR-0009](ADR-0009-window-acrylic-and-rail-layout.md) | 2026-12-05 | 窗口层 DWM 毛玻璃、侧栏双路径动画与正文三档宽 | 生效 | 窗口层 Blurred + Root 透明覆写；侧栏 Synced/Yielding 双路径防长文重排 |
| [ADR-0010](ADR-0010-gallery-card-caching-and-geometry.md) | 2026-12-05 | 文档库宫格几何公式与卡片级缩略图缓存 | 生效 | 沿用 quiet-md 宫格公式，0.28 重排 + 单卡独立实体 `AnyView::cached` |
| [ADR-0011](ADR-0011-release-gated-remote-ci.md) | 2026-12-08 | 远端 CI 改为发版前触发（平时小推送不跑远端 CI） | 生效 | 移除 `push main` 自动 CI；平时靠本地门禁，发版前经 `workflow_dispatch` / `release/**` / PR 跑远端 CI 全绿再发版 |
| [ADR-0012](ADR-0012-update-via-github-releases.md) | 2026-12-08 | 应用内更新锁定 GitHub Releases 通道与应用内一键升级 | 生效 | `/latest` 查询 + `aimio-{ver}-setup.exe` 资产约定 + 下载 sha256 校验 + Inno 静默覆盖升级；自动检查默认开可关；新 crate aimio-update |
| [ADR-0013](ADR-0013-gallery-thumbnail-snapshot.md) | 2026-12-12 | 宫格缩略改为预览快照管线（栅格化贴图） | 生效 | 卡片贴文档第一页快照（辅助渲染窗 + PrintWindow 抓帧 + 内容哈希缓存），文本微缩降级为兜底；比例正确性由同源渲染结构性保证，终结逐语法打缩放补丁 |

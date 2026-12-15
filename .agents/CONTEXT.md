# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**全仓审计 13 落盘 + 全部发现修复完成(Q-118~Q-121)**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3 已验收。
- **审计 13 落盘并全部修复(2026-12-15)**:报告 `docs/design/research/13-ponytail-audit-2026-12-15.md`
  定稿(上轮审计 10 的 20 项复核 20/20 已修;本轮新发现 15 项:1 Must + 7 Should + 7 Nice);
  四个修复批次全部落地并提交:`0c3af8d`(转场与动效 Q-118)→ `b37b8bb`(缓存纪律 Q-119)→
  `798e8e4`(高亮词法 Q-120)→ `afc93ca`(宫格刷新后台化 Q-121)。428 测试全绿、
  fmt / clippy / check-size / check-secrets 全过。
- 路线图「进行中 / 待验收」当前为空,下一步待所有者指派。

## 上一轮完成了什么(3~5 条)

- 审计 13 报告:复核审计 10 修复(全修)+ Phase-2/3 新代码约 2.4 万行精读与双路委托深读
  (highlight 词法器 / gallery 动效);Must fix 仅 1 条(转场收尾白屏)。
- Q-118:转场收尾补 `request_repaint` + 释放快照位图(白屏修复);接棒转场取新导航规格
  (gallery-cards §7.1 规格补明确);视图切走终止 Snapshot 在途转场(Live 不受影响);
  槽位按 (row,col) 稳定声明排序。
- Q-119:引用式链接定义 O(1) 索引、脚注索引解析落地构建一次(Rc 共享);远程图片会话
  切文档清空;本地图片 64MB 读入上限;代码块派生量随块缓存 + 键共用一次哈希;两处缓存
  改 LRU、块键去起始偏移。
- Q-120:内嵌围栏语言跨行状态 compact 编码补齐(heredoc/块标量等不再压平);Rust 原始
  字符串 `#` 数参数化;强调匹配负缓存(病态行 O(n²)→O(n))。
- Q-121:宫格 1s 刷新移出渲染帧(过期续用 + 后台线程重建 + 帧首落地,新拆
  `gallery/rebuild.rs`,预览缓存 `Arc<Mutex>` 共享);删死代码 `scan_line`。
- 沉淀 P-022(清掉「跳过真实渲染」开关后必须补 `request_repaint`;harness advance 无条件
  补帧,白屏类 bug 测不到)。

## 下一步(下会话从这里开工)

1. **建议所有者实机目测一次**:转场收尾(进/出文件夹,关 reduce_motion)不再白闪、快速
   连点返回的动效方向正确——这两项 harness 测不到(P-022),代码审查 + 状态机单测已锁。
2. 等所有者指派下一任务(roadmap §3 backlog);开工先过债务清点。
3. 收尾常规:重写 CONTEXT、沉淀 pitfalls、门禁 + `check-size`/`check-secrets`
   (Windows 用 `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩)。

## 未决问题

- **backlog 新增顺延项**:highlight 语言表语义死变体(约数百行)需逐特性核对 16 张语言表
  后才能删(编译器 dead_code 不可见,盲删有风险)。
- 已知限制(roadmap §3.1):SVG 圆弧/`use`/CSS 类、Mermaid 子集外图类型、LaTeX 子集外命令、
  脚注定义多段等(与上轮一致,未变)。
- 发布外部条件:Q-098 顺延;`.github/workflows/ci.yml` 触发策略顺延。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录面板停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;设置页返回入口固定 256;分屏滚动同步/译文目录滚动高亮未接;Switch 场景树行 press
  不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 93 文件(可清)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **P-022(本轮新增)**:清掉「跳过真实渲染」的开关后必须补 `request_repaint`(白屏挂到
  下一次输入);harness `advance` 无条件补帧,repaint 链路 bug 测不到,实机目测是唯一观测面。
- **审计发现编号跨轮连续**(10 号 → 13 号自 21 起):修复后要在新一轮报告里复核存活;
  research/ 落盘新文档先 `ls` 防撞号(11/12 已被占用)。
- **后台化共享缓存的既定模式**:单在途 mpsc + `ui.waker()` 唤醒 + 落地处校验(目录/代次/
  语言)不匹配丢弃 + `Disconnected` 分支自愈(sidebar scan 与 gallery rebuild 同款)。
- Phase-3 红线仍生效:只新增 `gif`/`roxmltree`;网络只在 `aimio-translate`/`aimio-update`;
  cpui 只在 `aimio-app`;不改配置 schema。
- **看板防流水账规则**:路线图只记「要实现什么 + 完成情况/去向」,过程细节归 CHANGELOG /
  设计稿 / CONTEXT / git。
- 体量:`docs/architecture/02-app-modules.md` 299 行(上限 300),下阶段加内容前先精简;
  源文件 600 行上限——本轮 data.rs 超限拆出 `gallery/rebuild.rs`(先例:md_extra)。
- **渲染环节**:`md_view` 只做块分发;样式常量集中在 `document_theme`;缓存纪律四条口径:
  构建一次(解析落地)、有界(LRU)、切文档清理、派生量随结果缓存。
- lightbox(P-020)/表格(P-021)/BlockWindow(P-018)/rich_text(P-019)等坑见 pitfalls 账本。
- **许可**:plinth 适配保留 Apache-2.0 声明;Winc GPL 只读;`THIRD-PARTY-NOTICES.md` 入口。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`;提交授权:
  自测合格后主动 commit,推送/分支/PR/发布须所有者明确要求。

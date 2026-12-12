# 01 — 原版 Aimio 架构审计与逻辑层迁移基线

- 状态:定稿
- 日期:2026-12-12
- 关联:[ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [02 cpui 能力矩阵](02-cpui-capability.md) · 原工程 `F:\Warehouse\Aimio`(路径见 `local/paths.md`)
- 何时读:接手任何逻辑层 crate、怀疑行为与原版不一致、或需要回查原版实现口径时

## 1. 原版分层与体量(2026-12-12 审计)

| 层 | 范围 | 体量 | 红线 |
|---|---|---|---|
| UI 层 | `crates/aimio-app` | 78 文件 ≈ 24,400 行 | gpui/gpui-kit 只在此 crate |
| 入口 | `aimio/` | 薄壳 + 图标/版本资源 | 只调 aimio-app |
| 逻辑层 | `aimio-md` / `aimio-translate` / `aimio-config` / `aimio-i18n` / `aimio-update` | 565 / 3,407 / 1,326 / 1,340 / 1,250 行 | 零 UI 依赖;网络只在 translate 与 update |
| 纯逻辑文件(UI crate 内,零 UI 依赖) | workspace / file_ops_fs / gallery_geometry / gallery_spring / body_width / document_trail / thumb_shot_store | ≈7 文件 | 可直接随迁 |
| 逻辑层集成测试 | 各 crate `tests/` | 1,654 行 | 随迁即行为基线 |

## 2. 迁移决策与执行(Aimio-MD 落地形态)

- 逻辑层五 crate **原样复制**,crate 名不变(import 零噪音);仅三处身份隔离改动:
  配置目录 `%APPDATA%\Aimio-MD`(XDG `aimio-md`)、env 前缀 `AIMIO_MD_*`、bin 产物 `aimio-md.exe`。
- 7 个纯逻辑文件迁入 `crates/aimio-app/src/`(body_width / document_trail / file_ops_fs /
  find_replace / workspace 等),保持零 UI 依赖。
- 集成测试随迁;翻译 provider 测试一律 EchoProvider(mock),不发真实网络。

## 3. 必须长期保持一致的行为口径(改动前先查原版)

| 口径 | 原版语义 |
|---|---|
| 翻译数据流 | 200ms 防抖 → Document::parse → split_units(range+key) → plan() 缓存对照 → N worker 游标领段 → OrderedCommitter 按序回填 → 缓存落盘/进度 |
| 会话失效 | 切换文档 = 翻译事件通道丢弃(等价原版 session_generation) |
| 缓存作用域 | mock:`prompt-v{N}`;免费源:`free/{id}/fmt-v{N}`;大模型:`translation/{provider}/{model}/prompt-v{N}` |
| 配置 schema | config v6(多实例 Provider/Model 与功能配置分离);坏文件 `.bad` 保护;300ms 防抖落盘 |
| i18n | 零依赖类型安全文案表;zh/en 穷举;`translations_differ` 测试保证两语言条目一致 |
| 文件操作 | 删除走回收站(trash);改名/移动走 `rewrite_path_prefix` 同步全部状态与缓存;菜单单一真源 |
| 原文边界 | 原文仅由「保存」写回;导出只产 `.zh.md` 派生文件 |

## 4. 双仓漂移纪律

- 迁入即冻结:本仓逻辑层不再自动跟随原版;发现行为差异时**先查原版源码确认口径**,再决定是修本仓还是登记 ADR。
- 原版踩坑资产(`.agents/pitfalls/` 33 篇)中与逻辑层相关的(解析行为 P-002、翻译闭环 P-004、
  provider 事实 P-006、保存与关闭拦截 P-007 等)对本仓同样有效——排查前先检索。

## 5. 原版 UI 层资产(UI 重做的规格来源)

- 组件规格实测值登记于 [pages.md](../ui/pages.md) 与 [visual-baseline](../ui/visual-baseline.md)。
- 宫格几何公式与动效:`gallery_geometry.rs` / `gallery_spring.rs`(170/230/320 弹簧)、
  列数公式(1440→4 / 1180→3,卡高 1.2)、快照 scale 0.28(ADR-0010/0013,原工程)。
- 设置页分区与控件形态:见 research/03 §2.6。

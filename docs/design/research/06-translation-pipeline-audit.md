# 06 · 翻译流水线对照审计(2026-12-13)

- 状态:现行结论
- 何时读:改翻译链路、排查「某功能没反应」、或对照原版补齐翻译能力时。
- 关联:[research/05](05-preview-frame-budget.md)、[施工图 §9b](../specs/phase-1/00-shell.md)、
  [aimio-translate README](../../../crates/aimio-translate/README.md)

## 1. 文件映射

| 原版(`F:\Warehouse\Aimio`) | 本仓 | 职责 |
|---|---|---|
| `aimio-translate` crate | `crates/aimio-translate` | 切分 / 缓存 / provider / 视图 Markdown(`render_blocks`) / 导出 |
| `translate.rs` | `crates/aimio-app/src/translate.rs` | 单元重建、目标选取、入口 |
| `translate_run.rs` | `translate_run.rs` | N 路并发、有序回填、流式、收尾 |
| `translate_window.rs` | `translate_window.rs` | 可见窗口 → 目标、400ms 滚动节拍 |
| `translate_view.rs` | `translate_view.rs` | 块级行数据 + 逐行 Markdown |
| `translate_group.rs` | `translate_group.rs` | 顶栏进度 / 重试 / 开关 |
| `translate_export.rs` | `translate_export.rs` | 导出、覆盖确认、清缓存 |

## 2. 逐项状态

| 能力 | 原版 | 本仓 | 结论 |
|---|---|---|---|
| 单元切分 / 目标计划 | `split_units` + `plan` | 同(crate 迁入) | 对齐 |
| 并发领取 + 有序提交 | 共享游标 + `OrderedCommitter` | 同 | 对齐 |
| 流式回填 | 150ms 节流,只改当前块 | `render_blocks_for_key` + `stream_drawn` | 对齐 |
| 窗口化 | 可见块 ±1,400ms 轮询 | 同;译文视图每帧写 `visible_blocks` | 对齐 |
| 进入译文先建行 | `refresh_view` | 开关/快捷键/切换模式都重建 | 本仓更稳 |
| 顶栏进度 | 流式带字符数,否则 done/total | 已按同条件切换文案 | 对齐(本轮补) |
| 停止 | 开关变停止,`CancelToken` | 同 | 对齐 |
| 失败重试 | 图标按钮,失败段不自动重试 | 文字按钮,同语义 | 对齐(本轮更显眼) |
| 缓存 scope / prune / 保存 | 完成、切文档、关窗 | 完成、切文档、关窗(本轮补关窗) | 对齐 |
| 清缓存 | 删磁盘 + 内存 + 刷新视图 | 同 + 重建行 | 对齐(本轮补重建行) |
| 导出 `.zh.md` | 全量 TranslationOnly + 覆盖确认 | 同 | 对齐 |
| 逐段「翻译此段」 | Markdown 链接 `aimio://translate/<key>` | 同(渲染时拦截) | 对齐 |
| 选区翻译 | Q-070 | 同(独立于批次) | 对齐 |
| 换文档失效 | `session_generation` 校验 | 清空事件通道(等价) + 切文档存缓存 | 对齐 |
| 原文编辑 | 防抖重解析,暂停窗口续译 | 同;解析完成后自动续 | 对齐 |

## 3. 已知未接线 / 差异

| 项 | 状态 | 去向 |
|---|---|---|
| 分屏滚动同步(设置项「滚动同步」) | 设置项存在,行为未接 | backlog「分屏滚动同步」 |
| 译文视图滚动时的目录高亮 | 不跟随(原版也只跟原文预览) | 可选增强,未排期 |
| 翻译中切换布局(分栏/预览/源码) | 译文行不受布局影响;源码布局拒绝翻译 | 与原版一致 |
| 真实 provider 的限流/退避 | crate 与原版同源 | 由 provider 内部处理 |

## 4. 审计方法

逐文件读原版(`translate*.rs`)与本仓同名文件,按上表逐项对照;关键差异用测试锁:

- `translation_refills_translated_text`:mock provider 走完整链路,两段译文都出现且行高 > 0;
- `scrolling_the_translation_view_continues_translation`:滚到底后最后一段自动译出;
- `crates/aimio-translate` 的 `view.rs` 单测:块级渲染与流式替换。

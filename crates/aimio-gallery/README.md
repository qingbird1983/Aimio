# aimio-gallery

文档库宫格后端（Phase-15 / ADR-0016 P4）：零 UI、零 cpui、零 `aimio-app`。
内部模块私有，对外只经 `lib.rs` 重导出的公开入口调用；渲染/卡片绘制/转场仍由 `aimio-app`
调 `aimio-markdown` 与媒体端口完成。

## 模块

| 模块 | 职责 |
|---|---|
| `index` | 卡片模型（`GalleryEntry`/`FolderDoc`/`Card`/`ListRow`）、扫描树查找（`entries_under`/`entries_under_sorted`/`subtree_for`/`same_path`）、目录条目装配（`entries_from`/`entries_from_sorted` 与 Phase-28 多格式 `entries_from_listing(..., formats)`/`workspace_entry_from_listing`/`workspace_entry_from_root_summary`：按所选格式过滤文件与计数、纸源/叠层只取 `.md`、层数不按格式过滤）、列表行（`list_rows`，深度顺序与所选格式一致）、卡片数据与显示名（`card_data`/`display_name`/`file_display_name`：md 去后缀、其它保留完整文件名） |
| `sort` | 宫格/列表共用排序规则与时间格式（Phase-16）：`SortField`/`SortOrder`/`SortSpec`/`RecentLookup`、`format_time`/`LocalTime`（当年/跨年/空值、中英格式） |
| `thumb` | 缩略缓存预算与任务规划：`MAX_DOCS`/`MAX_BYTES`/`PREFIX_BYTES`/`DOC_FIXED_BYTES`/`DOC_ESTIMATE_FACTOR`/`REVEAL`、`estimate_doc_bytes`、`plan_tasks`（根文档→文件卡前纸，去重并在预算内截断） |
| `scale` | 缩略缩放规格纯计算：`thumb_ratio`（卡片宽/页宽，下限 0.01）、`thumb_content_width`（扣左右页边距，下限 1） |

## 依赖

`aimio-workspace`（扫描条目树/路径同口径/`markdown_stem`）、`aimio-i18n`（卡片计数文案）；
不依赖 `cpui`/`aimio-app`（`tests/dependency_guard.rs` 守卫）。

## 留在 `aimio-app` 的部分

`gallery/data.rs` 只保留 App 状态入口（`current_dir`/`store_cards`/`snapshot_state`/`entries_for`/
`entries_under` 包装）；`thumb/state.rs` 的 `ThumbStore`/`ThumbDoc`（持 `RichDoc` 与 `LayoutCache`
渲染会话）、`thumb/prefetch.rs` 的后台线程与 `ui.waker()` 调度、卡片绘制与转场动画均留 app 适配。

## 测试

```bash
cargo test -p aimio-gallery
```

模块单测随源码（路径归一/目录前纸/嵌套目录/预算估算/任务规划/缩放规格）；
`tests/dependency_guard.rs` 守卫零 UI 边界。

详见 `docs/design/specs/phase-15/00-backend-remaining.md`、`docs/design/plans/phase-15-backend-remaining.md`、ADR-0016、03 清单。

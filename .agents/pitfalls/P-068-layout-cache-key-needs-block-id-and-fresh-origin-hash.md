# P-068 排版缓存键与内容哈希：改文本必刷 origin_hash，块身份必进键

## 现象（2026-12-26，Phase-23）

- 译文投影只替换 `Block.text`/表格单元而未刷新 `Block.origin_hash`：`LayoutCache` 键的 `content` 仍是旧值，译文页一直命中原文缓存，界面不显示译文；单测投影数据正确但渲染帧为旧文本。
- 旧 `BlockCacheKey` 只含 `origin_hash` 不含 `BlockId`：重复 `</div>`/并排重复 HTML 块语义相同 → 复用首块 `LaidBlock`，`LaidDoc.blocks[i].id != RichDoc.blocks[sources[i]].id`；滚动/跳转按块 id 命中错位。
- 页面按 `editing` 增删块（空 HTML 占位、`Definition` 隐藏）导致预览/编辑同一文档块表与总高不同，滚动切换跳位。

## 规则

- 任何直接产出/改写 `RichDoc` 的函数（编辑事务、译文投影、解析装入）必须保持 `origin_hash == semantic_hash(block)`；只改渲染派生字段不算。
- `LayoutCache` 的块缓存键必须同时含 `BlockId` 与内容哈希；估算缓存可跨同内容块共享高度，但占位 `Rc` 必须按当前块 id 缓存避免错 id。
- 是否占几何只看文档结构/显示参数（宽/主题/选项），禁止把页面模式（`editing`）写进块增删或高度分支；页面差异只能叠加层。

## 回归

- `crates/aimio-markdown/tests/preview_edit_geometry.rs`：ArcMD 结构（含 Definition）预览/编辑块数/id/高/tops/总高一致；重复块 id 保持；窗口滚动一致。
- `crates/aimio-translate/src/projection.rs` 单测：投影刷新哈希、保留结构与 id；app `translate_base::translation_projection_preserves_blocks_and_structure`。
- `crates/aimio-app/tests/phase23_guard.rs`：旧字段/行式链路不得回潮、基座键含 `BlockId`、Definition 同几何。

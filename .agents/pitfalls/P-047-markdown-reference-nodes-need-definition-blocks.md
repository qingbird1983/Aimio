# P-047-引用链接与脚注引用在独立序列化片段中不解析

## 现象

2026-12-19 Phase-10 W0 往返测试：取含 `[链接][ref]` 或脚注引用 `[^note]` 的顶层块单独
`serialize_block` 后重新 `import`，得到的块语义哈希与原块不一致——引用节点退化成普通文本
（`[引用链接][ref]` 原样留在 `Text` 里）。

## 根因

markdown-rs 解析引用式链接/图片（`LinkReference`/`ImageReference`）与脚注引用
（`FootnoteReference`）时依赖**同一文档内的定义块**（`[ref]: url` / `[^note]: ...`）。富模型
把定义块保存在独立顶层块中；若拿单块文本单独重解析，缺少定义块，解析器自然不认引用节点。
原文档级导入导出不受影响（定义块同在），只有「逐块隔离」核对会踩到。

## 修复

`crates/aimio-richtext/tests/roundtrip.rs` 的逐块重导入核对：把文档内所有 `Definition` /
`FootnoteDefinition` 块原样附在序列化片段之后一起 `import`，再比较目标块语义哈希；W1 语义
往返/fuzz 测试沿用此规则或改在整篇文档层面核对。

## 预防

- 逐块序列化测试必须同时提供文档级上下文块（引用定义、脚注定义）；`BlockKind::Definition`
  与 `FootnoteDefinition` 的 `raw`/子块原样保留是引用节点的前提。
- 序列化规则不变：编辑后的块仍只生成自身文本，块间分隔与定义块由文档投影保留。
- 补充（2026-12-21 M1）：**未定义**的引用式图片（如 `![alt][missing]` 且全文无 `[missing]:` 定义）在
  markdown-rs 解析期就退化为普通 `Text` 字面量，不会产生 `ImageReference` 节点；因此走 `import` 时看不到
  未解析引用节点（旧预览同口径显示字面文本）。`aimio-markdown::semantic` 的 `UnresolvedRef` 占位覆盖的是
  模型层 `ImageRef`/`BlockKind::Image` 已有引用但 `DocMeta.definitions` 缺项的情形（测试需直接构造模型，
  见 `tests/semantic_normalize.rs::missing_image_reference_is_unresolved_slot`），不要在解析测试里期待它。

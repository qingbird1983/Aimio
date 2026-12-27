# P-070-离开文档页清理不能丢掉预览唯一的活文档 RichDoc

## 现象

2026-12-28 · Q-211 内存回收之后：从宫格打开一篇文档 → 点面包屑回目录 → 再点同一文档，预览页白屏（只见骨架）；
点锁标切编辑页正常，切回预览正常；再回目录重开又白屏。

## 根因

`gallery::memory::poll` 离开文档正文页时 `app.rich_editor.clear()` 把唯一活文档 `RichDoc` 一并释放。
再次打开同一文档走 `open_document` 的「同路径已加载短路」，不重新读盘/解析，预览页
(`panes::reading_body`) 读 `rich_editor.editor` 为 `None` 只能画骨架；解锁编辑页会经
`ensure_rich_session` 重建会话，所以编辑页与之后的预览恢复正常。与 Q-211 设计稿「离开释放编辑会话，
保留解析后的文档模型与文本，返回按视口懒重排回填」相悖。

## 修复

- `aimio-markdown`：新增 `RichEditor::release_editing_session`（`document/history/session.rs`），保留
  `doc`，清撤销/重做历史、选区、待定样式与智能回滚。
- `aimio-app`：新增 `RichEditorState::release_document_page`（`richtext/mod.rs`），清覆盖层/输入/待定导入态，
  保留活文档与 `live_prefix`；`gallery/memory.rs` 离开文档页改调它（不再 `clear()`）。
- 回归测试：`gallery::memory::tests::reopening_same_document_from_gallery_still_renders_preview`。

## 预防

- 改「离开页面/切页面回收」前先对照 [Q-211 方案 §3.4/§4](../../docs/design/plans/q-211-long-document-progressive-load.md)
  的保留清单：活文档 `RichDoc` 与文本必须保留，只回收排版/图片/历史等页面工作集。
- 任何「同路径短路」的返回路径都要想到它不会触发重新解析：被其他入口清掉的活数据必须在短路时仍可用。

# P-039 cpui 自研 canvas 编辑器 API 实测要点（Phase-9 W0）

- 场景：用 `ui.canvas` / `ui.scroll` 自绘可编辑控件（源码编辑器）时
- 事实（已由 `crates/aimio-app/tests/editor_proto.rs` 锁定）：
  1. **Tab 会被焦点导航带走**：`move_focus()` 在 pass 末尾只要 `input.keys` 含 `Key::Tab` 就切焦点，
     不看谁消费。canvas 聚焦时读到 `Tab` 后必须 `ui.take_key(Key::Tab)`（只读态不 take，让 Tab 正常
     离开）。`Shift+Tab` 是 `Tab` + `ui.input().shift`；`Escape` 失焦用 `ui.clear_focus()`。
  2. **`ui.scroll().children_with_response` 的 `Response::rect()` 为 0**（滚动节点不注册 rect）。视口
     高度取 `ui.scroll_metrics(&resp).viewport`；pane 宽度取 `ui.available_width()`；滚动偏移
     `ui.scroll_offset(&resp)` 同帧可读。别用 response.rect() 做布局。
  3. **canvas 高度至少铺满视口**：短文档 canvas 只按内容高时，下方空白区域点不到（右键菜单/聚焦失效）；
     `height = max(内容高, 视口高)`，命中 y 超末尾时 layout 夹到最后一行。
  4. **无障碍取值要 `.aria_value(当前文本)`**：只设 role/label 时 `node.value()` 为 `None`（Harness 的
     IME/打开文件等测试读编辑器值会失败）；每帧传 `&editor` 文本即可。
  5. **Tab 之外**：`Shortcut::command('z'/'y'/'a'/'c'/'x'/'v')`、`ctrl+Left/Right`、命名编辑键在
     `ui.input().keys` 中可直接按顺序处理；粘贴文本由平台层放进 `ime.text()`，`ime.pasted()` 区分粘贴
     （撤销独立步）。真实双击计数在 `Response::clicks()`，`double_clicked()` 是 `clicks()==2`。
  6. **滚动容器内大高度 canvas**（2,000,000px 实测）可滚动、裁剪正确、paint 内读上一帧偏移即可只绘
     可见行；canvas 首帧 `p.size()` 为 0，第二帧起有效。
- 正确做法：按以上口径写自绘编辑控件；更完整设计见 `docs/design/specs/phase-9/00-source-editor.md` §10。
- 相关：P-038（cpui textarea 能力限制）、`tests/editor_proto.rs`、`editor/view/`

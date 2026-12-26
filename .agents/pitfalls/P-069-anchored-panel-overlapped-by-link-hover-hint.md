# P-069 链接悬停气泡压住锚定输入浮层，首次点击被截获

- 日期：2026-12-26
- 来源：Q-201-A 把链接编辑条改成锚定浮层后，`tests_m1b::link_panel_new_edit_remove_ref_and_validation` 回退。
- 现象：重新打开已有链接的编辑浮层（EditExisting），点击“链接文字”输入框后 `focused()` 为空、文字未改动；再点一次同一输入框才成功。面板状态仍在、输入框矩形稳定，URL 输入框有 autofocus。
- 根因：`richtext/hits.rs::render_link_hint` 的链接悬停气泡也是 `ui.overlay`，其矩形压在浮层的首行（“文字”字段正好在其中）。光标刚从链接移到浮层时，上一帧的气泡仍参与命中，抢走了这一次按下；按下没落在 TextInput 上，焦点被清空。停掉气泡后同一点击立即恢复（诊断时临时把 `render_link_hint` 在 panel 打开时短路即可复现/证实）。
- 规则：有锚定输入浮层打开时，不渲染任何会叠到浮层上的悬停提示/气泡；链接气泡门控 `link_edit / lang_edit / callout_edit` 三个状态。新增浮层或悬停提示时，先想“光标刚从原文移到浮层首帧，旧悬停层还在不在”。
- 守卫：`crates/aimio-app/tests/q201_guard.rs::link_hover_hint_stays_off_while_an_anchor_panel_is_open`（源码门控）；`richtext/tests_q201.rs` 外点/Esc/不位移；原 `tests_m1b` 编辑已有链接文字回归。

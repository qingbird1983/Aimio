# P-064 多目标链接浮层（文字/徽标/图片）事件与状态冲突，已整体移除改 Ctrl+点击/气泡

## 现象

编辑页点击文字链接弹「编辑链接」浮层后再点下方徽标 / 图片链接：光标滞留在旧文字链接、浮层乱跳或不显示，回头再点原文字链接只剩闪烁光标（Phase-22 七轮统一浮层，72h 内被所有者反馈）。

## 根因

- 浮层打开时 `input::handle_input` 直接 early-return（整个主画布禁用），全窗透明遮罩成为唯一入口；遮罩的 `hit_link_button` 只识别胶囊 `ImageLinkEdit`，不识别 `ImageLinkOpen` 图片本体和 `HitPayload::Link` 文字链接 → 点其它链接被当外点取消并吞点击，要再点一次才可能打开。
- 文字链接打开时 `handle_link_click` 主动 `select_caret(pos)` 把光标留在原链接；外点取消又置 `refocus = true` 强焦画布 → 旧链接处闪烁光标。
- `mask.pressed()`（持续态，非事件帧）与主画布/胶囊点击、`render_panel` take/重开状态跨帧竞争，多目标切换无单一事件源。

## 修复

- 按所有者要求**整体移除链接点击浮层**：删除 `richtext/media_link.rs`、`RichEditorState.image_link_edit`、胶囊 `Link` 按钮（`media_card` 不再 push `MediaLinkEdit`）、`hits::render_hits` 的 `ImageLinkEdit` 分支；`blocks::point_on_action` 只保留 `Action`（普通点击链接文字/图片/徽标照常落光标、拖选、双击选词）；文字链接编辑保留 Ctrl+K / 右键顶部条。
- 新标准：`hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}` —— 普通点击落光标编辑；悬停显示气泡（链接地址 + `richtext-link-ctrl-hint`「按住 Ctrl 键可点击进入链接的地址」）；按住 Ctrl/Command 悬停变 `Pointer`、点击打开链接（网络 `open_in_browser` 白名单 / 本地相对与锚点 `handle_link_click(LinkClick::Link)`）。
- 回归：`tests_phase22_links.rs::link_hover_hint_ctrl_click_open_and_plain_click_caret_on_text_badges_and_images`（悬停文字/徽标/HTML 图片地址气泡、普通点击文字落光标 + Ctrl+K、普通点击徽标不跳转、Ctrl+点击本地徽标打开目标文档）。

## 预防

- 浮层状态不与主画布输入互相 early-return：弹出面板要么只覆盖自己的响应区域，要么明确把外部点击交给同一事件源；多目标切换不用 `pressed()` 持续态在遮罩里二次判定。
- 点击链接/对象不得顺手改文档选区（除非用户意图是落光标）；模式切换后不要用 `refocus` 把旧光标强焦回来。
- 新增跨目标浮层前先评估「点另一目标是否无闪切换」；本仓倾向少一层浮层，用 hover 提示 + 修饰键点击（Ctrl+点击）承载链接打开。

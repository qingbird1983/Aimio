# P-077-【审计 45 修复期：守卫子串误伤、toast 消息被 take、离屏 waker/帧时钟】

## 现象

Q-247~Q-250 修复审计 45 期间遇到三类“改动看似正确但守卫/测试反着来”的问题：

1. `cargo test -p aimio-app --test phase23_guard` 失败：`richtext/bridge.rs` 仅新增 `self.source_editor.scroll_top = false;` 就被判含退役管线 `scroll_to`。
2. `q245_preview_image` 另存为改为后台线程后，测试等 `saved.exists() && message().is_some()` 超时 30s；只剩文件存在断言立刻通过——文件其实已写出，只是 `message()` 恒 None。
3. 缩略图离屏栅格化里 `remote::poll` 用离屏 `Ui::elapsed()` 与默认 no-op waker：`Context::new` 每次新建 `elapsed=0`，退避时间不前进；后台下载完成回调空 waker，主窗不醒。

## 根因

1. `phase23_guard` 用 `bridge.contains("scroll_to")` 这种**子串**否定断言；`scroll_top` 天然包含 `scroll_to`。
2. `shell/notice.rs` 每帧 `app.message.take()` 消费 toast 文案；UI 帧内的 `poll_image_save` 刚写入 `self.message`，同帧 notice 就取走，测试读取 `message()` 永远 None。
3. `cpui::Context::new` 默认 `waker: Waker::new(|| {})` 且 epoch 随新建 Context 重置；离屏缩略每次 `rasterize_doc` 都新建 Context，`RemoteImages` 的 retry `next_at` 按主窗 elapsed 排期、离屏却拿 0 比较。

## 修复

1. 在 `aimio-editor::model::EditorState` 加语义方法 `pin_scroll()`（内部置 `scroll_top = false`），`bridge.rs` 调 `self.source_editor.pin_scroll()`，避免字面 `scroll_top` 出现在守卫扫描的源码文件中。
2. `q245_preview_image` 另存测试改为等待持久化状态 `saved.exists()`；`poll_image_save` 自身仍按正常 toast 路径写 `message`（由 notice 消费），不在测试里断言瞬态消息。
3. `gallery/thumb/raster.rs::rasterize_doc` 新增 `waker: cpui::Waker` 参数，`ctx.set_waker(waker)` 继承主窗 waker；`state_doc::rasterize_entry` 传 `ui.waker()`。`RemoteImages` 新增 `frame_now` + `set_frame_now(ui.elapsed())`（`App::ui_inner` 帧首调用），`sync` 改用 `remote.frame_now`；`base_render` 返回退避剩余时长，`RemoteRetry.ready_at` 节流。

## 预防

- 改守卫扫描目标文件（尤其 `phase23_guard` / `structure_guard`）前先看该守卫的否定子串列表；命中就改名方法/换语义入口，不改守卫口径。
- 应用层测试等待后台结果用持久化状态（文件存在、`background_pending()`、落盘数据），不断言 `app.message`（每帧被 notice take）。
- 离屏渲染路径里凡是发起线程或需要时间推进的逻辑，显式注入主窗 waker / 主窗帧时钟（`set_frame_now`），不要依赖离屏 `Ui` 的默认值与 `elapsed`。

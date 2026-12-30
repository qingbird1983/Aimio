# P-076: 预览查看器/右键菜单改动的守卫与框架坑（Q-245）

- 日期: 2026-12-30（Q-245 预览图片交互与查看器升级）
- 环境: `aimio-markdown` / `aimio-workspace` / `aimio-app`；结构守卫、全量测试、cpui 2026-12 快照

## 现象

- `reading_base/mod.rs` 定义含 `ImageContent` 的枚举 → `reading_and_thumb_overlays_only_consume_core_scene_and_query` 失败；`lightbox/render.rs` 写 `Color::hex(0xffffff)` → `ui_colors_come_from_tokens` 失败。
- 预览页悬停放大按钮不出现：图片媒体槽虽已登记，但 `finish_block_chrome` 此前只在 `ctx.options.editing` 时调用，按钮几何没生成。
- 小图（如 60×40）右键菜单偶发打不开：悬停放大按钮落在图片中心，`image_hit_at` 先把含 `Action` 的命中去掉导致整张图被拦截。
- 双击预览图打开查看器后第二击落在遮罩上立刻关闭；用 `opened_at` 时间窗守卫时，`Harness::settle()` 在无 repaint 时时钟基本停走，导致正常的遮罩点击也被拦截。

## 根因与做法

- 覆盖层数据/动作类型别放 `reading_base`：`PreviewAction` 放 `preview/image_actions.rs`，`reading_base/mod.rs` 只 `pub(crate) use` 重导出（避免禁用串）。
- 颜色一律进 `ui/tokens.rs`（如 `lightbox_diagram_bg()`）；非 tokens 文件禁 `Color::hex`。
- `children_with_response` 返回 `(R, Response)`（不是 `(Response, R)`）；`Response::rect` / `clicks` 在第二项。
- 预览媒体槽想有按钮，必须让 `finish_block_chrome` 在 `editing || !style.still` 都跑（预览不设 source/block_source 不会生成源码卡）。
- 图片右键命中优先于 `Action`：先判 `ImageLightbox` 含点即图片菜单；只在非图片 `Action` 上不弹菜单。
- 遮罩关闭用 `overlay.clicks() < 2` 识别多击第二击（不依赖时间）；测试里 `Harness::settle()` 不保证时钟前进。
- `Lightbox` 渲染体量大：`render.rs` 外移后 mod.rs 仅保留状态/打开入口；`mod.rs` 再导出 `render` 保持 `preview::lightbox::render` 路径。
- 查看器顶部胶囊/工具条的节点顺序本就在图片之后（像素测试可证），但原来的 `fg.alpha(0.12)` 半透明底在 800% 铺满的亮图上几乎看不见 → 看成"图片遮挡工具条"。悬浮控件压在大图上必须用深色玻璃底（`lightbox_panel` 68% 黑）而不是白色低透明底。
- 普通预览图点击语义：`image.clicked()` 在双击两下都为真，只有 `image.clicked() && image.clicks() >= 2` 才是双击；链接图仍需单击开链接，键盘 Enter/Space 走 `focused + key_pressed_on`。

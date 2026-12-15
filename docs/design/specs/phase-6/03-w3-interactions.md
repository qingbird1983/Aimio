# Phase-6 W3 设计 / 实施稿：阅读交互补齐（任务勾选 / 表格复制 / 锚点与相对链接 / GIF）

- 状态：实现完成（2026-12-16），待所有者实机目测验收（standards/10）
- 日期：2026-12-16
- 关联：[W0 设计稿](00-w0-foundation.md) · [Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [visual-baseline](../../ui/visual-baseline.md) · [页面对照](../../ui/pages.md)
- 何时读：改任务列表交互、表格复制、内部链接跳转、GIF 播放前

## 1. 落地对照

| 项 | 落位 |
|---|---|
| ① 任务列表勾选回写 | 列表渲染拆到 `preview/md_list.rs`（`md_view` 调 `md_list::render_list`，守 600 行）。自绘 14z 方框（canvas，`Role::CheckBox`，aria 名 `preview-task-toggle`「切换任务：{text}」；未完成画 `task_border` 空心框，已完成填 `task_done` + 对勾），点击发 `LinkClick::Task { start }`（task 框在原文的字节偏移，首行内找 `[ ]`/`[x]`/`[X]`）。`workspace/links.rs::toggle_task_at`：仅当 `editor == source` 时等长替换 `[ ]`↔`[x]`（3 字节），同步 `editor`、`dirty = editor != saved_text`、`apply_source` 后台重解析；不改写磁盘，保存动作仍负责写回（原文边界）。译文视图的 Task 点击被忽略（译文行范围是局部译文） |
| ② 表格复制 TSV | `table::TableSession`（挂 `CodeSession.tables`）：按表格 TSV 内容哈希记录 `last_rect` 与 `copied_until`；悬停表格时右上角绝对定位复用 `code::pill_button`（复制表格/已复制表格，1500ms 成功态）；TSV = 表头 + 数据行，单元格 `plain_text` 去标记、tab/换行折成空格、行内 tab、行间 `\n`。`ui.copy_text` 写剪贴板 |
| ③ 标题锚点与相对 `.md` 链接 | `md_view::click_link`：保留内部前缀（Translate/Footnote），带协议的 URL 仍交系统浏览器，其余（`#slug` / 相对路径）发 `LinkClick::Link`。`workspace/links.rs`：`heading_slugs` 按 GitHub 规则（小写、去标点、空白→`-`、保留字母数字/CJK/`_`/`-`，重复加 `-1`/`-2`…）匹配 `app.outline`；命中设 `outline_target` 复用目录平滑跳转。相对 `.md`/`.markdown`（可带 `#anchor`，`%XX` 解码）按当前文档目录解析、`is_file` 才打开；同文档带 anchor 直接跳；切新文档设 `pending_anchor`，解析落地 `poll_parse` 后兑现；有未保存确认时不带 anchor。原文预览与译文/对照视图均交 App 处理（译文视图忽略 Task） |
| ④ GIF 动画播放 | `md_image/decode.rs`：GIF 多帧解码（整屏 RGBA 画布，支持 Disposal Any/Keep/Background/Previous、透明像素叠加、delay 0→100ms 下限 20ms、最多 512 帧 / 64MB 预算）；单帧仍走 `Bitmap`。`ImageContent::Gif(Rc<GifAnimation>)`，缓存字节计入全部帧。`md_image/gif.rs::GifPlayer`（挂 `CodeSession.gifs`）：只在可见被绘制时累计播放时间，两次绘制间隔 >250ms 视为离开视口不计入（回来后从暂停处继续）；按总时长循环并 `request_repaint_after` 逐帧唤醒；`reduce_motion`（`ui.theme().motion <= 0`）或单帧停首帧且不排重绘。Lightbox 显示首帧。另修复位图圆角容器缺显式宽高被 `overflow_hidden` 整张裁掉（P-027，`draw_bitmap` 加 `.w/.h`） |

## 2. 自验记录（2026-12-16）

- 任务勾选 / 链接（`workspace::links::tests`，内部 Harness）：
  - 点击未完成任务框：source/editor 等长变为 `[x]`，`saved_text` 不变、`dirty` 为真，重解析后 AST `checked=true`；再点已完成项回写 `[ ]`。
  - GitHub slug 规则与去重（英文/中文/重复/连续空格/下划线连字符）；锚点直调命中/未命中；点击相对 `.md#anchor` 链接切换文档并加载；不存在的 `.md` 不切换文档。
- 表格复制（`tests/w3_interactions.rs`）：未悬停无按钮；悬停表头出现「复制表格」；点击后 `frame.clipboard == "名称\t值\n甲\t1\n乙\t2"`，显示「已复制表格」；1600ms 后恢复。
- GIF（`md_image::gif.rs` 测试）：两帧 GIF 解码出 2 帧/延迟/total_bytes；可见推进到绿帧、`reduce_motion` 停红帧；GIF 播放状态测试不可见间隔暂停；解码器 GoF 拆帧。
- 命令：`cargo test -p aimio-app --lib workspace::links`、`--lib preview::md_image::gif`、`--test w3_interactions`、全 workspace 测试与 clippy 通过（详见 CHANGELOG / CONTEXT）。
- 离屏 shot（`tmp/shots/` 不入库）可由现有 `shot` 例程生成；交互项以 cpui_test Harness 行为测试为准。

## 3. 已知差异 / 待目测

1. 任务勾选仅原文预览生效；译文/对照视图中的任务框不可回写（避免把译文局部偏移写进原文）。
2. 表格复制只做 TSV（不含 Markdown 源格式）；表格复制按钮与代码卡 pill 同款，悬停/复制后 1500ms 内显示。
3. `#anchor` 仅支持标题 slug（不生成脚注/自定义锚点）；相对链接仅 `.md`/`.markdown`（其它相对资源忽略）；带未保存改动确认时新文档不追 anchor。
4. 译文/对照视图的锚点/相对链接走 outline 行跳转（与原文共享 outline 映射）。
5. GIF：仅 Markdown/HTML 图片播放；`reduce_motion` 停首帧；不可见暂停按 250ms 绘制间隔判定；Lightbox 静态首帧；帧数/字节超限时截断（不报错）。
6. 所有者实机目测重点：点击任务框手感与对勾观感、保存后原文 `[x]` 写回、表格 hover 复制位置/反馈、锚点平滑跳转、GIF 播放与滚动暂停、reduce_motion 行为。

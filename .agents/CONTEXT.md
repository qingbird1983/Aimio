# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-11（会话主题：**Q-071/072/073 图片与 HTML 渲染三连修 → 真机验收通过 → 门禁全绿待提交**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：§1.1（v0.2.0）本轮落三行 Q-071/072/073 全部 ✅；现存 Backlog 22 条、轻量决策 +1 条（2026-12-11）、
  风险簿 9 条。**门禁全绿已就绪，本轮尚未提交**（提交授权范围内，收尾即可提交）。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、v0.1.3 三项（并发提速比例等，见 §1.1 注记）不变。
- git：main 干净起步，本轮改动未提交（见下）。

## 本轮完成了什么（lobe-mygo README 渲染追平的三连修）

- **背景**：所有者拿 lobe-mygo README 对照别家阅读器，反馈「排版乱 / 图片裁切 / 很多图显示不出来」。
  先诊断后立项（Q-071/072/073），期间两次大反转都有实测证据（见 P-030）。
- **Q-071 图片裁切**：块级与行内图统一 `max_w_full + ObjectFit::ScaleDown`
  （`html_img.rs`），2000px banner / 1.6MB 头像墙真机等比收缩无裁切。
- **Q-072 HTML 子集渲染**：新 `html_render.rs`——块级白名单接管（注释/锚点/details-summary 隐藏、
  `div/p align` 经 `AlignStack` 共享状态栈影响块级图与标题、h1-h6 复用 Markdown 标题字号字重、
  `picture/source` 深色即时选源、`a` 包 `img`）；**行内一律不接管**（gpui 默认丢弃即隐藏）。
  `MarkdownImagePlugin` 读对齐栈（`div align="right"` 里 back-to-top 右对齐）。
  已知差异：行内 `kbd` 键帽、`<br/>` 换行（markdown-rs 把它们拆成独立行内节点，接管会显形原文）。
- **Q-073 远程图通道**：新 `remote_image.rs`——URL FNV-1a 哈希落盘 `cache/remote-images/`、
  `aimio_update::image_agent`（20s 全局超时 + 5 重定向 + Q-064 代理，`github.rs` 新 pub 入口）、
  后台执行器下载完成后 `cx.notify()` 刷新、会话内失败不重试、缓存治理（30 天/200MB LRU/残片 1h）。
  `panes.rs` 渲染入口 `bind_refresh + flush`（行内闭包拿不到 App，只入队）。
- **两次关键实测反转**：① resvg 渲染 contrib.rocks 复杂 SVG（pattern+内嵌 JPEG）完全正常——
  渲染器无罪，真根因是 gpui 默认 `NullHttpClient`（未注入，恒失败）；② 接管的行内 custom 节点
  回退渲染会显形原文——行内交给 gpui 默认丢弃才是隐藏。详见 P-030。
- **验收后所有者复测又抓出图片下大空白**（P-031）：gpui img 加载后把 Auto 高度改写成
  原始像素高，`max_w_full` 只钳宽度——宽图下方留出「原始高 − 显示高」的空白。修法：
  块级图读图片头（`image::image_dimensions` + SVG 手写解析，image features 补 jpeg/gif/webp）
  → 外层 div `aspect_ratio` 定框 → img 填满（Contain）；行内 `kbd` 键帽/`<br/>` 换行记已知差异。
- **验收**（分级）：`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、
  `cargo test --workspace --locked` 全绿（app 117 / update 18）；`check-size`（briefs 提醒见下）、
  `check-secrets` 通过。真机（CUA）：对照文档与 lobe-mygo README 走查——裁切消失、徽章横排渲染、
  锚点/容器/注释干净、TOC 展开、标题居中；代理路径实测经 Clash 7890 下载 raw 大图成功。
- **验收中抓出的额外坑**：gpui 图片缓存按源为键**缓存失败态**（path 未就绪就当图片键会永不重试，
  改为 `PENDING_KEY` 占位、文件就绪后 path 才首次作键）；`request` 在渲染链里 `weak.read(cx)` 会
  panic（App 实体 update 期间），代理改由 `bind_refresh` 快照注入。

## 下一步

1. **提交本轮改动**（门禁全绿，授权范围内）：`crates/aimio-app`（html_img/html_render/remote_image/
   panes/document_theme/lib）+ `crates/aimio-update`（image_agent）+ roadmap/visual-baseline/P-030。
2. v0.2.0 立项仍是空位；若收渲染类继续，Backlog「文档渲染细节补完」可并。
3. **文档债**：`pages.md` 仍滞后；README 滞后（均未动）。
4. **债务提醒**：`briefs/` 89>30 软上限（本地输入区不入库，须所有者对齐后清理）；`tmp/` 本轮已清。

## 坑与注意（新增标 ◆）

- ◆ **gpui 默认 NullHttpClient**：`gpui_kit::application()` 全链不注入 HTTP client，远程图/任何
  gpui 内部下载恒失败；本仓已改走 `remote_image.rs`，勿回用 `ImageSource::from(url字符串)`。
- ◆ **gpui 图片缓存记住失败态**：以源为键，失败不再重试——异步就绪的文件必须「就绪后才首次
  用作图片键」（`remote_image::PENDING_KEY` 占位模式）。
- ◆ **渲染链（App update 期间）禁止 `entity.read(cx)`**：会 panic（entity_map 借用检查）；
  跨层需要的数据用快照注入（`bind_refresh` 模式）。
- ◆ **行内 custom 节点的回退渲染显形原文**：接管行内 HTML 得不偿失，gpui 默认丢弃就是隐藏；
  `MarkdownNode.text/markdown` 字段都会进回退路径。
- ◆ **markdown-rs 把行内 HTML 标签拆成独立节点**（`<kbd>x</kbd>` → `<kbd>`+Text+`</kbd>`），
  白名单判断要看节点形态不是「完整标签」。
- 旧坑仍有效：编辑器滚动坐标为负（P-029）、gpui 高阶闭包内联（P-028）、deferred 浮层 occlude（P-027）、
  ListState 动画（P-026）、TextView 样式、`ureq` 代理、600 行硬卡。
- **release 构建**：`RUSTC_WRAPPER= cargo build --release -p aimio -j 2`（exe 被占用先
  `taskkill //IM aimio.exe //F`）；安装包 `ISCC.exe installer/aimio.iss`。
- **CUA 实测 Aimio**：`getApp("aimio")` 会拉起**安装版**——必须按 pid 绑 release 实例；
  绑定后先 `getAXStateAndScreenshot` 刷新帧再操作（旧帧报 frame_id 不匹配）。

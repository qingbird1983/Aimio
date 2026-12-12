# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-074 宫格缩略图图片/徽标 + 缩放链路立规 + SVG 嗅探复测修正 → 全部提交，安装包已重出**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：§1.1（v0.2.0）本轮完成 Q-074 ✅（含缩放链路决策）；Backlog 22 条、轻量决策 +1（2026-12-12）、
  风险簿 9 条。**本轮改动已提交**。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、v0.1.3 三项（见 §1.1 注记）不变；
  新增：缩略暗色主题目测（图片管线亮暗同源，预期无回归）。
- git：main，本轮两个提交（Q-074 功能 + 缩放链路重构合并为一个逻辑变更集，见 git log）。

## 本轮完成了什么（Q-074：宫格缩略图显示图片与徽标 + 缩放链路）

- **背景**：所有者报告「文档内图片类/徽标类信息在宫格缩略图卡片上没有显示」。根因两层：
  Q-024 时期的 `sanitize_for_thumb` 主动剥图 + 缩略 TextView 未挂图片插件链/远程图通道。
- **第一遍实现（图片显示）**：停剥图片（`![alt]` 与 `<img>`/`<picture>` 保留）；`thumb_text_view`
  挂图片扩展与 `image_source`（复用 Q-071/072/073 全部管线）；`remote_image` 增加缩略图实体
  刷新目标列表（`bind_thumb`，下载完成逐个 notify——卡片是 cached 独立实体，App 刷新带不动）；
  行内图队列的 flush 从 `render_right_pane` 提升到 `App::render` 顶层入口（宫格/无文档视图
  右栏渲染不跑，行内下载请求滞留队列——P-032）。
- **所有者复测抓出比例失控**：图片/徽标以原始像素显示，文字 0.28×，整卡比例错乱。
  根因是**结构性的**：缩放系数靠逐点手工接线（Q-024 剥任务图标、thumb_style 手乘代码块、
  图片漏乘——三次同一根因），没有「所有渲染必须经过」的链路。所有者明确要求重构规则：
  「渲染出的任何内容都必须经过这条链路，不逐语法打补丁」。
- **缩放链路立规（visual-baseline §6）**：
  - `document_theme::RenderEnv { base, scale }`——插件自绘内容的唯一缩放源，`env.px(n)`
    （n 为预览像素值）；预览 scale=1.0 恒等。
  - `document_style(is_dark, scale, thumb)`——文字/标题/行内代码/代码块/表格/引用的
    单源样式表；`text_style`（预览薄壳）与 `thumb_style`（缩略薄壳）都从它派生；
    补齐此前漏网的 with_heading / inline_code_style。
  - `html_img::document_extensions(env, full)`——插件链唯一构造点；`full=false`（缩略）
    不挂 frontmatter/公式/Mermaid（降级默认渲染，文字自然跟随字号）。
  - 图片插件全部持 env：块级图（含 picture/div 包图）与行内图尺寸、题注、间距全过 `env.px`；
    HTML 标题字号、Spacer 同步 env 化。
- **验收**（分级）：`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、
  `cargo test --workspace --locked` 全绿（app 121）；`check-secrets` 通过；check-size 仅
  briefs 89>30 既有债务。真机（CUA）：thumb-verify 三样本 + LoomMD验收 + Winc README——
  徽章横排（含 logo 徽章）、picture 选源、div 居中+题注、本地相对路径图全部微缩显示，
  逐元素比例与预览一致；预览（scale=1）标题/代码块/表格/引用/列表/Mermaid 逐项过目无回归。
  新 URL 冷启动下载→notify→缩略自动显形验证通过。
- **所有者复测抓出徽标比例失控（第二次反转）**：`image_dimensions_of` 按 `.svg` 扩展名
  分流——远程徽章 URL 无后缀、缓存统一 `.img`，SVG 文本喂给 `image::image_dimensions`
  （不认 SVG）→ 读不到尺寸 → 徽章按原始像素渲染（200×28 social 徽章、800×144 横幅
  实测 3.6 倍大）。修法：按文件头嗅探 `<svg`/`<?xml` 再分发 `svg_size`（P-031 追加）。
  真机复测：Winc README 徽章/按钮图/图标全进缩放链路，整卡微缩比例正确。
- **已知缺口**（登记，不冒充已链路化）：任务列表勾选图标 gpui 内置固定像素，缩略仍按
  Q-024 剥除标记；gpui 内置代码块内边距（px_4/pt14）为预览尺度，`document_style` 的
  thumb 参数按比例另设。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 已重出（含全部修复，本地构建未发布）。

## 下一步

1. v0.2.0 立项仍是空位；Backlog「文档渲染细节补完」可并（缩略暗色目测顺手做）。
2. **文档债**：`pages.md` 滞后；README 滞后（均未动）。
3. **债务提醒**：`briefs/` 89>30 软上限（check-size 阻断项，须所有者对齐后清理）；
   `tmp/thumb-verify/` 是本轮验证样本（不入库，所有者过目后可删）。

## 坑与注意（新增标 ◆）

- ◆ **缩放链路是唯一出口**：文档渲染插件里写死 `px(n)` = 该语法在缩略里比例失控；
  新插件接线只在 `document_extensions`（拿 env），显式尺寸只写 `env.px(n)`；文字类样式
  只改 `document_style`（预览缩略同源）。规则全文：visual-baseline §6。
- ◆ **gpui 默认 NullHttpClient**：远程图/任何 gpui 内部下载恒失败；本仓走 `remote_image.rs`。
- ◆ **gpui 图片缓存记住失败态**：path 只在文件就绪后首次作图片键（`PENDING_KEY` 占位）。
- ◆ **渲染链（App update 期间）禁止 `entity.read(cx)`**：会 panic；跨层数据用快照注入。
- ◆ **行内 custom 节点回退渲染显形原文**：行内 HTML 交给 gpui 默认丢弃；`markdown-rs`
  把行内标签拆成独立节点，白名单判断看节点形态。
- ◆ **任何视图局部的「渲染入口补发」都会在别的视图失联**（P-032）：队列的生产者是全局的，
  flush/bind 必须挂 `App::render` 顶层；「换个视图再回来就好了」= 某条链路只在特定视图活着。
- 旧坑仍有效：编辑器滚动坐标为负（P-029）、gpui 高阶闭包内联+move（P-028）、deferred 浮层
  occlude（P-027）、TextView 样式（`with_*` 整体替换不是合并；compat/base 两个 TextView
  的 `.style()` 类型不同）、`ureq` 代理、600 行硬卡。
- **release 构建**：`RUSTC_WRAPPER= cargo build --release -p aimio -j 2`（exe 被占用先
  `taskkill //IM aimio.exe //F`）；安装包 `ISCC.exe installer/aimio.iss`。
- **CUA 实测 Aimio**：必须按 pid 绑 release 实例（`getApp("aimio")` 拉起安装版）；绑定后
  先 `getAXStateAndScreenshot` 刷新帧再操作；侧栏条目位置随展开状态漂移，每次点击前
  以最新帧坐标为准。

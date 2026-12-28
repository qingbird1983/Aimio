# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Phase-28 多格式内容查看 Q-227~Q-229 实现完成并自动验证通过，待所有者实机走查与安装版重建** · 分支 `main`
- 下一轮首项：**所有者按 A1~A12 实机走查 Phase-28**（重点：设置 › 显示弹窗、侧栏/宫格/列表多格式与图片缩略图/占位卡、文本/代码只读查看器、图片只读查看器、只读门控、切回 Markdown 恢复）；走查通过后 `cargo build --release -p aimio --locked --offline` → `ISCC.exe installer\aimio.iss` 重建安装版（版本 0.1.1 不升），再把 roadmap Phase-28 行改 ✅ 封存。细节见 `docs/design/specs/phase-28/report.md`。
  本轮改动已提交本地，**未推送**；push / 发布 / 建分支须所有者明确要求。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布。
- **Phase-28 实现完成（2026-12-28，待验收）**：
  - 格式：`ContentFormat = { Md, Txt, Code, Image }`（`md`/`txt`/`code`/`image`），`FormatCategory::{Document, Code, Image}`，`DEFAULT_DISPLAY = [Md]`；扩展名表与 `of_path` 单一真源在 `aimio-config::display`；未开放格式不扫描不显示。
  - 浏览面：`scan`/`quick_open` 收已开放格式；`dir_view` 节点版本 5 + `by_format`/`count_for`；`gallery` 多格式卡片/列表/按所选格式计数、纸源仅 md；设置 › 显示按钮 + 弹窗（`settings-display-formats`）；图片卡缩略 `gallery/thumb/image.rs`，文本/代码占位卡；打开文件对话框 `OpenSupported`。
  - 查看器：`Document::Viewer` + `workspace/viewer/{mod,text,image}.rs`；`open_document`/`switch_to` 按 `aimio_workspace::document_kind` 分派；文本只读复用源码编辑器（`source_editor.readonly`、`highlight_language`、Ctrl+F 无替换）、图片只读（fit/zoom/pan/拖动/GIF/SVG；几何在 `aimio-markdown::media::image::viewer`；初始 `ScaleTo::Edge(2560)` 单档解码）；只读门控集中 `is_read_only_viewer()`/`is_text_viewer()`（顶栏/更多菜单/快捷键）；错误页含「用默认程序打开」。
  - 设计稿偏差：`ViewerError` 实际为 `TooLarge{limit}/NotUtf8/Io/Decode`；`load_image_view_bytes` 替代 `load_image_bytes`；未做「放大超清晰度后台二次重解码」；状态栏由查看器页自绘（文本：只读 · N 行；图片：只读 · 宽 × 高 · 缩放%）；无按钮缩放控件（滚轮/键盘 `+`/`-`/双击/`Ctrl+0`）。均见设计稿 D10 实现后记。

## 自验（2026-12-28，Phase-28 实现，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo test --workspace --locked --offline --no-fail-fast`（117 targets / 1357 passed / 0 failed / 1 ignored）；`scripts/check-size`（通过，3 项既有提醒：briefs 82>30、tmp 507>20、活文档 156>150）；`scripts/check-secrets`（395 文件通过）；`govern.py verify --project`。
- **skipped**：所有者实机走查（A1~A12 的目测项）；安装版重建（待验收合格后）。
- **failed**：无。
- **not run**：GIF 播放/JPEG/WebP 查看器内逐格式端到端测试、单实例转发/命令行打开多格式端到端测试（核心解码与统一入口已有测试覆盖，列入实机走查）。

## 风险 / 待留意

- 图片查看器滚轮/按键/拖动用整窗原始输入判定（图片元素为装饰遮挡点击归属）；以后在查看器页叠加输入浮层时要重核输入归属与门控。
- 图片高倍放大清晰度：初始 2560 单档解码，SVG 核心光栅封顶 2× 固有尺寸/单边 4096/8M 像素；二次高清重解码未做（实机走查重点）。
- 文本查看器 a11y 名称沿用「Markdown 源码编辑器」；仅读不改。
- 未开放图片（bmp/ico/avif/tiff/heic）、mdx、音视频、压缩包不在格式表；勿误开。
- check-size 常驻提醒：briefs(82>30)、tmp(>20)、活文档（156>150，本轮按阶段流程新增 report.md 1 篇）。
- cpui 快照补丁累计 13 文件/两组（焦点环宽度 + 运行时换字体），升级上游按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放并跑门禁。
- 既有教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、P-074（代理下 GitHub API 匿名限流）。
